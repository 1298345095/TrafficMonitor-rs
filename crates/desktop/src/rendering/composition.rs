//! Window-thread D3D11 / Direct2D drawing into `DirectComposition` logical surfaces.
#![allow(
    unsafe_code,
    reason = "owned GPU interfaces and synchronous composition update scopes"
)]
#![deny(unsafe_op_in_unsafe_fn)]
use super::Apartment;
use windows::{
    Win32::{
        Foundation::{D2DERR_RECREATE_TARGET, E_FAIL, HMODULE, HWND, POINT},
        Graphics::{
            Direct2D::{
                D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
                D2D1CreateFactory, ID2D1Device, ID2D1DeviceContext, ID2D1Factory1,
            },
            Direct3D::{D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP},
            Direct3D11::{
                D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION, D3D11CreateDevice,
                ID3D11Device,
            },
            DirectComposition::{
                DCompositionCreateDevice2, IDCompositionDesktopDevice, IDCompositionDevice,
                IDCompositionEffectGroup, IDCompositionSurface, IDCompositionTarget,
                IDCompositionVisual2,
            },
            Dxgi::{
                Common::{DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM},
                DXGI_ERROR_DEVICE_REMOVED, DXGI_ERROR_DEVICE_RESET, IDXGIDevice,
            },
        },
    },
    core::{Error, Interface, Result},
};
use windows_canvas::{DrawingSession, Rect};
use windows_numerics::Matrix3x2;

#[cfg(test)]
mod readback;
#[cfg(test)]
pub(crate) mod test_window;
#[cfg(test)]
mod tests;

pub(crate) struct Surface {
    resources: Option<Resources>,
    generation: u64,
    layer: Layer,
    #[cfg(test)]
    capture: bool,
    #[cfg(test)]
    captured: Vec<u8>,
}
#[derive(Clone, Copy)]
pub(crate) enum Layer {
    AboveChildren,
    BelowChildren,
}
struct Resources {
    composition_target: IDCompositionTarget,
    visual: IDCompositionVisual2,
    opacity: IDCompositionEffectGroup,
    surface: IDCompositionSurface,
    composition: IDCompositionDesktopDevice,
    device_status: IDCompositionDevice,
    _d2d: ID2D1Device,
    d3d: ID3D11Device,
    size: (u32, u32),
    #[cfg(test)]
    hardware: bool,
    // Drop all interfaces above before balancing COM on the creating thread.
    _apartment: Apartment,
}
#[derive(Default)]
struct DrawOutput {
    #[cfg(test)]
    pixels: Vec<u8>,
}
impl Surface {
    #[cfg(test)]
    /// # Safety
    /// The test retains this hidden HWND on the calling thread until the surface is dropped.
    pub(crate) unsafe fn with_driver(hwnd: HWND, driver: D3D_DRIVER_TYPE) -> Result<Self> {
        // SAFETY: forwarded fixture HWND has the same thread and lifetime requirements.
        unsafe { Self::with_driver_at_layer(hwnd, driver, Layer::AboveChildren) }
    }
    #[cfg(test)]
    pub(crate) unsafe fn with_driver_at_layer(
        hwnd: HWND,
        driver: D3D_DRIVER_TYPE,
        layer: Layer,
    ) -> Result<Self> {
        let apartment = Apartment::new()?;
        let device = create_device(driver)?;
        // SAFETY: the test owner retains the same-thread hidden HWND until after this surface.
        let resources = unsafe {
            Resources::from_device(
                hwnd,
                (1, 1),
                device,
                driver == D3D_DRIVER_TYPE_HARDWARE,
                apartment,
                layer,
            )?
        };
        Ok(Self {
            resources: Some(resources),
            generation: 1,
            layer,
            ..Self::new()
        })
    }
    pub const fn new() -> Self {
        Self {
            resources: None,
            generation: 0,
            layer: Layer::AboveChildren,
            #[cfg(test)]
            capture: false,
            #[cfg(test)]
            captured: Vec::new(),
        }
    }
    pub fn below_children() -> Self {
        Self {
            layer: Layer::BelowChildren,
            ..Self::new()
        }
    }
    /// # Safety
    /// The HWND belongs to this thread, remains live, and is configured for composition presentation.
    pub unsafe fn render(
        &mut self,
        hwnd: HWND,
        size: (u32, u32),
        dpi: u32,
        alpha: u8,
        draw: impl Fn(&DrawingSession<'_>, u64) -> Result<()>,
    ) -> Result<()> {
        if size.0 == 0 || size.1 == 0 {
            return Ok(());
        }
        // SAFETY: caller retains the HWND and immutable inputs through a possible device-loss retry.
        let result = unsafe { self.render_once(hwnd, size, dpi, alpha, &draw) };
        if result
            .as_ref()
            .is_err_and(|error| is_device_loss(error.code()))
        {
            // SAFETY: the same live HWND and inputs remain valid for this one retry.
            unsafe { self.render_once(hwnd, size, dpi, alpha, &draw) }
        } else {
            result
        }
    }
    unsafe fn render_once(
        &mut self,
        hwnd: HWND,
        size: (u32, u32),
        dpi: u32,
        alpha: u8,
        draw: &impl Fn(&DrawingSession<'_>, u64) -> Result<()>,
    ) -> Result<()> {
        if self.resources.is_none() {
            // SAFETY: the owner retains its live HWND until after composition detachment.
            let resources = unsafe { Resources::new(hwnd, size, self.layer)? };
            self.generation += 1;
            self.resources = Some(resources);
        }
        let resources = self
            .resources
            .as_mut()
            .expect("composition resources initialized");
        let result = resources.resize(size).and_then(|()| {
            let output = resources.draw(
                dpi,
                |context| draw(context, self.generation),
                #[cfg(test)]
                self.capture,
            )?;
            #[cfg(test)]
            {
                self.captured = output.pixels;
            }
            #[cfg(not(test))]
            let _ = output;
            resources.commit(alpha)
        });
        if result.is_err() {
            self.detach();
        }
        result
    }
    pub fn detach(&mut self) {
        self.resources = None;
    }
    pub fn is_valid(&self) -> bool {
        self.resources.as_ref().is_some_and(|resources| {
            // SAFETY: native status queries on this thread's retained devices do not alter the frame.
            unsafe {
                resources.d3d.GetDeviceRemovedReason().is_ok()
                    && resources
                        .device_status
                        .CheckDeviceState()
                        .is_ok_and(windows::core::BOOL::as_bool)
            }
        })
    }
    #[cfg(test)]
    pub(crate) fn capture_frames(&mut self) {
        self.capture = true;
    }
    #[cfg(test)]
    pub(crate) fn pixels(&self) -> &[u8] {
        &self.captured
    }
}
impl Resources {
    unsafe fn new(hwnd: HWND, size: (u32, u32), layer: Layer) -> Result<Self> {
        let apartment = Apartment::new()?;
        let (d3d, hardware) = match create_device(D3D_DRIVER_TYPE_HARDWARE) {
            Ok(device) => (device, true),
            Err(error) => {
                tracing::warn!(%error,"hardware graphics unavailable; using D3D11 WARP");
                (create_device(D3D_DRIVER_TYPE_WARP)?, false)
            }
        };
        // SAFETY: all resources and this live HWND remain on the creating thread.
        unsafe { Self::from_device(hwnd, size, d3d, hardware, apartment, layer) }
    }
    unsafe fn from_device(
        hwnd: HWND,
        size: (u32, u32),
        d3d: ID3D11Device,
        hardware: bool,
        apartment: Apartment,
        layer: Layer,
    ) -> Result<Self> {
        // SAFETY: one DXGI device backs the D2D device and every composition surface.
        unsafe {
            let dxgi: IDXGIDevice = d3d.cast()?;
            let factory: ID2D1Factory1 =
                D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let d2d = factory.CreateDevice(&dxgi)?;
            // Passing ID2D1Device enables BeginDraw<ID2D1DeviceContext> for its surfaces.
            let composition: IDCompositionDesktopDevice = DCompositionCreateDevice2(&d2d)?;
            let device_status = composition.cast()?;
            let composition_target =
                composition.CreateTargetForHwnd(hwnd, matches!(layer, Layer::AboveChildren))?;
            let visual = composition.CreateVisual()?;
            let opacity = composition.CreateEffectGroup()?;
            let surface = composition.CreateSurface(
                size.0,
                size.1,
                DXGI_FORMAT_B8G8R8A8_UNORM,
                DXGI_ALPHA_MODE_PREMULTIPLIED,
            )?;
            visual.SetContent(&surface)?;
            visual.SetEffect(&opacity)?;
            composition_target.SetRoot(&visual)?;
            tracing::debug!(
                hardware,
                width = size.0,
                height = size.1,
                "created DirectComposition logical surface"
            );
            Ok(Self {
                composition_target,
                visual,
                opacity,
                surface,
                composition,
                device_status,
                _d2d: d2d,
                d3d,
                size,
                #[cfg(test)]
                hardware,
                _apartment: apartment,
            })
        }
    }
    fn resize(&mut self, size: (u32, u32)) -> Result<()> {
        if size != self.size {
            // SAFETY: replacement is committed only after a complete full-surface update.
            unsafe {
                let next = self.composition.CreateSurface(
                    size.0,
                    size.1,
                    DXGI_FORMAT_B8G8R8A8_UNORM,
                    DXGI_ALPHA_MODE_PREMULTIPLIED,
                )?;
                self.visual.SetContent(&next)?;
                self.surface = next;
                self.size = size;
            }
        }
        Ok(())
    }
    #[allow(
        clippy::cast_precision_loss,
        reason = "bounded surface offsets and window DPI convert to DIPs"
    )]
    fn draw(
        &self,
        dpi: u32,
        draw: impl FnOnce(&DrawingSession<'_>) -> Result<()>,
        #[cfg(test)] capture: bool,
    ) -> Result<DrawOutput> {
        let mut offset = POINT::default();
        // SAFETY: one full update starts an exclusive composition drawing scope on this thread.
        let context: ID2D1DeviceContext = unsafe { self.surface.BeginDraw(None, &raw mut offset)? };
        // SAFETY: text on these premultiplied composition surfaces uses grayscale antialiasing.
        unsafe { context.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE) };
        let ratio = dpi as f32 / 96.0;
        // DirectComposition already owns the drawing bracket. The borrowed Canvas session
        // preserves its atlas offset and balances clipping without a second EndDraw.
        let result = {
            let canvas = DrawingSession::from_borrowed_context_with_dpi(
                &context,
                Matrix3x2::translation(offset.x as f32 / ratio, offset.y as f32 / ratio),
                dpi as f32,
            );
            let mut result = Ok(());
            canvas.with_clip(
                &Rect::from_xywh(
                    0.0,
                    0.0,
                    self.size.0 as f32 / ratio,
                    self.size.1 as f32 / ratio,
                ),
                || result = draw(&canvas),
            );
            result
        };
        let result = result.map(|()| DrawOutput::default());
        #[cfg(test)]
        let result = result.and_then(|output| {
            if capture {
                // SAFETY: Flush is permitted inside the composition-managed drawing scope.
                unsafe {
                    context.Flush(None, None)?;
                }
                return Ok(DrawOutput {
                    pixels: self.read_back(&context, offset)?,
                });
            }
            Ok(output)
        });
        // Never retain or use the temporary drawing context after Surface::EndDraw.
        drop(context);
        // SAFETY: always balance a successful Surface::BeginDraw, including a failed scene/capture.
        let completed = unsafe { self.surface.EndDraw() };
        result.and_then(|output| completed.map(|()| output))
    }
    fn commit(&self, alpha: u8) -> Result<()> {
        // SAFETY: opacity and surface belong to the same composition device and HWND.
        unsafe {
            self.opacity.SetOpacity2(f32::from(alpha) / 255.0)?;
            self.composition.Commit()
        }
    }
}
impl Drop for Resources {
    fn drop(&mut self) {
        // SAFETY: detach the visual tree before its HWND and apartment are destroyed.
        unsafe {
            let _ = self.composition_target.SetRoot(None);
            let _ = self.visual.SetContent(None);
            let _ = self.composition.Commit();
        }
    }
}
fn create_device(driver: D3D_DRIVER_TYPE) -> Result<ID3D11Device> {
    let mut device = None;
    // SAFETY: the writable Option receives one owned BGRA-compatible D3D11 device.
    unsafe {
        D3D11CreateDevice(
            None,
            driver,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&raw mut device),
            None,
            None,
        )?;
    }
    device.ok_or_else(|| Error::new(E_FAIL, "D3D11 returned no device"))
}
fn is_device_loss(code: windows::core::HRESULT) -> bool {
    matches!(
        code,
        D2DERR_RECREATE_TARGET | DXGI_ERROR_DEVICE_REMOVED | DXGI_ERROR_DEVICE_RESET
    )
}

//! UI-thread ownership of the Direct2D device and the system compositor.

use std::{
    cell::RefCell,
    collections::HashMap,
    path::PathBuf,
    rc::{Rc, Weak},
};

use windows_canvas::{
    Bitmap, Brush, DashStyle, GpuDevice, StrokeStyle, StrokeStyleBuilder, is_device_lost,
};
use windows_composition::{CompositionGraphicsDevice, Compositor};
use windows_graphics::{
    Foundation::AsyncStatus,
    System::{DispatcherQueue, DispatcherQueueController},
    Win32::{
        Foundation::{CloseHandle, HANDLE, HWND, LPARAM, WAIT_OBJECT_0, WAIT_TIMEOUT, WPARAM},
        Graphics::Direct3D11::ID3D11Device4,
        System::{
            Threading::{CreateEventW, WaitForSingleObject},
            WinRT::{
                CreateDispatcherQueueController, DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT,
                DispatcherQueueOptions, RO_INIT_MULTITHREADED, RO_INIT_SINGLETHREADED,
                RoInitialize, RoUninitialize,
            },
        },
        UI::WindowsAndMessaging::{
            DispatchMessageW, MSG, MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx, PM_REMOVE,
            PeekMessageW, PostMessageW, PostQuitMessage, QS_ALLINPUT, TranslateMessage, WM_PAINT,
            WM_QUIT,
        },
    },
    core::{Error, HRESULT, Interface, PCWSTR},
};

use super::describe_error;

thread_local! {
    // A weak slot permits standalone native-window tests while Runtime pins the
    // same context for the complete desktop application's lifetime.
    static SHARED: RefCell<Weak<Shared>> = const { RefCell::new(Weak::new()) };
}

/// Keeps graphics resources and the UI-thread apartment alive until all native
/// display windows have been destroyed. This value is deliberately !Send/!Sync.
pub struct Runtime {
    _shared: Rc<Shared>,
}

impl Runtime {
    pub fn new() -> Result<Self, String> {
        Ok(Self { _shared: shared()? })
    }
}

pub(super) fn shared() -> Result<Rc<Shared>, String> {
    if let Some(shared) = SHARED.with(|slot| slot.borrow().upgrade()) {
        return Ok(shared);
    }
    let shared = Rc::new(Shared::new(false)?);
    SHARED.with(|slot| *slot.borrow_mut() = Rc::downgrade(&shared));
    Ok(shared)
}

pub(super) fn invalidate_bitmap_cache() {
    let shared = SHARED.with(|slot| slot.borrow().upgrade());
    if let Some(shared) = shared {
        let mut resources = shared.resources.borrow_mut();
        resources.bitmaps.clear();
        resources.opaque_bitmaps.clear();
    }
}

pub(super) fn poll_device_loss() -> Result<(), String> {
    let shared = SHARED.with(|slot| slot.borrow().upgrade());
    if let Some(shared) = shared {
        shared.poll_device_loss()?;
    }
    Ok(())
}

pub(super) struct DeviceResources {
    // Device-owned objects are released before their device.
    pub bitmaps: HashMap<PathBuf, Bitmap>,
    pub opaque_bitmaps: HashMap<PathBuf, Bitmap>,
    pub brush: Option<Brush>,
    pub dashed: StrokeStyle,
    pub device: GpuDevice,
}

impl DeviceResources {
    fn new(device: GpuDevice) -> windows_graphics::core::Result<Self> {
        let dashed =
            device.create_stroke_style(&StrokeStyleBuilder::new().dash_style(DashStyle::Dash))?;
        Ok(Self {
            bitmaps: HashMap::new(),
            opaque_bitmaps: HashMap::new(),
            brush: None,
            dashed,
            device,
        })
    }
}

pub(super) struct Shared {
    // Rust drops fields in declaration order. Targets hold an Rc<Shared>, so
    // surfaces/targets are gone before these device and compositor owners.
    removal: RefCell<Option<DeviceRemoval>>,
    pub resources: RefCell<DeviceResources>,
    composition: RefCell<Option<CompositionRuntime>>,
    windows: RefCell<Vec<usize>>,
    force_warp: bool,
    _apartment: Apartment,
}

impl Shared {
    pub(super) fn new(force_warp: bool) -> Result<Self, String> {
        let apartment = Apartment::new()?;
        let device = create_device(force_warp).map_err(describe_error)?;
        Ok(Self {
            removal: RefCell::new(None),
            resources: RefCell::new(DeviceResources::new(device).map_err(describe_error)?),
            composition: RefCell::new(None),
            windows: RefCell::new(Vec::new()),
            force_warp,
            _apartment: apartment,
        })
    }

    /// Composition is initialized only for a live HWND. Fonts and offscreen
    /// previews work with D2D/WARP without a desktop composition target.
    pub(super) fn composition(&self) -> Result<(Compositor, CompositionGraphicsDevice), String> {
        if let Some(composition) = self.composition.borrow().as_ref() {
            return Ok((composition.compositor.clone(), composition.graphics.clone()));
        }
        let queue = QueueOwner::new()?;
        let compositor = Compositor::new().map_err(describe_error)?;
        let mut device = self.resources.borrow().device.clone();
        let graphics = match device.create_graphics_device(&compositor) {
            Ok(graphics) => graphics,
            Err(error) if is_device_lost(error.code()) => {
                self.recover_device()?;
                device = self.resources.borrow().device.clone();
                device
                    .create_graphics_device(&compositor)
                    .map_err(describe_error)?
            }
            Err(error) => return Err(describe_error(error)),
        };
        let removal = DeviceRemoval::new(&device).map_err(describe_error)?;
        let result = (compositor.clone(), graphics.clone());
        *self.composition.borrow_mut() = Some(CompositionRuntime {
            graphics,
            compositor,
            _queue: queue,
        });
        *self.removal.borrow_mut() = Some(removal);
        Ok(result)
    }

    pub(super) fn recover_device(&self) -> Result<(), String> {
        let device = create_device(self.force_warp).map_err(describe_error)?;
        let replacement = DeviceResources::new(device).map_err(describe_error)?;
        let removal = if self.removal.borrow().is_some() {
            Some(DeviceRemoval::new(&replacement.device).map_err(describe_error)?)
        } else {
            None
        };
        let graphics = self
            .composition
            .borrow()
            .as_ref()
            .map(|composition| composition.graphics.clone());
        if let Some(graphics) = graphics {
            replacement
                .device
                .replace_graphics_device(&graphics)
                .map_err(describe_error)?;
        }
        // Stop observing the removed device before releasing its cached objects.
        *self.removal.borrow_mut() = removal;
        *self.resources.borrow_mut() = replacement;

        // Rebinding invalidates every surface, including currently unchanged
        // monitors. Posting avoids entering another window's state synchronously.
        for hwnd in self.windows.borrow().iter().copied() {
            // SAFETY: registered HWNDs remain live until their renderer is
            // dropped, on this same UI thread. PostMessage does not borrow state.
            unsafe {
                let _ = PostMessageW(
                    Some(HWND(hwnd as *mut core::ffi::c_void)),
                    WM_PAINT,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        }
        tracing::warn!("Recreated the display graphics device; all surfaces need redraw");
        Ok(())
    }

    pub(super) fn poll_device_loss(&self) -> Result<(), String> {
        let signaled = self
            .removal
            .borrow()
            .as_ref()
            .map_or(Ok(false), DeviceRemoval::is_signaled)
            .map_err(describe_error)?;
        if signaled {
            self.recover_device()?;
        }
        Ok(())
    }

    #[cfg(test)]
    pub(super) fn signal_device_loss_for_test(&self) -> Result<(), String> {
        let device = self.resources.borrow().device.clone();
        let removal = DeviceRemoval::new(&device).map_err(describe_error)?;
        // SAFETY: this test owns an initialized event, and exercises the same
        // notification path that D3D signals when a driver removes the device.
        unsafe { windows_graphics::Win32::System::Threading::SetEvent(removal.event) }
            .map_err(describe_error)?;
        *self.removal.borrow_mut() = Some(removal);
        Ok(())
    }

    pub(super) fn register(&self, hwnd: usize) {
        self.windows.borrow_mut().push(hwnd);
    }

    pub(super) fn unregister(&self, hwnd: usize) {
        let mut windows = self.windows.borrow_mut();
        if let Some(index) = windows.iter().position(|registered| *registered == hwnd) {
            windows.swap_remove(index);
        }
    }
}

/// The D3D registration keeps no Rust callback and crosses no thread boundary.
/// The UI thread observes the OS event from its existing message/timer pump.
struct DeviceRemoval {
    device: ID3D11Device4,
    event: HANDLE,
    cookie: u32,
}

impl DeviceRemoval {
    fn new(device: &GpuDevice) -> windows_graphics::core::Result<Self> {
        // The wrapper and generated bindings share windows-core 0.101. Query
        // through the public Interface trait rather than reinterpreting a wrapper.
        let device: ID3D11Device4 = device.d3d_device().cast()?;
        // SAFETY: creates a private manual-reset event; this guard owns its
        // registration and closes the handle only after unregistering it.
        let event = unsafe { CreateEventW(None, true, false, PCWSTR::null())? };
        // SAFETY: `event` is a live kernel event for this registration's lifetime.
        let cookie = match unsafe { device.RegisterDeviceRemovedEvent(event) } {
            Ok(cookie) => cookie,
            Err(error) => {
                // SAFETY: registration failed, so no device can retain the event.
                unsafe {
                    let _ = CloseHandle(event);
                }
                return Err(error);
            }
        };
        Ok(Self {
            device,
            event,
            cookie,
        })
    }

    fn is_signaled(&self) -> windows_graphics::core::Result<bool> {
        // SAFETY: this guard owns a live event; zero timeout never blocks the UI.
        match unsafe { WaitForSingleObject(self.event, 0) } {
            WAIT_OBJECT_0 => Ok(true),
            WAIT_TIMEOUT => Ok(false),
            _ => Err(Error::from_thread()),
        }
    }
}

impl Drop for DeviceRemoval {
    fn drop(&mut self) {
        // SAFETY: unregister first so D3D cannot signal a handle after it closes.
        // The original registering device remains alive throughout both calls.
        unsafe {
            self.device.UnregisterDeviceRemoved(self.cookie);
            let _ = CloseHandle(self.event);
        }
    }
}

fn create_device(force_warp: bool) -> windows_graphics::core::Result<GpuDevice> {
    if force_warp {
        GpuDevice::new_warp()
    } else {
        GpuDevice::new_or_warp()
    }
}

struct CompositionRuntime {
    graphics: CompositionGraphicsDevice,
    compositor: Compositor,
    _queue: QueueOwner,
}

struct Apartment(std::marker::PhantomData<Rc<()>>);

impl Apartment {
    fn new() -> Result<Self, String> {
        // SAFETY: initialization and its matching uninitialization are confined
        // to the owning UI/test thread by the surrounding Rc.
        unsafe {
            match RoInitialize(RO_INIT_SINGLETHREADED) {
                Ok(()) => {}
                Err(error) if error.code() == HRESULT(0x8001_0106_u32 as i32) => {
                    // A caller may already own an MTA (native test helpers do).
                    // Balance our own successful WinRT initialization there.
                    RoInitialize(RO_INIT_MULTITHREADED).map_err(describe_error)?;
                }
                Err(error) => return Err(describe_error(error)),
            }
        }
        Ok(Self(std::marker::PhantomData))
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: balances this thread's successful RoInitialize after all
        // graphics, queue and compositor resources have been released.
        unsafe { RoUninitialize() };
    }
}

struct QueueOwner(Option<DispatcherQueueController>);

impl QueueOwner {
    fn new() -> Result<Self, String> {
        if DispatcherQueue::GetForCurrentThread().is_ok() {
            return Ok(Self(None));
        }
        let options = DispatcherQueueOptions {
            dwSize: std::mem::size_of::<DispatcherQueueOptions>() as u32,
            threadType: DQTYPE_THREAD_CURRENT,
            apartmentType: DQTAT_COM_NONE,
        };
        // SAFETY: the apartment is already initialized. This controller uses
        // the existing UI thread and is shut down while that thread still pumps.
        let controller =
            unsafe { CreateDispatcherQueueController(options) }.map_err(describe_error)?;
        Ok(Self(Some(controller)))
    }
}

impl Drop for QueueOwner {
    fn drop(&mut self) {
        let Some(controller) = self.0.take() else {
            return;
        };
        let action = match controller.ShutdownQueueAsync() {
            Ok(action) => action,
            Err(error) => {
                tracing::warn!(%error, "Could not start graphics dispatcher shutdown");
                return;
            }
        };
        let mut quit = None;
        while action
            .Status()
            .is_ok_and(|status| status == AsyncStatus::Started)
        {
            let mut message = MSG::default();
            // SAFETY: targets are already released. The current thread must
            // pump queue shutdown callbacks until ShutdownQueueAsync completes.
            unsafe {
                while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                    if message.message == WM_QUIT {
                        quit = Some(message.wParam.0 as i32);
                    } else {
                        let _ = TranslateMessage(&message);
                        DispatchMessageW(&message);
                    }
                }
                if action
                    .Status()
                    .is_ok_and(|status| status == AsyncStatus::Started)
                {
                    let _ =
                        MsgWaitForMultipleObjectsEx(None, 100, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
                }
            }
        }
        if let Err(error) = action.GetResults() {
            tracing::warn!(%error, "Graphics dispatcher shutdown failed");
        }
        if let Some(exit_code) = quit {
            // SAFETY: preserve a quit message consumed by the nested pump.
            unsafe { PostQuitMessage(exit_code) };
        }
    }
}

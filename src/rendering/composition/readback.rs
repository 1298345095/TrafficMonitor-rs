//! Test-only GPU texture readback; never used by live window rendering.
use super::*;
use windows::Win32::Graphics::{
    Direct2D::ID2D1Bitmap1,
    Direct3D11::{
        D3D11_BOX, D3D11_CPU_ACCESS_READ, D3D11_MAP_READ, D3D11_MAPPED_SUBRESOURCE,
        D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING, ID3D11Texture2D,
    },
    Dxgi::IDXGISurface2,
};
impl Resources {
    pub(super) fn read_back(&self, context: &ID2D1DeviceContext, offset: POINT) -> Result<Vec<u8>> {
        let mut pixels =
            vec![
                0;
                usize::try_from(self.size.0).unwrap() * usize::try_from(self.size.1).unwrap() * 4
            ];
        // SAFETY: Flush completed inside BeginDraw. Copy only the returned atlas update rectangle,
        // then map our staging texture and copy initialized rows using the native row pitch.
        unsafe {
            let bitmap: ID2D1Bitmap1 = context.GetTarget()?.cast()?;
            let surface: IDXGISurface2 = bitmap.GetSurface()?.cast()?;
            let mut subresource = 0;
            let texture: ID3D11Texture2D = surface.GetResource(&raw mut subresource)?;
            let mut description = D3D11_TEXTURE2D_DESC::default();
            texture.GetDesc(&raw mut description);
            description.Width = self.size.0;
            description.Height = self.size.1;
            description.MipLevels = 1;
            description.ArraySize = 1;
            description.Usage = D3D11_USAGE_STAGING;
            description.BindFlags = 0;
            description.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0.cast_unsigned();
            description.MiscFlags = 0;
            let mut staging = None;
            self.d3d
                .CreateTexture2D(&raw const description, None, Some(&raw mut staging))?;
            let staging = staging.expect("staging texture created");
            let immediate = self.d3d.GetImmediateContext()?;
            let left = u32::try_from(offset.x).unwrap();
            let top = u32::try_from(offset.y).unwrap();
            let region = D3D11_BOX {
                left,
                top,
                front: 0,
                right: left + self.size.0,
                bottom: top + self.size.1,
                back: 1,
            };
            immediate.CopySubresourceRegion(
                &staging,
                0,
                0,
                0,
                0,
                &texture,
                subresource,
                Some(&raw const region),
            );
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            immediate.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&raw mut mapped))?;
            let stride = usize::try_from(mapped.RowPitch).unwrap();
            let row_bytes = usize::try_from(self.size.0).unwrap() * 4;
            for y in 0..usize::try_from(self.size.1).unwrap() {
                let source = std::slice::from_raw_parts(
                    mapped.pData.cast::<u8>().add(y * stride),
                    row_bytes,
                );
                pixels[y * row_bytes..(y + 1) * row_bytes].copy_from_slice(source);
            }
            immediate.Unmap(&staging, 0);
        }
        Ok(pixels)
    }
}

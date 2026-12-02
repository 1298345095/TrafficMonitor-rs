use super::*;
use windows::Win32::{
    Graphics::Imaging::{
        WICBitmapDitherTypeNone, WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnLoad,
    },
    UI::WindowsAndMessaging::{
        CreateIconFromResourceEx, DestroyIcon, IDI_APPLICATION, LR_DEFAULTCOLOR, LoadIconW,
    },
};

pub(crate) struct Icon(pub(crate) HICON);
impl Drop for Icon {
    fn drop(&mut self) {
        // SAFETY: these test icons are owned; the shared system icon is never wrapped here.
        unsafe {
            DestroyIcon(self.0).unwrap();
        }
    }
}
fn decode(bytes: &[u8]) -> (u32, u32, Vec<u8>) {
    let _apartment = Apartment::new().unwrap();
    // SAFETY: WIC reads the borrowed PNG and copies decoded pixels before all local owners drop.
    unsafe {
        let factory: IWICImagingFactory =
            windows_core::create_instance(&CLSID_WICImagingFactory).unwrap();
        let stream = SHCreateMemStream(Some(bytes)).unwrap();
        let decoder = factory
            .CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnLoad)
            .unwrap();
        let frame = decoder.GetFrame(0).unwrap();
        let converter = factory.CreateFormatConverter().unwrap();
        converter
            .Initialize(
                &frame,
                &GUID_WICPixelFormat32bppBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )
            .unwrap();
        let (mut width, mut height) = (0, 0);
        converter.GetSize(&raw mut width, &raw mut height).unwrap();
        let mut pixels = vec![0; (width * height * 4) as usize];
        converter
            .CopyPixels(std::ptr::null(), width * 4, &mut pixels)
            .unwrap();
        (width, height, pixels)
    }
}
pub(crate) fn icon(bits: u16, width: i32, pixels: &[u8], mask: [u8; 4]) -> Icon {
    // One-row icon resource: BITMAPINFOHEADER, padded bottom-up XOR row, then 1bpp AND row.
    const BITMAP_HEADER: usize = 40;
    const ICON_RESOURCE_VERSION: u32 = 0x0003_0000;
    let stride = pixels.len().next_multiple_of(4);
    let mut resource = vec![0; BITMAP_HEADER + stride + mask.len()];
    resource[..4].copy_from_slice(&u32::try_from(BITMAP_HEADER).unwrap().to_le_bytes());
    resource[4..8].copy_from_slice(&width.to_le_bytes());
    resource[8..12].copy_from_slice(&2_i32.to_le_bytes());
    resource[12..14].copy_from_slice(&1_u16.to_le_bytes());
    resource[14..16].copy_from_slice(&bits.to_le_bytes());
    resource[BITMAP_HEADER..BITMAP_HEADER + pixels.len()].copy_from_slice(pixels);
    resource[BITMAP_HEADER + stride..].copy_from_slice(&mask);
    // SAFETY: the complete resource is copied by Windows; the returned non-shared icon is owned.
    Icon(unsafe {
        CreateIconFromResourceEx(
            &resource,
            true,
            ICON_RESOURCE_VERSION,
            width,
            1,
            LR_DEFAULTCOLOR,
        )
        .unwrap()
    })
}

#[test]
fn shell_icon_is_borrowed_and_repeated_encodes_are_stable() {
    // SAFETY: LoadIconW returns a shared system icon; encode must not destroy it.
    let icon = unsafe { LoadIconW(None, IDI_APPLICATION) }.unwrap();
    let first = encode_icon_png(icon).unwrap();
    assert!(first.starts_with(b"\x89PNG\r\n\x1a\n"));
    assert_eq!(first, encode_icon_png(icon).unwrap());
    let (width, height, pixels) = decode(&first);
    assert!(width > 0 && height > 0);
    assert!(pixels.as_chunks::<4>().0.iter().any(|p| p[3] != 0));
}

#[test]
fn alpha_icon_keeps_dimensions_partial_alpha_and_opaque_rgb() {
    let icon = icon(
        32,
        4,
        &[
            0, 0, 0, 0, 16, 32, 48, 64, 32, 64, 96, 128, 64, 128, 192, 255,
        ],
        [0; 4],
    );
    let (width, height, pixels) = decode(&encode_icon_png(icon.0).unwrap());
    assert_eq!((width, height), (4, 1));
    assert_eq!(
        pixels
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| p[3])
            .collect::<Vec<_>>(),
        [0, 64, 128, 255]
    );
    assert_eq!(&pixels[12..], &[64, 128, 192, 255]);
}

#[test]
fn legacy_icon_and_mask_remains_transparent() {
    let icon = icon(24, 2, &[0, 0, 255, 0, 255, 0], [0x80, 0, 0, 0]);
    let (width, height, pixels) = decode(&encode_icon_png(icon.0).unwrap());
    assert_eq!((width, height), (2, 1));
    assert_eq!(pixels[3], 0);
    assert_eq!(&pixels[4..], &[0, 255, 0, 255]);
}

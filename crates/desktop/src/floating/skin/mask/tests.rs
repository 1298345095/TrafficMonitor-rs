use super::*;

fn image(name: &str, pixels: &[[u8; 4]]) -> MaskImage {
    const FILE_HEADER: usize = 14;
    const V4_HEADER: usize = 108;
    let offset = FILE_HEADER + V4_HEADER;
    let mut bmp = vec![0; offset + pixels.len() * 4];
    let size = u32::try_from(bmp.len()).unwrap();
    bmp[..2].copy_from_slice(b"BM");
    bmp[2..6].copy_from_slice(&size.to_le_bytes());
    bmp[10..14].copy_from_slice(&u32::try_from(offset).unwrap().to_le_bytes());
    bmp[14..18].copy_from_slice(&u32::try_from(V4_HEADER).unwrap().to_le_bytes());
    bmp[18..22].copy_from_slice(&i32::try_from(pixels.len()).unwrap().to_le_bytes());
    bmp[22..26].copy_from_slice(&1_i32.to_le_bytes());
    bmp[26..28].copy_from_slice(&1_u16.to_le_bytes());
    bmp[28..30].copy_from_slice(&32_u16.to_le_bytes());
    bmp[30..34].copy_from_slice(&3_u32.to_le_bytes()); // BI_BITFIELDS
    for (offset, mask) in [
        (54, 0x00ff_0000_u32),
        (58, 0x0000_ff00),
        (62, 0x0000_00ff),
        (66, 0xff00_0000),
    ] {
        bmp[offset..offset + 4].copy_from_slice(&mask.to_le_bytes());
    }
    for (target, pixel) in bmp[offset..].as_chunks_mut::<4>().0.iter_mut().zip(pixels) {
        target.copy_from_slice(pixel);
    }
    let path = std::env::temp_dir().join(format!("tm-wic-mask-{}-{name}.bmp", std::process::id()));
    std::fs::write(&path, bmp).unwrap();
    let image = MaskImage::load(&path).unwrap();
    // The loaded image is a snapshot, independent of the source path and decoder lifetime.
    std::fs::remove_file(path).unwrap();
    image
}

#[test]
fn threshold_uses_integer_mean_rgb_and_ignores_alpha() {
    let image = image(
        "threshold",
        &[
            [128, 128, 128, 0],
            [129, 129, 129, 0],
            [255, 0, 255, 0],
            [255, 0, 0, 255],
            [128, 129, 129, 64],
            [129, 129, 129, 255],
        ],
    );
    assert_eq!(image.coverage(6, 1).unwrap().pixels, [0, 1, 1, 0, 0, 1]);
}

#[test]
fn scaling_retains_mask_sides_at_fractional_and_integer_dpi_and_downsamples() {
    let image = image("scale", &[[0, 0, 0, 0], [255, 255, 255, 0]]);
    for dpi in [96, 144, 192] {
        let width = 8 * dpi / 96;
        let height = 4 * dpi / 96;
        let mask = image.coverage(width, height).unwrap();
        for row in mask.pixels.chunks_exact(usize::try_from(width).unwrap()) {
            assert_eq!(row[0], 0);
            assert_eq!(row[row.len() - 1], 1);
            assert!(row.windows(2).all(|pair| pair[0] <= pair[1]));
        }
    }
    assert_eq!(image.coverage(1, 1).unwrap().pixels, [0]);
}

#[test]
fn installed_regions_keep_layout_selection_empty_fallback_and_dpi() {
    use super::super::NativeSkin;
    use crate::{
        rendering::{composition::test_window::Window, hit_mask::Region},
        skins::{LegacySkin, SkinSettings},
    };
    use windows::Win32::Graphics::Gdi::{CreateRectRgn, GetWindowRgn, PtInRegion};
    let model = LegacySkin::read(Path::new("tests/fixtures/skins/legacy11")).unwrap();
    let mut skin = NativeSkin::load(model, SkinSettings::default()).unwrap();
    let window = Window::new(); // Hidden fixture HWND, never displayed on the input desktop.
    // SAFETY: the test owns this initially empty query region and releases it through Region.
    let region = Region::new(unsafe { CreateRectRgn(0, 0, 0, 0) }).unwrap();
    for kind in ["missing", "empty", "split"] {
        skin.mask_small = match kind {
            "missing" => None,
            "empty" => Some(image("empty", &[[0; 4], [0; 4]])),
            _ => Some(image("split", &[[0; 4], [255; 4]])),
        };
        skin.mask_large = None;
        for large in [false, true] {
            skin.settings.large = large;
            for dpi in [96, 144, 192] {
                skin.region(window.0, dpi).unwrap();
                let (width, height) = skin.pixel_size(dpi).unwrap();
                // SAFETY: these read-only region queries use a live hidden fixture and owned HRGN.
                unsafe {
                    assert!(GetWindowRgn(window.0, *region.0).0 > 0);
                    assert_eq!(
                        PtInRegion(*region.0, 0, height / 2).as_bool(),
                        large || kind != "split"
                    );
                    assert!(PtInRegion(*region.0, width - 1, height / 2).as_bool());
                    assert!(!PtInRegion(*region.0, width, height / 2).as_bool());
                }
            }
        }
    }
}

//! Generates the Outplayer SVG and PNG icon assets into `data/icons/hicolor/`.
//! Run with: `cargo test --test gen_icons -- --ignored --nocapture`

use std::fs;
use std::path::Path;

use cairo::{Context, Format, ImageSurface};
use outplayer::constants::APP_ID;
use outplayer::skin;

fn cairo_argb_to_rgba(src: &[u8], width: usize, height: usize, stride: usize) -> Vec<u8> {
    let mut out = vec![0_u8; width * height * 4];
    for y in 0..height {
        let row = &src[y * stride..y * stride + width * 4];
        for x in 0..width {
            let b = row[x * 4];
            let g = row[x * 4 + 1];
            let r = row[x * 4 + 2];
            let a = row[x * 4 + 3];
            let dst = (y * width + x) * 4;
            if a == 0 {
                out[dst..dst + 4].copy_from_slice(&[0, 0, 0, 0]);
            } else if a == 255 {
                out[dst..dst + 4].copy_from_slice(&[r, g, b, 255]);
            } else {
                let af = f32::from(a) / 255.0;
                out[dst] = (f32::from(r) / af).round().clamp(0.0, 255.0) as u8;
                out[dst + 1] = (f32::from(g) / af).round().clamp(0.0, 255.0) as u8;
                out[dst + 2] = (f32::from(b) / af).round().clamp(0.0, 255.0) as u8;
                out[dst + 3] = a;
            }
        }
    }
    out
}

#[test]
#[ignore]
fn generate_hicolor_icons() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let svg_dir = root.join("data/icons/hicolor/scalable/apps");
    fs::create_dir_all(&svg_dir).expect("create svg dir");
    fs::write(svg_dir.join(format!("{APP_ID}.svg")), skin::APP_ICON_SVG).expect("write svg");

    for size in [16_i32, 24, 32, 48, 64, 128, 256, 512] {
        let dir = root.join(format!("data/icons/hicolor/{size}x{size}/apps"));
        fs::create_dir_all(&dir).expect("create png dir");
        let mut surface = ImageSurface::create(Format::ARgb32, size, size).expect("surface");
        {
            let cr = Context::new(&surface).expect("context");
            skin::draw_app_icon(&cr, f64::from(size));
        }
        surface.flush();
        let stride = surface.stride() as usize;
        let data = surface.data().expect("surface data");
        let rgba = cairo_argb_to_rgba(&data, size as usize, size as usize, stride);
        let img = image::RgbaImage::from_raw(size as u32, size as u32, rgba).expect("rgba image");
        let out_path = dir.join(format!("{APP_ID}.png"));
        img.save(&out_path).expect("save png");
        println!("wrote {}", out_path.display());
    }

    let docs_img = root.join("docs/images");
    fs::create_dir_all(&docs_img).expect("create docs/images");
    fs::copy(
        root.join(format!("data/icons/hicolor/256x256/apps/{APP_ID}.png")),
        docs_img.join("icon.png"),
    )
    .expect("copy docs icon");
}

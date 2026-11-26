//! Micro-benchmark of the capture hot path on synthetic frames shaped like a real
//! three-monitor desk (Retina 1728x1117 pt @2x between two 1920x1080 @1x). No
//! screen access, no permission prompts:
//!
//! `cargo run --release -p snapjaw-core --example hotpath_bench`
//! `cargo run -p snapjaw-core --example hotpath_bench` (dev profile)
//!
//! Prints milliseconds per stage (best of a few runs).

use image::{Rgba, RgbaImage};
use snapjaw_core::compose::{GapFill, OutputResolution, crop};
use snapjaw_core::frames::{FrozenFrames, MonitorFrame};
use snapjaw_core::geometry::Rect;
use snapjaw_core::output::{EncodeOptions, encode, thumbnail};
use std::hint::black_box;
use std::time::Instant;

const RUNS: usize = 3;

fn main() {
    let frames = desk();
    let retina = &frames.frames[1].image;
    println!(
        "profile: {}",
        if cfg!(debug_assertions) {
            "dev"
        } else {
            "release"
        }
    );

    let bgra = retina.as_raw().clone();
    bench("xcap-style BGRA->RGBA convert, 3456x2234", || {
        xcap_convert(&bgra, 3456)
    });
    bench(
        "frame copy for snapjaw:// (as_raw().clone), 3456x2234",
        || retina.as_raw().clone(),
    );

    let all = frames.desktop_bounds().unwrap();
    let region = Rect::new(200, 150, 1200, 700); // on the Retina screen
    let screen = frames.frames[1].bounds;
    let mut composed_all = RgbaImage::new(1, 1);
    bench("compose all screens (11136x2234)", || {
        composed_all = crop(&frames, all, GapFill::Black, OutputResolution::Native).unwrap();
        composed_all.width()
    });
    let composed_screen = crop(&frames, screen, GapFill::Black, OutputResolution::Native).unwrap();
    bench("compose one Retina screen (3456x2234)", || {
        crop(&frames, screen, GapFill::Black, OutputResolution::Native).unwrap()
    });
    let composed_region = crop(&frames, region, GapFill::Black, OutputResolution::Native).unwrap();
    bench("compose region 1200x700 pt (2400x1400)", || {
        crop(&frames, region, GapFill::Black, OutputResolution::Native).unwrap()
    });

    for (name, img) in [
        ("region 2400x1400", &composed_region),
        ("screen 3456x2234", &composed_screen),
        ("all 11136x2234", &composed_all),
    ] {
        for level in [1u8, 6] {
            let opts = EncodeOptions {
                png_level: level,
                ..EncodeOptions::default()
            };
            let mut size = 0;
            bench(&format!("PNG level {level}, {name}"), || {
                let bytes = encode(img, &opts).unwrap();
                size = bytes.len();
                bytes
            });
            println!("    -> {} KB", size / 1024);
        }
        bench(&format!("thumbnail 320, {name}"), || thumbnail(img, 320));
        bench(&format!("image clone (Delivered->Doc), {name}"), || {
            img.clone()
        });
    }
}

/// What xcap 0.9 does per monitor on macOS after `CGWindowListCreateImage`: copy
/// the rows, swap B and R (kept as written there).
#[allow(clippy::chunks_exact_to_as_chunks)]
fn xcap_convert(bgra: &[u8], width: usize) -> Vec<u8> {
    let mut buf = Vec::with_capacity(bgra.len());
    for row in bgra.chunks_exact(width * 4) {
        buf.extend_from_slice(row);
    }
    for px in buf.chunks_exact_mut(4) {
        px.swap(0, 2);
    }
    buf
}

fn bench<T>(name: &str, mut f: impl FnMut() -> T) {
    let mut best = f64::MAX;
    for _ in 0..RUNS {
        let t = Instant::now();
        black_box(f());
        best = best.min(t.elapsed().as_secs_f64() * 1000.0);
    }
    println!("{best:>9.1} ms  {name}");
}

/// Noisy, UI-like synthetic content (flat areas, text-like detail) so PNG sizes and
/// times are in a realistic range.
fn content(w: u32, h: u32, seed: u32) -> RgbaImage {
    let mut x: u32 = seed.wrapping_mul(2_654_435_761) | 1;
    RgbaImage::from_fn(w, h, |px, py| {
        let band = (py / 40) % 6;
        if band < 4 && (px / 300) % 3 != 0 {
            Rgba([240, 240, 245, 255])
        } else {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            let v = (x & 0xff) as u8;
            Rgba([v, v / 2 + (px % 64) as u8, 255 - v, 255])
        }
    })
}

fn desk() -> FrozenFrames {
    let monitor = |id, bounds: Rect, scale: u32| MonitorFrame {
        monitor_id: id,
        bounds,
        image: content(bounds.width * scale, bounds.height * scale, id),
    };
    FrozenFrames {
        frames: vec![
            monitor(2, Rect::new(-1920, 37, 1920, 1080), 1),
            monitor(1, Rect::new(0, 0, 1728, 1117), 2),
            monitor(3, Rect::new(1728, 37, 1920, 1080), 1),
        ],
    }
}

//! Manual smoke test on a real desktop:
//! `cargo run -p snapjaw-core --example grab -- /tmp/desktop.png [png|jpeg|webp] [native|standard]`

use snapjaw_core::capture::{ScreenSource, XcapSource, pickable_windows};
use snapjaw_core::compose::{GapFill, OutputResolution, crop};
use snapjaw_core::output::{EncodeOptions, ImageFormat, encode};
use std::time::Instant;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "snapjaw-grab.png".into());

    let format = match std::env::args().nth(2).as_deref() {
        None | Some("png") => ImageFormat::Png,
        Some("jpeg") => ImageFormat::Jpeg,
        Some("webp") => ImageFormat::Webp,
        Some(other) => return Err(format!("unknown format {other:?}").into()),
    };
    let resolution = match std::env::args().nth(3).as_deref() {
        None | Some("native") => OutputResolution::Native,
        Some("standard") => OutputResolution::Standard,
        Some(other) => return Err(format!("unknown resolution {other:?}").into()),
    };

    let started = Instant::now();
    let frames = XcapSource.grab_all()?;
    println!(
        "grabbed {} monitor(s) in {:?}",
        frames.frames.len(),
        started.elapsed()
    );
    for f in &frames.frames {
        println!(
            "  monitor {} bounds {:?} scale {:.2}",
            f.monitor_id,
            f.bounds,
            f.scale()
        );
    }

    let desktop = frames.desktop_bounds().ok_or("no monitors")?;
    let image = crop(&frames, desktop, GapFill::Black, resolution)?;
    let opts = EncodeOptions {
        format,
        ..EncodeOptions::default()
    };
    let bytes = encode(&image, &opts)?;
    std::fs::write(&out, &bytes)?;
    println!(
        "wrote {out} ({}x{}, {:.2} MB)",
        image.width(),
        image.height(),
        bytes.len() as f64 / 1_048_576.0
    );

    let windows = pickable_windows(XcapSource.list_windows()?, Some(std::process::id()));
    println!(
        "{} pickable windows; frontmost app: {:?}",
        windows.len(),
        windows.first().map(|w| &w.app_name)
    );
    Ok(())
}

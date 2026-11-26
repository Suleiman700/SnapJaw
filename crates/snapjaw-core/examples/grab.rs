//! Manual smoke test on a real desktop:
//! `cargo run -p snapjaw-core --example grab -- /tmp/desktop.png`

use snapjaw_core::capture::{ScreenSource, XcapSource, pickable_windows};
use snapjaw_core::compose::{GapFill, crop};
use snapjaw_core::output::{ImageFormat, encode};
use std::time::Instant;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "snapjaw-grab.png".into());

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
    let image = crop(&frames, desktop, GapFill::Black)?;
    std::fs::write(&out, encode(&image, ImageFormat::Png, 90)?)?;
    println!("wrote {out} ({}x{})", image.width(), image.height());

    let windows = pickable_windows(XcapSource.list_windows()?, Some(std::process::id()));
    println!(
        "{} pickable windows; frontmost app: {:?}",
        windows.len(),
        windows.first().map(|w| &w.app_name)
    );
    Ok(())
}

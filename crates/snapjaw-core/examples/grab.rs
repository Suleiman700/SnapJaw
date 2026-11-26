//! Manual smoke test on a real desktop (needs Screen Recording permission on macOS):
//!
//! `cargo run --release -p snapjaw-core --example grab -- /tmp/desktop.png [png|jpeg|webp] [native|standard]`
//! `cargo run --release -p snapjaw-core --example grab -- compare /tmp/snapjaw-compare`
//!
//! Exits with an error when the window list looks broken (see `check_windows`).

use snapjaw_core::capture::{ScreenSource, XcapSource, frontmost_app, pickable_windows};
use snapjaw_core::compose::{GapFill, OutputResolution, crop};
use snapjaw_core::frames::FrozenFrames;
use snapjaw_core::output::{EncodeOptions, ImageFormat, encode};
use std::time::Instant;

type AnyResult<T> = Result<T, Box<dyn std::error::Error>>;

fn main() -> AnyResult<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let frames = grab()?;
    if args.first().map(String::as_str) == Some("compare") {
        let dir = args.get(1).map_or("snapjaw-compare", String::as_str);
        compare(&frames, dir)?;
    } else {
        let out = args.first().map_or("snapjaw-grab.png", String::as_str);
        let format = parse_format(args.get(1).map(String::as_str))?;
        let resolution = parse_resolution(args.get(2).map(String::as_str))?;
        write_one(&frames, out, format, resolution)?;
    }
    check_windows()
}

fn grab() -> AnyResult<FrozenFrames> {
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
    Ok(frames)
}

fn parse_format(arg: Option<&str>) -> AnyResult<ImageFormat> {
    Ok(match arg {
        None | Some("png") => ImageFormat::Png,
        Some("jpeg") => ImageFormat::Jpeg,
        Some("webp") => ImageFormat::Webp,
        Some(other) => return Err(format!("unknown format {other:?}").into()),
    })
}

fn parse_resolution(arg: Option<&str>) -> AnyResult<OutputResolution> {
    Ok(match arg {
        None | Some("native") => OutputResolution::Native,
        Some("standard") => OutputResolution::Standard,
        Some(other) => return Err(format!("unknown resolution {other:?}").into()),
    })
}

fn write_one(
    frames: &FrozenFrames,
    out: &str,
    format: ImageFormat,
    resolution: OutputResolution,
) -> AnyResult<()> {
    let desktop = frames.desktop_bounds().ok_or("no monitors")?;
    let image = crop(frames, desktop, GapFill::Black, resolution)?;
    let opts = EncodeOptions {
        format,
        ..EncodeOptions::default()
    };
    let bytes = encode(&image, &opts)?;
    std::fs::write(out, &bytes)?;
    println!(
        "wrote {out} ({}x{}, {:.2} MB)",
        image.width(),
        image.height(),
        bytes.len() as f64 / 1_048_576.0
    );
    Ok(())
}

/// One capture, written as PNG/JPEG/WebP at Native and Standard, with sizes and timings.
fn compare(frames: &FrozenFrames, dir: &str) -> AnyResult<()> {
    std::fs::create_dir_all(dir)?;
    let desktop = frames.desktop_bounds().ok_or("no monitors")?;
    for (res_name, resolution) in [
        ("native", OutputResolution::Native),
        ("standard", OutputResolution::Standard),
    ] {
        let started = Instant::now();
        let image = crop(frames, desktop, GapFill::Black, resolution)?;
        let crop_time = started.elapsed();
        for format in [ImageFormat::Png, ImageFormat::Jpeg, ImageFormat::Webp] {
            let started = Instant::now();
            let opts = EncodeOptions {
                format,
                ..EncodeOptions::default()
            };
            let bytes = encode(&image, &opts)?;
            let path = format!("{dir}/desktop-{res_name}.{}", format.extension());
            std::fs::write(&path, &bytes)?;
            println!(
                "{path}: {}x{}, {:.2} MB, crop {crop_time:?}, encode {:?}",
                image.width(),
                image.height(),
                bytes.len() as f64 / 1_048_576.0,
                started.elapsed()
            );
        }
    }
    Ok(())
}

/// Regression check for the 1a bug: on macOS only 2 windows were pickable and the
/// frontmost app was "Window Server". Prints counts and the frontmost app only.
fn check_windows() -> AnyResult<()> {
    let started = Instant::now();
    let all = XcapSource.list_windows()?;
    let own = Some(std::process::id());
    let windows = pickable_windows(all, own);
    let front = frontmost_app(&windows, own);
    println!(
        "{} pickable windows (listed in {:?}); frontmost app: {:?}",
        windows.len(),
        started.elapsed(),
        front
    );
    #[cfg(target_os = "macos")]
    {
        let raw = snapjaw_core::capture::macos::raw_windows()?;
        let layer0 = raw.iter().filter(|w| w.layer == 0).count();
        let untitled = raw
            .iter()
            .filter(|w| w.layer == 0 && w.title.is_empty())
            .count();
        println!(
            "  raw: {} on-screen, {layer0} at layer 0, {untitled} of those untitled",
            raw.len()
        );
    }
    if matches!(front, Some("Window Server" | "Dock")) {
        return Err(format!("frontmost app is a system surface: {front:?}").into());
    }
    if windows.is_empty() {
        return Err("no pickable windows; open an app window and re-run".into());
    }
    Ok(())
}

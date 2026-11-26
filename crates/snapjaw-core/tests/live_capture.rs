use snapjaw_core::capture::{ScreenSource, XcapSource};

#[test]
#[ignore = "needs a real display and (on macOS) Screen Recording permission"]
fn grab_all_returns_every_monitor_with_pixels() {
    let frames = XcapSource.grab_all().expect("capture");
    assert!(!frames.frames.is_empty());
    for f in &frames.frames {
        assert!(
            f.image.width() >= f.bounds.width,
            "image narrower than monitor bounds"
        );
        assert!(f.scale() >= 1.0);
    }
}

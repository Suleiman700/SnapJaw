//! macOS: press the system play/pause key (`NX_KEYTYPE_PLAY`) by posting a
//! system-defined event, like the keyboard's media key. macOS only delivers
//! synthetic events from apps with Accessibility permission.

use super::{MediaControl, Paused};
use crate::error::{Error, Result};
use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSEventType};
use objc2_core_graphics::{CGEvent, CGEventTapLocation};
use objc2_foundation::NSPoint;

pub const NEEDS_ACCESSIBILITY: &str = "\"Also pause media\" needs Accessibility permission. Turn SnapJaw on in System Settings → Privacy & Security → Accessibility.";

/// `NX_KEYTYPE_PLAY` from IOKit's `ev_keymap.h`.
const NX_KEYTYPE_PLAY: isize = 16;
/// `NSEventSubtype` for auxiliary-control (media) buttons.
const AUX_CONTROL_BUTTONS: i16 = 8;

pub struct MediaKey;

fn accessibility_trusted() -> bool {
    #[link(name = "ApplicationServices", kind = "framework")]
    unsafe extern "C" {
        fn AXIsProcessTrusted() -> u8;
    }
    // SAFETY: takes no arguments and only reads this process's trust state.
    unsafe { AXIsProcessTrusted() != 0 }
}

/// Key down then key up, posted to the HID event tap.
fn press_play_pause() {
    for state in [0x0a_isize, 0x0b] {
        let flags = NSEventModifierFlags::from_bits_retain((state << 8) as usize);
        let event = NSEvent::otherEventWithType_location_modifierFlags_timestamp_windowNumber_context_subtype_data1_data2(
            NSEventType::SystemDefined,
            NSPoint::new(0.0, 0.0),
            flags,
            0.0,
            0,
            None,
            AUX_CONTROL_BUTTONS,
            (NX_KEYTYPE_PLAY << 16) | (state << 8),
            -1,
        );
        if let Some(cg) = event.and_then(|e| e.CGEvent()) {
            CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&cg));
        }
    }
}

impl MediaControl for MediaKey {
    fn pause(&self) -> Result<Paused> {
        if !accessibility_trusted() {
            return Err(Error::MediaUnavailable(NEEDS_ACCESSIBILITY));
        }
        press_play_pause();
        Ok(Paused::Toggled)
    }

    fn resume(&self, paused: Paused) -> Result<()> {
        if paused == Paused::Toggled && accessibility_trusted() {
            press_play_pause();
        }
        Ok(())
    }
}

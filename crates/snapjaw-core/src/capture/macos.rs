//! macOS window list read straight from `CGWindowListCopyWindowInfo`, in one call.
//!
//! `xcap::Window` drops every window without a `kCGWindowName` or with
//! `kCGWindowSharingState == 0`, and re-reads the whole list for every getter.
//! Here a missing title or owner is just empty, and system surfaces are filtered
//! by layer in `normal_windows` instead.

use super::RawWindow;
use crate::error::{Error, Result};
use crate::geometry::Rect;
use objc2_core_foundation::{CFArray, CFDictionary, CFNumber, CFNumberType, CFString, CGRect};
use objc2_core_graphics::{
    CGRectMakeWithDictionaryRepresentation, CGWindowListCopyWindowInfo, CGWindowListOption,
    kCGWindowAlpha, kCGWindowBounds, kCGWindowLayer, kCGWindowName, kCGWindowNumber,
    kCGWindowOwnerName, kCGWindowOwnerPID,
};
use std::ffi::c_void;

/// On-screen windows, front to back, in points (the same units as monitor bounds).
pub fn raw_windows() -> Result<Vec<RawWindow>> {
    let list = CGWindowListCopyWindowInfo(
        CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements,
        0,
    )
    .ok_or_else(|| Error::Capture("window list unavailable".into()))?;
    let list: &CFArray = &list;
    let mut out = Vec::new();
    for i in 0..list.count() {
        // SAFETY: every element of the window list is a CFDictionary.
        let dict = unsafe { list.value_at_index(i) } as *const CFDictionary;
        if dict.is_null() {
            continue;
        }
        // SAFETY: non-null and kept alive by `list` for this iteration.
        let dict = unsafe { &*dict };
        // SAFETY (all key statics below): constant CFStrings exported by CoreGraphics.
        let (Some(id), Some(pid), Some(rect)) = (
            number_i64(dict, unsafe { kCGWindowNumber }),
            number_i64(dict, unsafe { kCGWindowOwnerPID }),
            bounds(dict),
        ) else {
            continue;
        };
        out.push(RawWindow {
            id: id as u32,
            pid: pid as u32,
            owner: string(dict, unsafe { kCGWindowOwnerName }).unwrap_or_default(),
            title: string(dict, unsafe { kCGWindowName }).unwrap_or_default(),
            layer: number_i64(dict, unsafe { kCGWindowLayer }).unwrap_or(0) as i32,
            alpha: number_f64(dict, unsafe { kCGWindowAlpha }).unwrap_or(1.0),
            bounds: Rect::new(
                rect.origin.x.round() as i32,
                rect.origin.y.round() as i32,
                rect.size.width.max(0.0).round() as u32,
                rect.size.height.max(0.0).round() as u32,
            ),
        });
    }
    Ok(out)
}

fn value(dict: &CFDictionary, key: &CFString) -> Option<*const c_void> {
    // SAFETY: `key` is a valid CFString; a missing key returns null.
    let v = unsafe { dict.value((key as *const CFString).cast()) };
    (!v.is_null()).then_some(v)
}

fn number_i64(dict: &CFDictionary, key: &CFString) -> Option<i64> {
    let n = value(dict, key)? as *const CFNumber;
    let mut out: i64 = 0;
    // SAFETY: the window-info keys used with this helper hold CFNumbers.
    unsafe { (*n).value(CFNumberType::SInt64Type, (&mut out as *mut i64).cast()) }.then_some(out)
}

fn number_f64(dict: &CFDictionary, key: &CFString) -> Option<f64> {
    let n = value(dict, key)? as *const CFNumber;
    let mut out: f64 = 0.0;
    // SAFETY: as above.
    unsafe { (*n).value(CFNumberType::Float64Type, (&mut out as *mut f64).cast()) }.then_some(out)
}

fn string(dict: &CFDictionary, key: &CFString) -> Option<String> {
    let s = value(dict, key)? as *const CFString;
    // SAFETY: owner and name keys hold CFStrings.
    Some(unsafe { (*s).to_string() })
}

fn bounds(dict: &CFDictionary) -> Option<CGRect> {
    // SAFETY: kCGWindowBounds is a constant CFString and holds a CFDictionary.
    let d = value(dict, unsafe { kCGWindowBounds })? as *const CFDictionary;
    let mut rect = CGRect::default();
    // SAFETY: `d` is a valid bounds dictionary; `rect` is a valid out pointer.
    unsafe { CGRectMakeWithDictionaryRepresentation(Some(&*d), &mut rect) }.then_some(rect)
}

use crate::mode::CaptureMode;
use chrono::NaiveDateTime;
use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

pub const DEFAULT_PATTERN: &str = "{app}_{stamp}_{rand}";
/// Used when a pattern expands to nothing.
const FALLBACK: &str = "SnapJaw";
const ILLEGAL: &str = "/\\:*?\"<>|";
const APP_SLUG_MAX: usize = 40;
/// Maximum stem length in bytes (leaves room for extensions and `(N)` suffixes).
pub(crate) const MAX_STEM_BYTES: usize = 200;

/// Values available to filename pattern tokens.
pub struct NameContext<'a> {
    pub at: NaiveDateTime,
    pub mode: CaptureMode,
    pub n: u32,
    /// Raw app/process name (e.g. "Google Chrome", "chrome.exe"); slugged by `app_slug`.
    pub app: Option<&'a str>,
    /// Exactly the digits to use for `{rand}` (callers use `random_digits()`; tests pass fixed values).
    pub rand: &'a str,
}

/// Expand the placeholders (`{app}`, `{stamp}`, `{rand}`, `{day}`, `{month}`, `{year}`,
/// `{hour}`, `{minute}`, `{second}`, `{date}`, `{time}`, `{mode}`, `{n}`) in free text,
/// then make the result a safe filename stem on every OS. Unknown `{...}` stays literal.
pub fn expand_pattern(pattern: &str, ctx: &NameContext<'_>) -> String {
    let at = ctx.at;
    let fmt = |f: &str| at.format(f).to_string();
    let raw = pattern
        .replace("{app}", &app_slug(ctx.app))
        .replace("{stamp}", &fmt("%d%m%y%H%M%S"))
        .replace("{rand}", ctx.rand)
        .replace("{day}", &fmt("%d"))
        .replace("{month}", &fmt("%m"))
        .replace("{year}", &fmt("%Y"))
        .replace("{hour}", &fmt("%H"))
        .replace("{minute}", &fmt("%M"))
        .replace("{second}", &fmt("%S"))
        .replace("{date}", &fmt("%Y-%m-%d"))
        .replace("{time}", &fmt("%H.%M.%S"))
        .replace("{mode}", ctx.mode.as_str())
        .replace("{n}", &ctx.n.to_string());
    let cleaned: String = raw
        .chars()
        .map(|c| {
            if c.is_control() || ILLEGAL.contains(c) {
                '-'
            } else {
                c
            }
        })
        .collect();
    let trimmed = cleaned.trim().trim_end_matches(['.', ' ']);
    let capped = trim_to_bytes(trimmed, MAX_STEM_BYTES).trim_end_matches(['.', ' ']);
    if capped.is_empty() {
        FALLBACK.to_string()
    } else if capped.starts_with('.') || is_windows_reserved(capped) {
        format!("_{capped}")
    } else {
        capped.to_string()
    }
}

/// Longest prefix of `s` that is at most `max` bytes, cut on a char boundary.
fn trim_to_bytes(s: &str, max: usize) -> &str {
    let mut end = s.len().min(max);
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

/// True when the part before the first `.` is a Windows reserved device name
/// (`CON`, `PRN`, `AUX`, `NUL`, `COM1`-`COM9`, `LPT1`-`LPT9`), case-insensitively.
pub(crate) fn is_windows_reserved(name: &str) -> bool {
    let base = name.split('.').next().unwrap_or("").trim_end();
    let upper = base.to_ascii_uppercase();
    matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ["COM", "LPT"].iter().any(|p| {
            upper
                .strip_prefix(p)
                .is_some_and(|d| matches!(d.as_bytes(), [b'1'..=b'9']))
        })
}

/// Lowercase ASCII slug of an app/process name: one trailing `.exe`/`.app` removed,
/// other characters become `-` (runs collapsed, ends trimmed), max 40 chars,
/// `"screen"` when nothing is left.
pub fn app_slug(name: Option<&str>) -> String {
    let lower = name.unwrap_or("").trim().to_lowercase();
    let base = [".exe", ".app"]
        .iter()
        .find_map(|ext| lower.strip_suffix(ext))
        .unwrap_or(&lower);
    let mut slug = String::new();
    for c in base.chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c);
        } else if !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.trim_matches('-');
    let capped: String = slug.chars().take(APP_SLUG_MAX).collect();
    let capped = capped.trim_end_matches('-');
    if capped.is_empty() {
        "screen".to_string()
    } else {
        capped.to_string()
    }
}

/// `count` random ASCII digits. NOT cryptographically secure: only for making
/// file names unlikely to collide.
pub fn random_digits(count: usize) -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64);
    let seed = COUNTER.fetch_add(1, Ordering::Relaxed);
    let state = RandomState::new();
    let mut out = String::with_capacity(count);
    let mut round = 0u64;
    while out.len() < count {
        let mut h = state.build_hasher();
        h.write_u64(seed);
        h.write_u64(nanos);
        h.write_u64(round);
        let mut v = h.finish();
        // 19 digits always fit in a u64; the top ones are slightly biased, which is fine here.
        for _ in 0..19 {
            if out.len() == count {
                break;
            }
            out.push(char::from(b'0' + (v % 10) as u8));
            v /= 10;
        }
        round += 1;
    }
    out
}

/// `dir/stem.ext`, or `dir/stem (N).ext` with the first free N ≥ 2.
pub fn unique_path(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let first = dir.join(format!("{stem}.{ext}"));
    if !first.exists() {
        return first;
    }
    (2u32..)
        .map(|i| dir.join(format!("{stem} ({i}).{ext}")))
        .find(|p| !p.exists())
        .expect("unbounded range always finds a free name")
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn at() -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 11, 26)
            .unwrap()
            .and_hms_opt(14, 30, 5)
            .unwrap()
    }

    fn ctx<'a>(app: Option<&'a str>) -> NameContext<'a> {
        NameContext {
            at: at(),
            mode: CaptureMode::Region,
            n: 1,
            app,
            rand: "482913",
        }
    }

    fn expand(pattern: &str) -> String {
        expand_pattern(pattern, &ctx(Some("Google Chrome")))
    }

    #[test]
    fn default_pattern() {
        assert_eq!(expand(DEFAULT_PATTERN), "google-chrome_261126143005_482913");
    }

    #[test]
    fn legacy_tokens_still_work() {
        assert_eq!(
            expand("SnapJaw {date} {time}"),
            "SnapJaw 2026-11-26 14.30.05"
        );
    }

    #[test]
    fn free_text_with_new_tokens() {
        assert_eq!(
            expand("Shot {day}{month}{year} {hour}-{minute}-{second}"),
            "Shot 26112026 14-30-05"
        );
    }

    #[test]
    fn unknown_token_stays_literal() {
        assert_eq!(expand("a{nope}b"), "a{nope}b");
    }

    #[test]
    fn mode_and_counter_tokens() {
        let c = NameContext {
            mode: CaptureMode::AllScreens,
            n: 7,
            ..ctx(None)
        };
        assert_eq!(expand_pattern("{mode}-{n}", &c), "all_screens-7");
    }

    #[test]
    fn illegal_characters_are_replaced() {
        assert_eq!(expand("a/b:c*d?\"e<f>g|h\\i"), "a-b-c-d--e-f-g-h-i");
    }

    #[test]
    fn blank_result_falls_back() {
        assert_eq!(expand("  .. "), "SnapJaw");
        assert_eq!(expand("shot. "), "shot");
    }

    #[test]
    fn long_multibyte_pattern_is_capped_on_char_boundary() {
        let out = expand(&"é€".repeat(100));
        assert!(out.len() <= 200, "{}", out.len());
        assert!(!out.is_empty());
        assert!(out.chars().all(|c| c == 'é' || c == '€'));
    }

    #[test]
    fn windows_reserved_names_get_prefix() {
        assert_eq!(expand("nul"), "_nul");
        assert_eq!(expand("COM3"), "_COM3");
        assert_eq!(expand("Con.backup"), "_Con.backup");
        assert_eq!(expand("lpt9"), "_lpt9");
        assert_eq!(expand("COM0"), "COM0");
        assert_eq!(expand("console"), "console");
    }

    #[test]
    fn leading_dot_gets_prefix() {
        assert_eq!(expand(".hidden"), "_.hidden");
    }

    #[test]
    fn control_characters_are_replaced() {
        assert_eq!(expand("a\u{7}b\u{1f}c"), "a-b-c");
    }

    #[test]
    fn app_slug_examples() {
        assert_eq!(app_slug(Some("Google Chrome")), "google-chrome");
        assert_eq!(app_slug(Some("chrome.exe")), "chrome");
        assert_eq!(app_slug(Some("Safari.app")), "safari");
        assert_eq!(app_slug(Some("  ")), "screen");
        assert_eq!(app_slug(None), "screen");
        assert_eq!(app_slug(Some("微信")), "screen");
        assert_eq!(app_slug(Some("A  --  B!!")), "a-b");
        assert_eq!(app_slug(Some("CHROME.EXE")), "chrome");
        assert_eq!(app_slug(Some(&"x".repeat(100))).len(), 40);
    }

    #[test]
    fn random_digits_are_digits() {
        let d = random_digits(6);
        assert_eq!(d.len(), 6);
        assert!(d.chars().all(|c| c.is_ascii_digit()));
        assert_eq!(random_digits(25).len(), 25);
        assert_eq!(random_digits(0), "");
        let all: Vec<String> = (0..20).map(|_| random_digits(6)).collect();
        assert!(all.iter().any(|x| x != &all[0]));
    }

    #[test]
    fn unique_path_adds_counter() {
        let dir = tempfile::tempdir().unwrap();
        let first = unique_path(dir.path(), "shot", "png");
        assert_eq!(first, dir.path().join("shot.png"));
        std::fs::write(&first, b"x").unwrap();
        assert_eq!(
            unique_path(dir.path(), "shot", "png"),
            dir.path().join("shot (2).png")
        );
    }
}

//! Zero-dependency pure-Rust core library for FlickyCut on Android (`libflickycut_core.so`).
//!
//! Directly reuses FlickyCut's platform-independent modules from `app/` via `#[path = ...]`
//! with zero code duplication and zero modifications to `app/*.rs`.
//!
//! Exports:
//! - Clean C ABI (`fc_core_*`) for native callers and tests.
//! - Minimal JNI entrypoints (`Java_app_flickycut_NativeBridge_*`) matching `NativeBridge.kt`
//!   without pulling in the `jni` crate.

#![allow(dead_code, unused_imports)]

use std::ffi::{CStr, CString, c_char, c_void};
use std::ptr;
use std::slice;
use std::sync::{Mutex, OnceLock};

// Minimal platform shim required only by `app/lang.rs::choose()`.
// On Android, platform-layer dialog locale sync is handled by `NativeBridge.kt`.
mod platform {
    pub fn set_language(_vietnamese: bool) {}
}

// Re-export FlickyCut's pure-Rust, Windows-independent modules directly from `app/`.
#[path = "../../../app/beats.rs"]
pub mod beats;
#[path = "../../../app/compound.rs"]
pub mod compound;
#[path = "../../../app/json.rs"]
pub mod json;
#[path = "../../../app/lang.rs"]
pub mod lang;
#[path = "../../../app/loudness.rs"]
pub mod loudness;
#[path = "../../../app/lut.rs"]
pub mod lut;
#[path = "../../../app/markers.rs"]
pub mod markers;
#[path = "../../../app/motion.rs"]
pub mod motion;
#[path = "../../../app/mp3.rs"]
pub mod mp3;
#[path = "../../../app/mp4.rs"]
pub mod mp4;
#[path = "../../../app/project.rs"]
pub mod project;
#[path = "../../../app/queue.rs"]
pub mod queue;
#[path = "../../../app/ramp.rs"]
pub mod ramp;
#[path = "../../../app/recent.rs"]
pub mod recent;
#[path = "../../../app/scopes.rs"]
pub mod scopes;
#[path = "../../../app/silence.rs"]
pub mod silence;
#[path = "../../../app/srt.rs"]
pub mod srt;
#[path = "../../../app/stabilize.rs"]
pub mod stabilize;
#[path = "../../../app/stretch.rs"]
pub mod stretch;
#[path = "../../../app/timeline.rs"]
pub mod timeline;
#[path = "../../../app/track.rs"]
pub mod track;
#[path = "../../../app/words.rs"]
pub mod words;

/// Matches `FC_ABI` in `platform/fc_platform.h`.
pub const FC_ABI: i32 = 21;

/// Status codes matching `platform/fc_platform.h`.
pub const FC_OK: i32 = 0;
pub const FC_FAIL: i32 = -1;
pub const FC_BAD_HANDLE: i32 = -2;
pub const FC_BUSY: i32 = -3;
pub const FC_EOS: i32 = -4;
pub const FC_NO_STREAM: i32 = -5;
pub const FC_UNSUPPORTED: i32 = -6;
pub const FC_LOST: i32 = -7;

const CORE_VERSION_STR: &str = env!("CARGO_PKG_VERSION");
static CORE_VERSION_C: &CStr = match CStr::from_bytes_with_nul(concat!(env!("CARGO_PKG_VERSION"), "\0").as_bytes()) {
    Ok(s) => s,
    Err(_) => c"0.1.0",
};

fn last_error_slot() -> &'static Mutex<String> {
    static LAST_ERR: OnceLock<Mutex<String>> = OnceLock::new();
    LAST_ERR.get_or_init(|| Mutex::new(String::new()))
}

fn set_last_error(msg: impl Into<String>) {
    if let Ok(mut guard) = last_error_slot().lock() {
        *guard = msg.into();
    }
}

fn get_last_error() -> String {
    last_error_slot()
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default()
}

// ---------------------------------------------------------------------------
// Pure C ABI (`fc_core_*`)
// ---------------------------------------------------------------------------

/// Returns the `FC_ABI` version implemented by this core library (21).
#[unsafe(no_mangle)]
pub extern "C" fn fc_core_abi() -> i32 {
    FC_ABI
}

/// Returns a static null-terminated UTF-8 version string for `flickycut_core`.
#[unsafe(no_mangle)]
pub extern "C" fn fc_core_version() -> *const c_char {
    CORE_VERSION_C.as_ptr()
}

/// Returns FlickyCut's timeline tick rate (`705_600_000` ticks/second).
#[unsafe(no_mangle)]
pub extern "C" fn fc_core_ticks_per_sec() -> i64 {
    timeline::TICKS
}

/// Validates UTF-8 JSON bytes using FlickyCut's real `app/json.rs` parser.
///
/// Returns `1` if valid JSON, `0` if invalid, null, or invalid UTF-8.
#[unsafe(no_mangle)]
pub extern "C" fn fc_core_validate_json(ptr: *const c_char, len: usize) -> i32 {
    if ptr.is_null() {
        return 0;
    }
    let bytes = unsafe { slice::from_raw_parts(ptr as *const u8, len) };
    let Ok(text) = std::str::from_utf8(bytes) else {
        return 0;
    };
    if json::parse(text).is_some() { 1 } else { 0 }
}

/// Parses UTF-8 SubRip (`.srt`) bytes using FlickyCut's real `app/srt.rs` parser
/// and returns the number of valid cues, or `-1` on null/invalid UTF-8.
#[unsafe(no_mangle)]
pub extern "C" fn fc_core_parse_srt_count(ptr: *const c_char, len: usize) -> i32 {
    if ptr.is_null() {
        return -1;
    }
    let bytes = unsafe { slice::from_raw_parts(ptr as *const u8, len) };
    let Ok(text) = std::str::from_utf8(bytes) else {
        return -1;
    };
    let count = srt::parse(text).len();
    i32::try_from(count).unwrap_or(i32::MAX)
}

/// Validates UTF-8 Adobe/Resolve `.cube` 3D LUT bytes using FlickyCut's real `app/lut.rs` parser.
///
/// Returns the LUT edge size (`2..=65`) on success, or `0` on null, invalid UTF-8, or parse error.
#[unsafe(no_mangle)]
pub extern "C" fn fc_core_validate_cube(ptr: *const c_char, len: usize) -> i32 {
    if ptr.is_null() {
        return 0;
    }
    let bytes = unsafe { slice::from_raw_parts(ptr as *const u8, len) };
    let Ok(text) = std::str::from_utf8(bytes) else {
        return 0;
    };
    match lut::parse_cube(text) {
        Ok(cube) => i32::try_from(cube.size).unwrap_or(0),
        Err(_) => 0,
    }
}

/// Returns the integer percentage (`0..=100`) of dead air removable using
/// `silence::SilenceConfig::default()`, or `0` on invalid arguments.
#[unsafe(no_mangle)]
pub extern "C" fn fc_core_silence_saved_pct(
    samples: *const f32,
    frames: usize,
    channels: usize,
    sample_rate: u32,
) -> i32 {
    if samples.is_null() || frames == 0 || channels == 0 || sample_rate == 0 {
        return 0;
    }
    let Some(total_samples) = frames.checked_mul(channels) else {
        return 0;
    };
    let buf = unsafe { slice::from_raw_parts(samples, total_samples) };
    let cfg = silence::SilenceConfig::default();
    let spans = silence::detect_keep_spans(buf, channels, sample_rate, &cfg);
    let ratio = silence::saved_ratio(&spans, frames);
    (ratio * 100.0).round().clamp(0.0, 100.0) as i32
}

/// Measures integrated loudness (LUFS-lite) for interleaved PCM `f32` audio
/// using `loudness::measure_loudness`, returning `-120.0` on invalid arguments.
#[unsafe(no_mangle)]
pub extern "C" fn fc_core_measure_lufs(
    samples: *const f32,
    frames: usize,
    channels: usize,
    sample_rate: u32,
    target_lufs: f32,
) -> f32 {
    if samples.is_null() || frames == 0 || channels == 0 || sample_rate == 0 {
        return -120.0;
    }
    let Some(total_samples) = frames.checked_mul(channels) else {
        return -120.0;
    };
    let buf = unsafe { slice::from_raw_parts(samples, total_samples) };
    loudness::measure_loudness(buf, channels, sample_rate, target_lufs).lufs
}

/// Builds a `markers::MarkerList::from_beats` from `beats_100ns` and returns
/// the UTF-8 byte length of its exported YouTube/TikTok chapter text.
#[unsafe(no_mangle)]
pub extern "C" fn fc_core_markers_chapters_len(beats_100ns: *const i64, count: usize) -> usize {
    if beats_100ns.is_null() || count == 0 {
        return 0;
    }
    let beats = unsafe { slice::from_raw_parts(beats_100ns, count) };
    let list = markers::MarkerList::from_beats(beats, 1, markers::MARKER_COLORS[0]);
    list.export_chapters().len()
}

// ---------------------------------------------------------------------------
// Minimal zero-dependency JNI glue (`app.flickycut.NativeBridge`)
// ---------------------------------------------------------------------------

// Opaque JNI handles. `JNIEnv` is `*mut *const JNINativeInterface_`.
type JniEnv = *mut *const *const c_void;
type JClass = *mut c_void;
type JString = *mut c_void;
type JBoolean = u8;
type JInt = i32;
type JLong = i64;

// Verified against OpenJDK 21 `include/jni.h` (`struct JNINativeInterface_`):
const JNI_NEW_STRING_UTF: usize = 167;
const JNI_GET_STRING_UTF_CHARS: usize = 169;
const JNI_RELEASE_STRING_UTF_CHARS: usize = 170;

type NewStringUtfFn = unsafe extern "system" fn(JniEnv, *const c_char) -> JString;
type GetStringUtfCharsFn = unsafe extern "system" fn(JniEnv, JString, *mut JBoolean) -> *const c_char;
type ReleaseStringUtfCharsFn = unsafe extern "system" fn(JniEnv, JString, *const c_char);

/// Converts a JNI `jstring` to an owned Rust `String`. Returns `None` if `env` or `s` is null.
unsafe fn jstring_to_string(env: JniEnv, s: JString) -> Option<String> {
    if env.is_null() || s.is_null() {
        return None;
    }
    unsafe {
        let vtable = *env;
        if vtable.is_null() {
            return None;
        }
        let get_fn: GetStringUtfCharsFn = std::mem::transmute(*vtable.add(JNI_GET_STRING_UTF_CHARS));
        let rel_fn: ReleaseStringUtfCharsFn = std::mem::transmute(*vtable.add(JNI_RELEASE_STRING_UTF_CHARS));
        let chars = get_fn(env, s, ptr::null_mut());
        if chars.is_null() {
            return None;
        }
        let out = CStr::from_ptr(chars).to_string_lossy().into_owned();
        rel_fn(env, s, chars);
        Some(out)
    }
}

/// Allocates a JNI `jstring` from a Rust `&str`. Returns null if `env` is null.
unsafe fn string_to_jstring(env: JniEnv, s: &str) -> JString {
    if env.is_null() {
        return ptr::null_mut();
    }
    unsafe {
        let vtable = *env;
        if vtable.is_null() {
            return ptr::null_mut();
        }
        let new_fn: NewStringUtfFn = std::mem::transmute(*vtable.add(JNI_NEW_STRING_UTF));
        let cstr = CString::new(s).unwrap_or_else(|_| CString::new(s.replace('\0', "")).unwrap_or_default());
        new_fn(env, cstr.as_ptr())
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_flickycut_NativeBridge_nativeAbiVersion(_env: JniEnv, _cls: JClass) -> JInt {
    fc_core_abi()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_flickycut_NativeBridge_nativeCoreVersion(env: JniEnv, _cls: JClass) -> JString {
    unsafe { string_to_jstring(env, CORE_VERSION_STR) }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_flickycut_NativeBridge_nativeTicksPerSec(_env: JniEnv, _cls: JClass) -> JLong {
    fc_core_ticks_per_sec()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_flickycut_NativeBridge_nativeValidateProjectJson(
    env: JniEnv,
    _cls: JClass,
    json_str: JString,
) -> JBoolean {
    let Some(text) = (unsafe { jstring_to_string(env, json_str) }) else {
        return 0;
    };
    if fc_core_validate_json(text.as_ptr() as *const c_char, text.len()) != 0 {
        1
    } else {
        0
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_flickycut_NativeBridge_nativeCountSrtCues(
    env: JniEnv,
    _cls: JClass,
    srt_str: JString,
) -> JInt {
    let Some(text) = (unsafe { jstring_to_string(env, srt_str) }) else {
        return -1;
    };
    fc_core_parse_srt_count(text.as_ptr() as *const c_char, text.len())
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_flickycut_NativeBridge_nativeInit(
    _env: JniEnv,
    _cls: JClass,
    _width: JInt,
    _height: JInt,
) -> JInt {
    FC_OK
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_flickycut_NativeBridge_nativeShutdown(_env: JniEnv, _cls: JClass) {}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_flickycut_NativeBridge_nativeSetLanguage(
    _env: JniEnv,
    _cls: JClass,
    vietnamese: JBoolean,
) {
    lang::choose(vietnamese == 0);
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_flickycut_NativeBridge_nativeOpenMedia(
    _env: JniEnv,
    _cls: JClass,
    _path: JString,
) -> JLong {
    set_last_error("Android NDK media decoder (libfc_platform.so) is not linked yet.");
    0
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_flickycut_NativeBridge_nativeCloseMedia(
    _env: JniEnv,
    _cls: JClass,
    _handle: JLong,
) -> JInt {
    FC_OK
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_flickycut_NativeBridge_nativeSeekMedia(
    _env: JniEnv,
    _cls: JClass,
    _handle: JLong,
    _time_ticks: JLong,
) -> JInt {
    FC_OK
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_flickycut_NativeBridge_nativeRenderExport(
    _env: JniEnv,
    _cls: JClass,
    _project_json: JString,
    _width: JInt,
    _height: JInt,
    _fps: JInt,
    _codec: JString,
    _bitrate_mbps: JInt,
    _audio_only: JBoolean,
    _audio_format: JString,
    _output_path: JString,
) -> JInt {
    set_last_error("Android NDK export encoder (libfc_platform.so) is not linked yet.");
    FC_UNSUPPORTED
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_flickycut_NativeBridge_nativeLastError(env: JniEnv, _cls: JClass) -> JString {
    let msg = get_last_error();
    unsafe { string_to_jstring(env, &msg) }
}

// ---------------------------------------------------------------------------
// Unit tests exercising the real reused `app/` modules
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn abi_version_matches_fc_platform_header() {
        assert_eq!(fc_core_abi(), 21);
    }

    #[test]
    fn core_version_is_non_empty_c_string() {
        let ptr = fc_core_version();
        assert!(!ptr.is_null());
        let ver = unsafe { CStr::from_ptr(ptr) }.to_str().unwrap();
        assert!(!ver.is_empty());
        assert_eq!(ver, env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn ticks_per_sec_matches_timeline_constant() {
        assert_eq!(fc_core_ticks_per_sec(), 705_600_000);
        assert_eq!(fc_core_ticks_per_sec(), timeline::TICKS);
    }

    #[test]
    fn json_validation_uses_real_app_json_parser() {
        let valid = r#"{"version":17,"aspect":"wide","clips":[1,2,3],"title":"Xin chào"}"#;
        assert_eq!(fc_core_validate_json(valid.as_ptr() as *const c_char, valid.len()), 1);

        let invalid = r#"{"version":17, broken}"#;
        assert_eq!(fc_core_validate_json(invalid.as_ptr() as *const c_char, invalid.len()), 0);

        // FlickyCut's `app/json.rs` intentionally accepts integers only (no floats).
        let float_json = r#"{"gain":1.5}"#;
        assert_eq!(fc_core_validate_json(float_json.as_ptr() as *const c_char, float_json.len()), 0);

        assert_eq!(fc_core_validate_json(ptr::null(), 0), 0);
    }

    #[test]
    fn srt_cue_count_uses_real_app_srt_parser() {
        let sample = "\u{FEFF}1\n00:00:00,000 --> 00:00:02,500\nXin chào <i>FlickyCut</i>\n\n2\n00:00:03,000 --> 00:00:05,250\nSecond cue\n\n3\n00:00:06,000 --> 00:00:07,000\nThird cue\n";
        assert_eq!(fc_core_parse_srt_count(sample.as_ptr() as *const c_char, sample.len()), 3);

        let empty = "";
        assert_eq!(fc_core_parse_srt_count(empty.as_ptr() as *const c_char, empty.len()), 0);

        let malformed = "not an srt file\njust random text\n";
        assert_eq!(fc_core_parse_srt_count(malformed.as_ptr() as *const c_char, malformed.len()), 0);

        assert_eq!(fc_core_parse_srt_count(ptr::null(), 0), -1);
    }

    #[test]
    fn cube_validation_uses_real_app_lut_parser() {
        let valid_2x2x2 = concat!(
            "TITLE \"Identity 2\"\n",
            "LUT_3D_SIZE 2\n",
            "0.0 0.0 0.0\n",
            "1.0 0.0 0.0\n",
            "0.0 1.0 0.0\n",
            "1.0 1.0 0.0\n",
            "0.0 0.0 1.0\n",
            "1.0 0.0 1.0\n",
            "0.0 1.0 1.0\n",
            "1.0 1.0 1.0\n",
        );
        assert_eq!(
            fc_core_validate_cube(valid_2x2x2.as_ptr() as *const c_char, valid_2x2x2.len()),
            2
        );

        let parsed = lut::parse_cube(valid_2x2x2).expect("valid 2x2x2 cube");
        assert_eq!(parsed.size, 2);
        assert_eq!(parsed.title, "Identity 2");
        assert_eq!(parsed.rgba.len(), 2 * 2 * 2 * 4);

        let invalid_size = "LUT_3D_SIZE 66\n";
        assert_eq!(
            fc_core_validate_cube(invalid_size.as_ptr() as *const c_char, invalid_size.len()),
            0
        );
        let bad_count = "LUT_3D_SIZE 2\n0.0 0.0 0.0\n";
        assert_eq!(
            fc_core_validate_cube(bad_count.as_ptr() as *const c_char, bad_count.len()),
            0
        );
        assert_eq!(fc_core_validate_cube(ptr::null(), 0), 0);
    }

    #[test]
    fn speed_ramp_table_is_monotonic_using_real_app_ramp() {
        let curve = ramp::SpeedRamp {
            points: vec![
                ramp::RampPoint { u: 0, speed: 50 },
                ramp::RampPoint { u: 5_000, speed: 200 },
                ramp::RampPoint { u: 10_000, speed: 100 },
            ],
            smooth: true,
        };
        assert!(curve.is_valid());

        let src_span = timeline::TICKS * 4;
        let table = ramp::RampTable::build(&curve, src_span);
        let total = table.timeline_len();
        assert!(total > 0);
        assert_eq!(table.file_at(0), 0);
        assert_eq!(table.file_at(total), src_span);
        assert_eq!(table.time_at(0), 0);
        assert_eq!(table.time_at(src_span), total);

        let mut prev_file = 0;
        let mut prev_time = 0;
        for step in 0..=32 {
            let t_out = total * step / 32;
            let f = table.file_at(t_out);
            assert!(f >= prev_file, "file_at must be non-decreasing");
            prev_file = f;

            let t_src = src_span * step / 32;
            let t = table.time_at(t_src);
            assert!(t >= prev_time, "time_at must be non-decreasing");
            prev_time = t;
        }
    }

    #[test]
    fn silence_saved_pct_uses_real_app_silence_module() {
        let sr = 1000u32;
        let mut samples = vec![0.0_f32; 500];
        samples.extend(std::iter::repeat_n(0.5_f32, 500));
        samples.extend(std::iter::repeat_n(0.0_f32, 1000));
        let pct = fc_core_silence_saved_pct(samples.as_ptr(), samples.len(), 1, sr);
        assert!(pct > 40 && pct < 80, "expected ~67% saved with padding, got {pct}%");

        assert_eq!(fc_core_silence_saved_pct(ptr::null(), 100, 1, sr), 0);
        assert_eq!(fc_core_silence_saved_pct(samples.as_ptr(), 0, 1, sr), 0);
        assert_eq!(fc_core_silence_saved_pct(samples.as_ptr(), samples.len(), 0, sr), 0);
        assert_eq!(fc_core_silence_saved_pct(samples.as_ptr(), samples.len(), 1, 0), 0);
    }

    #[test]
    fn measure_lufs_uses_real_app_loudness_module() {
        let sr = 48_000u32;
        let frames = sr as usize;
        let mut tone = Vec::with_capacity(frames);
        for i in 0..frames {
            tone.push(0.25 * (2.0 * std::f32::consts::PI * 1_000.0 * i as f32 / sr as f32).sin());
        }
        let lufs = fc_core_measure_lufs(tone.as_ptr(), frames, 1, sr, loudness::TARGET_SOCIAL_LUFS);
        assert!(lufs.is_finite() && lufs > -30.0 && lufs < 0.0, "unexpected LUFS: {lufs}");

        assert_eq!(fc_core_measure_lufs(ptr::null(), frames, 1, sr, -14.0), -120.0);
        assert_eq!(fc_core_measure_lufs(tone.as_ptr(), 0, 1, sr, -14.0), -120.0);
        assert_eq!(fc_core_measure_lufs(tone.as_ptr(), frames, 0, sr, -14.0), -120.0);
        assert_eq!(fc_core_measure_lufs(tone.as_ptr(), frames, 1, 0, -14.0), -120.0);
    }

    #[test]
    fn markers_chapters_len_uses_real_app_markers_module() {
        let sec = 10_000_000i64;
        let beats = [15 * sec, 45 * sec, 90 * sec];
        let expected = markers::MarkerList::from_beats(&beats, 1, markers::MARKER_COLORS[0]).export_chapters();
        assert!(expected.starts_with("00:00 Intro\n00:15 Beat 1"));
        assert_eq!(fc_core_markers_chapters_len(beats.as_ptr(), beats.len()), expected.len());

        assert_eq!(fc_core_markers_chapters_len(ptr::null(), 3), 0);
        assert_eq!(fc_core_markers_chapters_len(beats.as_ptr(), 0), 0);
    }

    #[test]
    fn scopes_analyze_uses_real_app_scopes_module() {
        let mut rgba = vec![0u8; 8 * 4 * 4];
        for i in 0..(8 * 4) {
            let v = if i < 16 { 0 } else { 255 };
            rgba[i * 4..i * 4 + 4].copy_from_slice(&[v, v, v, 255]);
        }
        let s = scopes::analyze_rgba(&rgba, 8, 4);
        assert_eq!(s.samples, 32);
        assert!((s.clip_high_ratio() - 0.5).abs() < 1e-6);
        assert!((s.clip_low_ratio() - 0.5).abs() < 1e-6);
    }
}

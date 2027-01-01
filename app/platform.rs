//! Every call into fc_platform.dll, and nothing else that is unsafe. Mirrors platform/fc_platform.h.

use std::cell::Cell;

pub const CLOSE: u32 = 1;
pub const MOVE: u32 = 3;
pub const DOWN: u32 = 4;
pub const UP: u32 = 5;
pub const WHEEL: u32 = 6;
pub const KEY: u32 = 7;
pub const CHAR: u32 = 8;
pub const DROP: u32 = 9;
pub const RDOWN: u32 = 11;

pub const END: i32 = -4;
pub const NO_STREAM: i32 = -5;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Event { pub kind: u32, pub x: i32, pub y: i32, pub code: u32, pub mods: u32, pub wheel: f32 }
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Quad {
    pub x: f32, pub y: f32, pub w: f32, pub h: f32, pub u: f32, pub v: f32, pub uw: f32, pub vh: f32,
    pub color: u32, pub radius: f32, pub kind: u32, pub turns: u32, pub tex: u64,
    /// Of -127 to 127 each: brighter, richer in contrast, more colorful, warmer.
    pub look: [i8; 4],
    /// Clockwise around its middle, in radians.
    pub angle: f32,
    /// Change across the shutter (center x, center y, width, height, angle) for motion blur.
    pub blur: [f32; 5],
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Fx { pub kind: u32, pub strength: f32, pub time: f32 }
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Frame { pub tex: u64, pub pts: i64, pub dur: i64, pub w: u32, pub h: u32, pub tex_w: u32, pub tex_h: u32 }
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Info { pub duration: i64, pub w: u32, pub h: u32, pub fps_num: u32, pub fps_den: u32, pub turns: u32, pub hardware: u32 }
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Memory { pub private_ws: u64, pub private_bytes: u64, pub vram: u64, pub free: u64 }

pub const CAP_HEVC_HW: u32 = 1;
pub const CAP_HEVC_SW: u32 = 2;
pub const CAP_MP3_ENC: u32 = 4;

pub const CODEC_H264: u32 = 0;
pub const CODEC_HEVC: u32 = 1;

pub const EXPORT_MP4: u32 = 0;
pub const EXPORT_M4A: u32 = 1;
pub const EXPORT_WAV: u32 = 2;
pub const EXPORT_MP3: u32 = 3;

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ExportSpec {
    pub w: u32,
    pub h: u32,
    pub fps: u32,
    pub bitrate: u32,
    pub codec: u32,
    pub format: u32,
    pub audio_bitrate: u32,
    pub keys: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct CompParams {
    pub blend: u32,
    pub opacity: f32,
    pub mask_kind: u32,
    pub mask_invert: u32,
    pub mask_x: f32,
    pub mask_y: f32,
    pub mask_w: f32,
    pub mask_h: f32,
    pub mask_angle: f32,
    pub mask_feather: f32,
    pub chroma_on: u32,
    pub chroma_color: u32,
    pub chroma_sim: f32,
    pub chroma_smooth: f32,
    pub chroma_spill: f32,
    pub lut_tex: u64,
    pub lut_strength: f32,
    pub curve_tex: u64,
    pub wheels: [f32; 12],
    pub hsl: [f32; 24],
}

const _: () = assert!(std::mem::size_of::<CompParams>() == 232);
const _: () = assert!(std::mem::align_of::<CompParams>() == 8);

#[link(name = "fc_platform")]
unsafe extern "C" {
    fn fc_abi_version() -> u32;
    fn fc_init(w: u32, h: u32, adapter: u32, visible: u32) -> i32;
    fn fc_shutdown();
    fn fc_restore() -> i32;
    fn fc_test_lose(what: u32);
    fn fc_texture_create(data: *const u8, len: usize, w: u32, h: u32, tex: *mut u64) -> i32;
    fn fc_texture_again(tex: u64, again: *mut u64) -> i32;
    fn fc_picture_open(path: *const u8, len: usize, most: u32, out: *mut Frame) -> i32;
    fn fc_texture_read(tex: u64, out: *mut u8, len: usize) -> i32;
    fn fc_last_error(out: *mut u8, cap: usize) -> usize;
    fn fc_adapter_name(out: *mut u8, cap: usize) -> usize;
    fn fc_memory_stats(out: *mut Memory) -> i32;
    fn fc_wait_events(out: *mut Event, cap: u32, timeout_ms: u32, count: *mut u32) -> i32;
    fn fc_wake();
    fn fc_only_copy() -> u32;
    fn fc_speaks_vietnamese() -> u32;
    fn fc_set_language(vietnamese: u32);
    fn fc_keep_awake(on: u32) -> i32;
    fn fc_take_drop(out: *mut u8, cap: usize) -> usize;
    fn fc_open_dialog(kind: u32, out: *mut u8, cap: usize, len: *mut usize) -> i32;
    fn fc_save_dialog(kind: u32, name: *const u8, name_len: usize, out: *mut u8, cap: usize, len: *mut usize) -> i32;
    fn fc_message(kind: u32, text: *const u8, len: usize) -> i32;
    fn fc_set_title(text: *const u8, len: usize);
    fn fc_set_cursor(kind: u32);
    fn fc_texture_render(quads: *const Quad, n: usize, w: u32, h: u32, clear: u32, tex: *mut u64) -> i32;
    fn fc_fx_apply(quads: *const Quad, n: usize, w: u32, h: u32, fx: *const Fx, fx_n: usize, tex: *mut u64) -> i32;
    fn fc_media_key_gap(media: u64, time: i64, gap: *mut i64) -> i32;
    fn fc_light_begin(path: *const u8, len: usize, w: u32, h: u32, fps: u32, bitrate: u32, keys: u32) -> i32;
    fn fc_export_caps(caps: *mut u32) -> i32;
    fn fc_export_begin(path: *const u8, len: usize, w: u32, h: u32, fps: u32, bitrate: u32, hardware: *mut u32) -> i32;
    fn fc_export_begin_ex(path: *const u8, len: usize, spec: *const ExportSpec, hardware: *mut u32) -> i32;
    fn fc_reveal_file(path: *const u8, len: usize) -> i32;
    fn fc_export_video(quads: *const Quad, n: usize, time: i64, duration: i64) -> i32;
    fn fc_export_audio(data: *const f32, frames: u32, time: i64) -> i32;
    fn fc_export_finish() -> i32;
    fn fc_export_abort();
    fn fc_window_size(w: *mut u32, h: *mut u32, scale: *mut f32);
    fn fc_frame_draw(quads: *const Quad, n: usize, clear: u32, vsync: u32) -> i32;
    fn fc_text_raster(text: *const u8, len: usize, px: f32, tex: *mut u64, w: *mut u32, h: *mut u32) -> i32;
    fn fc_fonts_list(out: *mut u8, cap: usize) -> usize;
    fn fc_fonts_load(dir: *const u8, len: usize) -> i32;
    fn fc_title_raster(text: *const u8, len: usize, font: *const u8, font_len: usize, px: f32, max_w: f32, scale: f32, flags: u32,
        text_color: u32, hl_start: usize, hl_end: usize, hl_color: u32, tex: *mut u64, w: *mut u32, h: *mut u32) -> i32;
    fn fc_title_caret(text: *const u8, len: usize, font: *const u8, font_len: usize, px: f32, max_w: f32, flags: u32, at: usize, x: *mut f32, y: *mut f32, h: *mut f32) -> i32;
    fn fc_title_index(text: *const u8, len: usize, font: *const u8, font_len: usize, px: f32, max_w: f32, flags: u32, x: f32, y: f32) -> usize;
    fn fc_logo_raster(size: u32, tex: *mut u64) -> i32;
    fn fc_sticker_raster(id: u32, size: u32, out: *mut Frame) -> i32;
    fn fc_clipboard(out: *mut u8, cap: usize) -> usize;
    fn fc_texture_free(tex: u64) -> i32;
    fn fc_media_open(path: *const u8, len: usize, want: u32, out: *mut u64) -> i32;
    fn fc_media_open_mp3(data: *const u8, len: usize, out: *mut u64) -> i32;
    fn fc_media_info(media: u64, out: *mut Info) -> i32;
    fn fc_media_seek(media: u64, time: i64) -> i32;
    fn fc_media_read_video(media: u64, min_time: i64, out: *mut Frame) -> i32;
    fn fc_media_read_audio(media: u64, out: *mut f32, cap: u32, got: *mut u32, pts: *mut i64) -> i32;
    fn fc_media_close(media: u64) -> i32;
    fn fc_frame_release(tex: u64) -> i32;
    fn fc_audio_open() -> i32;
    fn fc_audio_wait_write(data: *const f32, frames: u32, written: *mut u32) -> i32;
    fn fc_audio_pause(paused: u32) -> i32;
    fn fc_audio_reset() -> i32;
    fn fc_audio_position(time: *mut i64) -> i32;
    fn fc_audio_close();
    fn fc_rec_start(path: *const u8, len: usize) -> i32;
    fn fc_rec_level(peak: *mut f32) -> i32;
    fn fc_rec_stop() -> i32;
    fn fc_lut3d_create(rgba: *const u8, size: u32, tex: *mut u64) -> i32;
    fn fc_lut3d_free(tex: u64) -> i32;
    fn fc_comp_apply(base_tex: u64, fg_tex: u64, w: u32, h: u32, p: *const CompParams, out_tex: *mut u64) -> i32;
}

const PATH_CAP: usize = 98304;

fn text(bytes: Vec<u8>, len: usize) -> String {
    let mut b = bytes;
    b.truncate(len);
    String::from_utf8_lossy(&b).into_owned()
}

pub fn version_ok() -> bool { unsafe { fc_abi_version() == 21 } }
pub fn init(w: u32, h: u32, adapter: u32, visible: bool) -> bool { unsafe { fc_init(w, h, adapter, if visible { 1 } else { 0 }) == 0 } }
/// Gets the GPU again after it was lost. Every `Media` and export must be gone, and no texture outlives it.
pub fn restore() -> bool { unsafe { fc_restore() == 0 } }
/// For tests: 1 loses the GPU, 2 the sound device, 3 every sound device, until 4.
pub fn test_lose(what: u32) { unsafe { fc_test_lose(what) } }
/// A picture from its pixels, 4 bytes for each.
pub fn texture(data: &Vec<u8>, w: u32, h: u32) -> Option<u64> {
    let mut t = 0u64;
    let r = unsafe { fc_texture_create(data.as_ptr(), data.len(), w, h, &mut t) };
    if r == 0 { Some(t) } else { None }
}
/// A picture from a file (or virtual `"sticker:<id>"`), no larger than `most` on its longer side. To be given to `release`.
pub fn picture(path: &str, most: u32) -> Option<Frame> {
    if let Some(id) = path.strip_prefix("sticker:").and_then(|s| s.parse::<u32>().ok()) {
        return sticker(id, most.min(512).max(64));
    }
    let mut f = Frame { tex: 0, pts: 0, dur: 0, w: 0, h: 0, tex_w: 0, tex_h: 0 };
    let r = unsafe { fc_picture_open(path.as_ptr(), path.len(), most, &mut f) };
    if r == 0 { Some(f) } else { None }
}
/// Renders a built-in Direct2D vector sticker (id 0..15) at `size x size` premultiplied RGBA. To be given to `release`.
pub fn sticker(id: u32, size: u32) -> Option<Frame> {
    let mut f = Frame { tex: 0, pts: 0, dur: 0, w: 0, h: 0, tex_w: 0, tex_h: 0 };
    if unsafe { fc_sticker_raster(id, size, &mut f) } == 0 { Some(f) } else { None }
}
/// Another handle to a texture, to be freed on its own.
pub fn again(tex: u64) -> Option<u64> {
    let mut t = 0u64;
    if unsafe { fc_texture_again(tex, &mut t) } == 0 { Some(t) } else { None }
}
pub fn pixels(tex: u64, w: u32, h: u32) -> Option<Vec<u8>> {
    let mut b = vec![0u8; (w * h * 4) as usize];
    let r = unsafe { fc_texture_read(tex, b.as_mut_ptr(), b.len()) };
    if r == 0 { Some(b) } else { None }
}
pub fn shutdown() { unsafe { fc_shutdown() } }
pub fn last_error() -> String {
    let mut b = vec![0u8; 256];
    let n = unsafe { fc_last_error(b.as_mut_ptr(), 256) };
    text(b, n)
}
pub fn adapter_name() -> String {
    let mut b = vec![0u8; 512];
    let n = unsafe { fc_adapter_name(b.as_mut_ptr(), 512) };
    text(b, n)
}
pub fn memory() -> Memory {
    let mut m = Memory { private_ws: 0, private_bytes: 0, vram: 0, free: 0 };
    unsafe { fc_memory_stats(&mut m); }
    m
}
pub fn wait_events(out: &mut Vec<Event>, timeout_ms: u32) {
    let none = Event { kind: 0, x: 0, y: 0, code: 0, mods: 0, wheel: 0.0 };
    out.clear();
    out.resize(64, none);
    let mut n = 0u32;
    unsafe { fc_wait_events(out.as_mut_ptr(), 64, timeout_ms, &mut n); }
    out.truncate(n as usize);
}
pub fn keep_awake(on: bool) -> bool { unsafe { fc_keep_awake(if on { 1 } else { 0 }) == 0 } }
pub fn only_copy() -> bool { unsafe { fc_only_copy() == 1 } }
/// Whether Windows is in Vietnamese or seems to be in Vietnam.
pub fn speaks_vietnamese() -> bool { unsafe { fc_speaks_vietnamese() == 1 } }
pub fn set_language(vietnamese: bool) { unsafe { fc_set_language(if vietnamese { 1 } else { 0 }) } }
pub fn wake() { unsafe { fc_wake() } }
pub fn take_drop() -> Option<String> {
    let mut b = vec![0u8; PATH_CAP];
    let n = unsafe { fc_take_drop(b.as_mut_ptr(), PATH_CAP) };
    if n == 0 { None } else { Some(text(b, n)) }
}
/// The paths of videos, pictures and music.
pub fn open_videos() -> Vec<String> {
    let mut b = vec![0u8; PATH_CAP];
    let mut n = 0usize;
    unsafe { fc_open_dialog(0, b.as_mut_ptr(), PATH_CAP, &mut n); }
    let mut all = Vec::new();
    for line in text(b, n).split('\n') { if !line.is_empty() { all.push(String::from(line)); } }
    all
}
pub fn open_project() -> Option<String> {
    let mut b = vec![0u8; PATH_CAP];
    let mut n = 0usize;
    unsafe { fc_open_dialog(1, b.as_mut_ptr(), PATH_CAP, &mut n); }
    if n == 0 { None } else { Some(text(b, n)) }
}
pub fn open_srt() -> Option<String> {
    let mut b = vec![0u8; PATH_CAP];
    let mut n = 0usize;
    unsafe { fc_open_dialog(3, b.as_mut_ptr(), PATH_CAP, &mut n); }
    if n == 0 { None } else { Some(text(b, n)) }
}
pub const PROJECT: u32 = 1;
pub const MP4: u32 = 2;
pub const SRT: u32 = 3;
pub fn save_dialog(kind: u32, name: &str) -> Option<String> {
    let mut b = vec![0u8; PATH_CAP];
    let mut n = 0usize;
    unsafe { fc_save_dialog(kind, name.as_ptr(), name.len(), b.as_mut_ptr(), PATH_CAP, &mut n); }
    if n == 0 { None } else { Some(text(b, n)) }
}
pub fn tell(s: &str) { unsafe { fc_message(0, s.as_ptr(), s.len()); } }
pub fn ask(s: &str) -> bool { unsafe { fc_message(1, s.as_ptr(), s.len()) == 1 } }
/// `None` if the user cancels.
pub fn ask_or_cancel(s: &str) -> Option<bool> {
    let r = unsafe { fc_message(2, s.as_ptr(), s.len()) };
    if r < 0 { None } else { Some(r == 1) }
}
pub fn set_title(s: &str) { unsafe { fc_set_title(s.as_ptr(), s.len()) } }
pub fn set_cursor(kind: u32) { unsafe { fc_set_cursor(kind) } }
pub fn render(quads: &Vec<Quad>, w: u32, h: u32, clear: u32) -> Option<u64> {
    let mut t = 0u64;
    let r = unsafe { fc_texture_render(quads.as_ptr(), quads.len(), w, h, clear, &mut t) };
    if r == 0 { Some(t) } else { None }
}
/// Renders quads into a pooled w x h transparent target, applies `fx`, and returns a premultiplied RGBA texture handle.
pub fn fx_apply(quads: &[Quad], w: u32, h: u32, fx: &[Fx]) -> Option<u64> {
    let mut t = 0u64;
    let r = unsafe { fc_fx_apply(quads.as_ptr(), quads.len(), w, h, fx.as_ptr(), fx.len(), &mut t) };
    if r == 0 { Some(t) } else { None }
}
/// Uploads an N×N×N RGBA8 3D LUT texture (`size` in `2..=65`) and returns its handle.
pub fn lut3d_create(rgba: &[u8], size: u32) -> Result<u64, String> {
    let n = size as usize;
    let expected = n.checked_mul(n).and_then(|v| v.checked_mul(n)).and_then(|v| v.checked_mul(4));
    if expected != Some(rgba.len()) {
        return Err(format!("invalid 3D LUT buffer length {} for size {}", rgba.len(), size));
    }
    let mut t = 0u64;
    let r = unsafe { fc_lut3d_create(rgba.as_ptr(), size, &mut t) };
    if r == 0 { Ok(t) } else { Err(last_error()) }
}
/// Releases a 3D LUT handle returned by `lut3d_create`.
pub fn lut3d_free(tex: u64) {
    unsafe { fc_lut3d_free(tex); }
}
/// Applies compositing, mask, chroma key, 3D LUT, curves, color wheels, and HSL grading.
pub fn comp_apply(base_tex: u64, fg_tex: u64, w: u32, h: u32, p: &CompParams) -> Result<u64, String> {
    let mut t = 0u64;
    let r = unsafe { fc_comp_apply(base_tex, fg_tex, w, h, p as *const CompParams, &mut t) };
    if r == 0 { Ok(t) } else { Err(last_error()) }
}
/// Queries optional encoder capabilities (`CAP_HEVC_HW`, `CAP_HEVC_SW`, `CAP_MP3_ENC`).
pub fn export_caps() -> u32 {
    let mut caps = 0u32;
    unsafe { if fc_export_caps(&mut caps) == 0 { caps } else { 0 } }
}
/// Whether the encoder is the GPU's, or `None` if there is none.
pub fn export_begin(path: &str, w: u32, h: u32, fps: u32, bitrate: u32) -> Option<bool> {
    let mut hw = 0u32;
    let r = unsafe { fc_export_begin(path.as_ptr(), path.len(), w, h, fps, bitrate, &mut hw) };
    if r == 0 { Some(hw == 1) } else { None }
}
/// Begins an extended export (H.264/HEVC MP4, M4A, or MP3) using `ExportSpec`.
pub fn export_begin_ex(path: &str, spec: &ExportSpec) -> Result<bool, String> {
    let mut hw = 0u32;
    let r = unsafe { fc_export_begin_ex(path.as_ptr(), path.len(), spec as *const ExportSpec, &mut hw) };
    if r == 0 { Ok(hw == 1) } else { Err(last_error()) }
}
/// Opens the folder containing `path` and selects the file in the OS file manager.
pub fn reveal_file(path: &str) -> bool {
    unsafe { fc_reveal_file(path.as_ptr(), path.len()) == 0 }
}
/// Begins a video without sound that has a key frame every `keys` frames. The rest is as for an export.
pub fn light_begin(path: &str, w: u32, h: u32, fps: u32, bitrate: u32, keys: u32) -> bool {
    unsafe { fc_light_begin(path.as_ptr(), path.len(), w, h, fps, bitrate, keys) == 0 }
}
pub fn export_video(quads: &Vec<Quad>, time: i64, duration: i64) -> bool {
    unsafe { fc_export_video(quads.as_ptr(), quads.len(), time, duration) == 0 }
}
pub fn export_audio(data: &Vec<f32>, frames: usize, time: i64) -> bool {
    assert!(data.len() >= frames * 2);
    unsafe { fc_export_audio(data.as_ptr(), frames as u32, time) == 0 }
}
pub fn export_finish() -> bool { unsafe { fc_export_finish() == 0 } }
pub fn export_abort() { unsafe { fc_export_abort() } }
pub fn window_size() -> (f32, f32, f32) {
    let mut w = 0u32;
    let mut h = 0u32;
    let mut s = 1.0f32;
    unsafe { fc_window_size(&mut w, &mut h, &mut s); }
    (w as f32, h as f32, s)
}
#[derive(Clone, Copy, PartialEq)]
pub enum Drawn { Yes, No, Lost }
/// `No` while the window is minimized. `Lost`: see `restore`.
pub fn draw(quads: &Vec<Quad>, clear: u32, vsync: bool) -> Drawn {
    match unsafe { fc_frame_draw(quads.as_ptr(), quads.len(), clear, if vsync { 1 } else { 0 }) } { 0 => Drawn::Yes, -7 => Drawn::Lost, _ => Drawn::No }
}
/// The texture, its width and its height.
pub fn raster(s: &str, px: f32) -> Option<(u64, f32, f32)> {
    let mut t = 0u64;
    let mut w = 0u32;
    let mut h = 0u32;
    let r = unsafe { fc_text_raster(s.as_ptr(), s.len(), px, &mut t, &mut w, &mut h) };
    if r == 0 { Some((t, w as f32, h as f32)) } else { None }
}
/// Renders the vector FlickyCut logo as a `size x size` premultiplied RGBA texture (Quad kind 5).
pub fn logo(size: u32) -> Option<u64> {
    let mut t = 0u64;
    if unsafe { fc_logo_raster(size, &mut t) } == 0 { Some(t) } else { None }
}
/// Lists all installed system fonts plus any private fonts loaded from `%LOCALAPPDATA%\FlickyCut\fonts\`.
pub fn fonts_list() -> Vec<String> {
    let mut b = vec![0u8; 65_536];
    let n = unsafe { fc_fonts_list(b.as_mut_ptr(), b.len()) };
    text(b, n).split('\n').filter(|s| !s.is_empty()).map(String::from).collect()
}
/// Loads all .ttf/.otf files in `dir` privately into DirectWrite (no admin rights needed).
pub fn fonts_load(dir: &str) -> i32 { unsafe { fc_fonts_load(dir.as_ptr(), dir.len()) } }

/// Text of several lines, laid out at `px` to fit `max_w`, then scaled.
/// `flags`: bit 0 = bold, bit 1 = italic, bits 2..3 = align (0 center, 1 left, 2 right).
/// When `hl.0 < hl.1`, draws colored text with `[hl.0..hl.1)` highlighted (premultiplied RGBA, Quad kind 5).
#[derive(Clone, PartialEq)]
pub struct Lines {
    pub text: String,
    pub font: String,
    pub px: f32,
    pub max_w: f32,
    pub scale: f32,
    pub flags: u32,
    pub color: u32,
    pub hl: (usize, usize, u32),
}
impl Lines {
    pub fn plain(text: String, px: f32, max_w: f32) -> Lines {
        Lines { text, font: String::new(), px, max_w, scale: 1.0, flags: 1 << 2, color: 0xFFFF_FFFF, hl: (0, 0, 0) }
    }
    pub fn raster(&self) -> Option<(u64, f32, f32)> {
        let mut t = 0u64;
        let mut w = 0u32;
        let mut h = 0u32;
        let r = unsafe {
            fc_title_raster(self.text.as_ptr(), self.text.len(), self.font.as_ptr(), self.font.len(),
                self.px, self.max_w, self.scale, self.flags, self.color, self.hl.0, self.hl.1, self.hl.2, &mut t, &mut w, &mut h)
        };
        if r == 0 { Some((t, w as f32, h as f32)) } else { None }
    }
    /// The caret's place before the byte `at`, and its height.
    pub fn caret(&self, at: usize) -> (f32, f32, f32) {
        let mut x = 0.0f32;
        let mut y = 0.0f32;
        let mut h = 0.0f32;
        unsafe { fc_title_caret(self.text.as_ptr(), self.text.len(), self.font.as_ptr(), self.font.len(), self.px, self.max_w, self.flags, at, &mut x, &mut y, &mut h); }
        (x, y, h)
    }
    /// The byte before which a click at a point puts the caret.
    pub fn index(&self, x: f32, y: f32) -> usize {
        unsafe { fc_title_index(self.text.as_ptr(), self.text.len(), self.font.as_ptr(), self.font.len(), self.px, self.max_w, self.flags, x, y) }
    }
}
pub fn clipboard() -> String {
    let mut b = vec![0u8; 16_384];
    let n = unsafe { fc_clipboard(b.as_mut_ptr(), 16_384) };
    b.truncate(n);
    String::from_utf8(b).unwrap_or(String::new())
}
pub fn free_texture(t: u64) { unsafe { fc_texture_free(t); } }

/// One stream of a file. Closing it frees its frames.
pub struct Media {
    handle: Cell<u64>,
    /// Taken off the platform's times (see `mp4`), so that all others see the file's real ones.
    shift: Cell<i64>,
    mp3: Option<Parts>,
}
/// An MP3 is given to the platform a part at a time (see `mp3`).
struct Parts {
    path: String,
    index: crate::mp3::Index,
    /// The frames that are open, and how many samples of them were read. The platform's own times jump by 12 ms at
    /// some point, though the sound does not, so they are not used.
    from: Cell<usize>, to: Cell<usize>, read: Cell<i64>,
    /// The time up to which sound was read.
    reached: Cell<i64>,
}
/// About 50 s.
const PART: usize = 2000;
/// A frame may use data of some before it, so the first ones decoded are wrong.
const BEFORE: usize = 10;
impl Media {
    pub fn open(path: &str, want: u32) -> Result<Media, i32> {
        if want == 2 {
            if let Some(index) = crate::mp3::open(path) {
                let parts = Parts { path: String::from(path), index, from: Cell::new(0), to: Cell::new(0), read: Cell::new(0), reached: Cell::new(0) };
                let m = Media { handle: Cell::new(0), shift: Cell::new(0), mp3: Some(parts) };
                return match m.open_part(0) { 0 => Ok(m), r => Err(r) };
            }
        }
        let mut h = 0u64;
        let r = unsafe { fc_media_open(path.as_ptr(), path.len(), want, &mut h) };
        if r == 0 { Ok(Media { handle: Cell::new(h), shift: Cell::new(crate::mp4::start_shift(path, want != 2)), mp3: None }) } else { Err(r) }
    }
    fn open_part(&self, time: i64) -> i32 {
        let p = match &self.mp3 { Some(p) => p, None => return -1 };
        let at = p.index.at(time);
        let from = if at > BEFORE { at - BEFORE } else { 0 };
        let to = if from + PART < p.index.count() { from + PART } else { p.index.count() };
        let data = match crate::mp3::part(&p.path, p.index.offsets[from], p.index.offsets[to]) { Some(d) => d, None => return -1 };
        let mut h = 0u64;
        let r = unsafe { fc_media_open_mp3(data.as_ptr(), data.len(), &mut h) };
        if r != 0 { return r; }
        unsafe { fc_media_close(self.handle.get()); }
        self.handle.set(h);
        p.read.set(0);
        p.from.set(from);
        p.to.set(to);
        p.reached.set(time);
        0
    }
    pub fn info(&self) -> Info {
        let mut i = Info { duration: 0, w: 0, h: 0, fps_num: 0, fps_den: 0, turns: 0, hardware: 0 };
        unsafe { fc_media_info(self.handle.get(), &mut i); }
        if let Some(p) = &self.mp3 { i.duration = p.index.duration(); }
        i
    }
    /// How far the key frames around a time are from each other. 0 if that isn't known.
    pub fn key_gap(&self, time: i64) -> i64 {
        let mut g = 0i64;
        unsafe { fc_media_key_gap(self.handle.get(), time + self.shift.get(), &mut g); }
        g
    }
    pub fn seek(&self, time: i64) -> bool {
        if self.mp3.is_some() { return self.open_part(time) == 0; }
        unsafe { fc_media_seek(self.handle.get(), time + self.shift.get()) == 0 }
    }
    pub fn read_video(&self, min_time: i64) -> Result<Frame, i32> {
        let mut f = Frame { tex: 0, pts: 0, dur: 0, w: 0, h: 0, tex_w: 0, tex_h: 0 };
        let r = unsafe { fc_media_read_video(self.handle.get(), min_time + self.shift.get(), &mut f) };
        f.pts -= self.shift.get();
        if r == 0 { Ok(f) } else { Err(r) }
    }
    /// The number of stereo frames, and the time of the first.
    pub fn read_audio(&self, out: &mut Vec<f32>) -> Result<(usize, i64), i32> {
        let mut n = 0u32;
        let mut t = 0i64;
        loop {
            let r = unsafe { fc_media_read_audio(self.handle.get(), out.as_mut_ptr(), (out.len() / 2) as u32, &mut n, &mut t) };
            let mut time = t - self.shift.get();
            if let Some(p) = &self.mp3 {
                if r == 0 {
                    let start = p.index.time(p.from.get());
                    time = start + p.read.get() * 10_000 / 48;
                    p.read.set(p.read.get() + n as i64);
                    p.reached.set(start + p.read.get() * 10_000 / 48);
                }
                else if p.to.get() < p.index.count() { // on to the next part, which begins with sound that was read already
                    let from = p.from.get();
                    if self.open_part(p.reached.get()) == 0 && p.from.get() > from { continue; }
                }
            }
            return if r == 0 { Ok((n as usize, time)) } else { Err(r) };
        }
    }
}
impl Drop for Media { fn drop(&mut self) { unsafe { fc_media_close(self.handle.get()); } } }
pub fn release(tex: u64) { unsafe { fc_frame_release(tex); } }

pub fn audio_open() -> bool { unsafe { fc_audio_open() == 0 } }
/// Writes frames `from..to`, and returns how many went in.
pub fn audio_write(data: &Vec<f32>, from: usize, to: usize) -> Option<usize> {
    let mut n = 0u32;
    let part = &data[from * 2..to * 2];
    let r = unsafe { fc_audio_wait_write(part.as_ptr(), (to - from) as u32, &mut n) };
    if r == 0 { Some(n as usize) } else { None }
}
pub fn audio_pause(paused: bool) -> bool { unsafe { fc_audio_pause(if paused { 1 } else { 0 }) == 0 } }
pub fn audio_reset() -> bool { unsafe { fc_audio_reset() == 0 } }
pub fn audio_position() -> i64 {
    let mut t = 0i64;
    unsafe { fc_audio_position(&mut t); }
    t
}
pub fn audio_close() { unsafe { fc_audio_close() } }
pub fn rec_start(path: &str) -> bool { unsafe { fc_rec_start(path.as_ptr(), path.len()) == 0 } }
pub fn rec_level() -> f32 { let mut p = 0.0f32; unsafe { fc_rec_level(&mut p); } p }
pub fn rec_stop() { unsafe { fc_rec_stop(); } }

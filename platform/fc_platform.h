// The whole boundary between the app and Windows. The app always calls; nothing here calls back.
// Functions return 0 or a negative FC_ code. Times are in Media Foundation's 100 ns units.
#pragma once
#include <stddef.h>
#include <stdint.h>

#define FC_API extern "C" __declspec(dllexport)
#define FC_ABI 21

enum { FC_OK = 0, FC_FAIL = -1, FC_BAD_HANDLE = -2, FC_BUSY = -3, FC_EOS = -4, FC_NO_STREAM = -5, FC_UNSUPPORTED = -6, FC_LOST = -7 };

enum {
    FC_EV_CLOSE = 1, FC_EV_RESIZE, FC_EV_MOVE, FC_EV_DOWN, FC_EV_UP, FC_EV_WHEEL, FC_EV_KEY, FC_EV_CHAR,
    FC_EV_DROP, FC_EV_PAINT, FC_EV_RDOWN
};
struct FcEvent { uint32_t kind; int32_t x, y; uint32_t code; uint32_t mods; float wheel; };

// look, for videos and pictures: how much brighter, richer in contrast, more colorful and warmer, each from -127 to 127.
// kind: 0 solid, 1 text (coverage tinted by color), 2 video BT.709, 3 video BT.601, 4 picture, 5 picture with transparency,
// premultiplied. With 8 added its light is added to what is there, with 16 its
// edges are smooth between pixels, as they are when it is turned. color is 0xAABBGGRR; of a video or picture only the alpha counts.
// turns: quarters that the texture is turned by in its place. angle: how far the whole is turned around its middle, clockwise, in radians.
// bx, by, bw, bh, ba: change across the shutter (center, width, height, angle) for motion blur; all zero means none.
struct FcQuad { float x, y, w, h, u, v, uw, vh; uint32_t color; float radius; uint32_t kind; uint32_t turns; uint64_t tex;
    int8_t look[4]; float angle; float bx, by, bw, bh, ba; };
// kind: 1 bloom, 2 vignette, 3 grain, 4 sharpen, 5 gaussian blur, 6 zoom blur, 7 chromatic, 8 fisheye, 9 glitch, 10 vhs, 11 shake, 12 flash.
// strength: 0..1. time: timeline seconds, for time-varying effects.
struct FcEffect { uint32_t kind; float strength; float time; };

struct FcFrame { uint64_t tex; int64_t pts, dur; uint32_t w, h, tex_w, tex_h; };
struct FcMediaInfo { int64_t duration; uint32_t w, h, fps_num, fps_den, turns, hardware; };
struct FcMemory { uint64_t private_ws, private_bytes, vram, free; };  // free: of the PC's memory, what no program uses

FC_API uint32_t fc_abi_version();
FC_API int32_t fc_init(uint32_t w, uint32_t h, uint32_t adapter, uint32_t visible);
FC_API void fc_shutdown();
FC_API size_t fc_last_error(char* out, size_t cap);
FC_API size_t fc_adapter_name(char* out, size_t cap);
FC_API int32_t fc_memory_stats(FcMemory* out);

FC_API int32_t fc_wait_events(FcEvent* out, uint32_t cap, uint32_t timeout_ms, uint32_t* count);
FC_API void fc_wake();
// 1 if no other copy of the program is running.
FC_API uint32_t fc_only_copy();
FC_API uint32_t fc_speaks_vietnamese();                 // 1 if Windows is in Vietnamese or seems to be in Vietnam
FC_API void fc_set_language(uint32_t vietnamese);        // of the file dialogs
// Keeps the display on, for the calling thread's playback. Called by the main thread only.
FC_API int32_t fc_keep_awake(uint32_t on);
FC_API size_t fc_take_drop(char* out, size_t cap);
// kind: 0 videos, pictures and music (several, separated by '\n'), 1 project. *len is 0 if the user cancels.
FC_API int32_t fc_open_dialog(uint32_t kind, char* out, size_t cap, size_t* len);
// kind: 1 project, 2 MP4. name is the one to suggest.
FC_API int32_t fc_save_dialog(uint32_t kind, const char* name, size_t name_len, char* out, size_t cap, size_t* len);
// kind: 0 a message, 1 yes/no, 2 yes/no/cancel. Returns 1 for yes or OK, 0 for no, -1 for cancel.
FC_API int32_t fc_message(uint32_t kind, const char* text, size_t len);
FC_API void fc_set_title(const char* text, size_t len);
FC_API void fc_set_cursor(uint32_t kind);  // 0 arrow, 1 left-right, 2 hand
FC_API void fc_window_size(uint32_t* w, uint32_t* h, float* scale);

// FC_LOST: the GPU was reset or taken away. Then nothing works until fc_restore, for which every media and export must be
// closed. No texture outlives it.
FC_API int32_t fc_restore();
// For tests, from then on: 1 the GPU is lost, until fc_restore; 2 the sound device is lost, once; 3 there is none; 4 there is again.
FC_API void fc_test_lose(uint32_t what);
FC_API int32_t fc_frame_draw(const FcQuad* quads, size_t n, uint32_t clear, uint32_t vsync);
FC_API int32_t fc_text_raster(const char* text, size_t len, float px, uint64_t* tex, uint32_t* w, uint32_t* h);
// Text of several lines, broken to fit max_w. kind: 0 plain and to the left, 1 a title, bold and centered.
// The lines are laid out at px and only then scaled, so that they break in the same places at every scale.
FC_API int32_t fc_lines_raster(const char* text, size_t len, float px, float max_w, float scale, uint32_t kind, uint64_t* tex, uint32_t* w, uint32_t* h);
// Where the caret goes before byte `at`, and the byte nearest to a point, both in pixels of the texture at scale 1.
FC_API int32_t fc_lines_caret(const char* text, size_t len, float px, float max_w, uint32_t kind, size_t at, float* x, float* y, float* h);
FC_API size_t fc_lines_index(const char* text, size_t len, float px, float max_w, uint32_t kind, float x, float y);
// Lists all installed system font families plus any private fonts loaded via fc_fonts_load, separated by '\n' (UTF-8, sorted).
FC_API size_t fc_fonts_list(char* out, size_t cap);
// Loads all .ttf / .otf files from `dir` (UTF-8) privately into DirectWrite (no admin rights required). Returns count loaded or <0.
FC_API int32_t fc_fonts_load(const char* dir, size_t len);
// flags: bit 0 = bold, bit 1 = italic, bits 2..3 = align (0 center, 1 left, 2 right).
// If hl_start < hl_end (UTF-8 byte offsets), draws text in text_color (0xAABBGGRR) with [hl_start..hl_end) in hl_color (0xAABBGGRR)
// and returns a premultiplied RGBA texture (use Quad kind = 5). Otherwise draws white coverage (use Quad kind = 1).
FC_API int32_t fc_title_raster(const char* text, size_t len, const char* font, size_t font_len, float px, float max_w, float scale, uint32_t flags,
    uint32_t text_color, size_t hl_start, size_t hl_end, uint32_t hl_color, uint64_t* tex, uint32_t* w, uint32_t* h);
FC_API int32_t fc_title_caret(const char* text, size_t len, const char* font, size_t font_len, float px, float max_w, uint32_t flags, size_t at, float* x, float* y, float* h);
FC_API size_t fc_title_index(const char* text, size_t len, const char* font, size_t font_len, float px, float max_w, uint32_t flags, float x, float y);
// Renders the vector FlickyCut brand logo into a size x size premultiplied RGBA texture (use Quad kind = 5).
FC_API int32_t fc_logo_raster(uint32_t size, uint64_t* tex);
// Renders built-in procedural vector sticker `id` (0..15) as a size x size premultiplied RGBA FcFrame (release via fc_frame_release).
FC_API int32_t fc_sticker_raster(uint32_t id, uint32_t size, FcFrame* out);
// The clipboard's text. Returns its length, 0 if there is none or it doesn't fit.
FC_API size_t fc_clipboard(char* out, size_t cap);
// Draws into a new texture of its own.
FC_API int32_t fc_texture_render(const FcQuad* quads, size_t n, uint32_t w, uint32_t h, uint32_t clear, uint64_t* tex);
// Draws quads into a pooled w x h transparent render target, applies fx_n effects in order, and returns a premultiplied RGBA texture handle.
FC_API int32_t fc_fx_apply(const FcQuad* quads, size_t n, uint32_t w, uint32_t h, const FcEffect* fx, size_t fx_n, uint64_t* tex);
FC_API int32_t fc_texture_free(uint64_t tex);
// Another handle to the same texture, to be freed on its own.
FC_API int32_t fc_texture_again(uint64_t tex, uint64_t* again);
// Pictures in and out: 4 bytes a pixel, blue first, no gaps between the rows. len must be w * h * 4.
FC_API int32_t fc_texture_create(const uint8_t* data, size_t len, uint32_t w, uint32_t h, uint64_t* tex);
FC_API int32_t fc_texture_read(uint64_t tex, uint8_t* out, size_t len);
// A picture from a file as a texture, premultiplied, its longer side no more than `most`, which is 4096 or less. w and h are the
// file's, turned as it is to be seen.
FC_API int32_t fc_picture_open(const char* path, size_t len, uint32_t most, FcFrame* out);

// want: 1 video, 2 audio, 3 video decoded by the processor if that is quick at it (H.264 up to 1080p), else as 1.
// One handle reads one stream and belongs to one thread at a time.
FC_API int32_t fc_media_open(const char* path, size_t len, uint32_t want, uint64_t* out);
// Opens the sound of an MP3 given as whole frames, which are copied. Its times begin at 0 with the first of them.
FC_API int32_t fc_media_open_mp3(const uint8_t* data, size_t len, uint64_t* out);
FC_API int32_t fc_media_info(uint64_t media, FcMediaInfo* out);
// How far the key frames before and after a time are from each other. 0 if that isn't known.
FC_API int32_t fc_media_key_gap(uint64_t media, int64_t time, int64_t* gap);
// The frames read next may begin anywhere before `time`: give fc_media_read_video the time too.
FC_API int32_t fc_media_seek(uint64_t media, int64_t time);
// Skips, without copying, the frames that end at or before min_time.
FC_API int32_t fc_media_read_video(uint64_t media, int64_t min_time, FcFrame* out);
// 48 kHz stereo f32. pts is the time of the first frame written.
FC_API int32_t fc_media_read_audio(uint64_t media, float* out, uint32_t cap_frames, uint32_t* got, int64_t* pts);
// Frames that were read stay valid until they are released.
FC_API int32_t fc_media_close(uint64_t media);
FC_API int32_t fc_frame_release(uint64_t tex);

// All calls but fc_audio_position are made by one thread. With no device there is a silent one, which keeps time.
// fc_audio_wait_write fails when the device is gone or another one is the default: open again. The position stays.
FC_API int32_t fc_audio_open();
FC_API int32_t fc_audio_wait_write(const float* data, uint32_t frames, uint32_t* written);
FC_API int32_t fc_audio_pause(uint32_t paused);
FC_API int32_t fc_audio_reset();
FC_API int32_t fc_audio_position(int64_t* time);
FC_API void fc_audio_close();
// Microphone voiceover recording (WASAPI capture -> 48 kHz stereo 16-bit PCM WAV).
FC_API int32_t fc_rec_start(const char* path, size_t len);
FC_API int32_t fc_rec_level(float* peak);
FC_API int32_t fc_rec_stop();

// Writes an MP4 (H.264, AAC). One export at a time, all calls from one thread. Times are in 100 ns units.
// The same without sound, and with a key frame every `keys` frames, so that seeking in it is quick.
FC_API int32_t fc_light_begin(const char* path, size_t len, uint32_t w, uint32_t h, uint32_t fps, uint32_t bitrate, uint32_t keys);
// Until an export ends Windows is asked not to slow the program down while another window is in front.
FC_API int32_t fc_export_begin(const char* path, size_t len, uint32_t w, uint32_t h, uint32_t fps, uint32_t bitrate, uint32_t* hardware);
FC_API int32_t fc_export_video(const FcQuad* quads, size_t n, int64_t time, int64_t duration);
FC_API int32_t fc_export_audio(const float* data, uint32_t frames, int64_t time);
FC_API int32_t fc_export_finish();
FC_API void fc_export_abort();

// --- Export Pro (ABI 19) ---
enum { FC_CODEC_H264 = 0, FC_CODEC_HEVC = 1 };
enum { FC_EXPORT_MP4 = 0, FC_EXPORT_M4A = 1, FC_EXPORT_WAV = 2, FC_EXPORT_MP3 = 3 };
enum { FC_CAP_HEVC_HW = 1, FC_CAP_HEVC_SW = 2, FC_CAP_MP3_ENC = 4 };
struct FcExportSpec {
    uint32_t w, h, fps, bitrate;
    uint32_t codec;         // FC_CODEC_*
    uint32_t format;        // FC_EXPORT_*
    uint32_t audio_bitrate; // bps (0 = default 192_000)
    uint32_t keys;          // 0 = normal export, >0 = light proxy GOP
};
FC_API int32_t fc_export_caps(uint32_t* caps);
FC_API int32_t fc_export_begin_ex(const char* path, size_t len, const FcExportSpec* spec, uint32_t* hardware);
FC_API int32_t fc_reveal_file(const char* path, size_t len);

// --- Pro Compositing & Color (ABI 20) ---
struct FcCompParams {
    uint32_t blend;         // 0=normal, 1=multiply, 2=screen, 3=overlay, 4=add, 5=soft_light
    float opacity;          // 0..1
    uint32_t mask_kind;     // 0=none, 1=linear, 2=rect, 3=circle
    uint32_t mask_invert;   // 0/1
    float mask_x, mask_y, mask_w, mask_h, mask_angle, mask_feather;
    uint32_t chroma_on;     // 0/1
    uint32_t chroma_color;  // 0xRRGGBB
    float chroma_sim, chroma_smooth, chroma_spill;
    uint64_t lut_tex;       // handle from fc_lut3d_create, 0 = none
    float lut_strength;     // 0..1
    uint64_t curve_tex;     // 256x1 RGBA8 texture (R,G,B,Master), 0 = none
    float wheels[12];       // lift(rgba), gamma(rgba), gain(rgba) in -1..1
    float hsl[24];          // 8 bands: hue, sat, lum in -1..1
};
FC_API int32_t fc_lut3d_create(const uint8_t* rgba, uint32_t size, uint64_t* tex);
FC_API int32_t fc_lut3d_free(uint64_t tex);
FC_API int32_t fc_comp_apply(uint64_t base_tex, uint64_t fg_tex, uint32_t w, uint32_t h, const FcCompParams* p, uint64_t* out_tex);


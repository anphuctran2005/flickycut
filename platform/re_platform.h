// The whole boundary between the app and Windows. The app always calls; nothing here calls back.
// Functions return 0 or a negative RE_ code. Times are in Media Foundation's 100 ns units.
#pragma once
#include <stddef.h>
#include <stdint.h>

#define RE_API extern "C" __declspec(dllexport)
#define RE_ABI 10

enum { RE_OK = 0, RE_FAIL = -1, RE_BAD_HANDLE = -2, RE_BUSY = -3, RE_EOS = -4, RE_NO_STREAM = -5, RE_UNSUPPORTED = -6, RE_LOST = -7 };

enum {
    RE_EV_CLOSE = 1, RE_EV_RESIZE, RE_EV_MOVE, RE_EV_DOWN, RE_EV_UP, RE_EV_WHEEL, RE_EV_KEY, RE_EV_CHAR,
    RE_EV_DROP, RE_EV_PAINT
};
struct ReEvent { uint32_t kind; int32_t x, y; uint32_t code; uint32_t mods; float wheel; };

// look, for videos and pictures: how much brighter, richer in contrast, more colorful and warmer, each from -127 to 127.
// kind: 0 solid, 1 text (coverage tinted by color), 2 video BT.709, 3 video BT.601, 4 picture. color is 0xAABBGGRR; of a video only the alpha counts.
struct ReQuad { float x, y, w, h, u, v, uw, vh; uint32_t color; float radius; uint32_t kind; uint32_t turns; uint64_t tex;
    int8_t look[4]; uint32_t none; };

struct ReFrame { uint64_t tex; int64_t pts, dur; uint32_t w, h, tex_w, tex_h; };
struct ReMediaInfo { int64_t duration; uint32_t w, h, fps_num, fps_den, turns, hardware; };
struct ReMemory { uint64_t private_ws, private_bytes, vram; };

RE_API uint32_t re_abi_version();
RE_API int32_t re_init(uint32_t w, uint32_t h, uint32_t adapter, uint32_t visible);
RE_API void re_shutdown();
RE_API size_t re_last_error(char* out, size_t cap);
RE_API size_t re_adapter_name(char* out, size_t cap);
RE_API int32_t re_memory_stats(ReMemory* out);

RE_API int32_t re_wait_events(ReEvent* out, uint32_t cap, uint32_t timeout_ms, uint32_t* count);
RE_API void re_wake();
// 1 if no other copy of the program is running.
RE_API uint32_t re_only_copy();
RE_API uint32_t re_speaks_vietnamese();                 // 1 if Windows is in Vietnamese or seems to be in Vietnam
RE_API void re_set_language(uint32_t vietnamese);        // of the file dialogs
// Keeps the display on, for the calling thread's playback. Called by the main thread only.
RE_API int32_t re_keep_awake(uint32_t on);
RE_API size_t re_take_drop(char* out, size_t cap);
// kind: 0 videos (several, separated by '\n'), 1 project. *len is 0 if the user cancels.
RE_API int32_t re_open_dialog(uint32_t kind, char* out, size_t cap, size_t* len);
// kind: 1 project, 2 MP4. name is the one to suggest.
RE_API int32_t re_save_dialog(uint32_t kind, const char* name, size_t name_len, char* out, size_t cap, size_t* len);
// kind: 0 a message, 1 yes/no, 2 yes/no/cancel. Returns 1 for yes or OK, 0 for no, -1 for cancel.
RE_API int32_t re_message(uint32_t kind, const char* text, size_t len);
RE_API void re_set_title(const char* text, size_t len);
RE_API void re_set_cursor(uint32_t kind);  // 0 arrow, 1 left-right, 2 hand
RE_API void re_window_size(uint32_t* w, uint32_t* h, float* scale);

// RE_LOST: the GPU was reset or taken away. Then nothing works until re_restore, for which every media and export must be
// closed. No texture outlives it.
RE_API int32_t re_restore();
// For tests, from then on: 1 the GPU is lost, until re_restore; 2 the sound device is lost, once; 3 there is none; 4 there is again.
RE_API void re_test_lose(uint32_t what);
RE_API int32_t re_frame_draw(const ReQuad* quads, size_t n, uint32_t clear, uint32_t vsync);
RE_API int32_t re_text_raster(const char* text, size_t len, float px, uint64_t* tex, uint32_t* w, uint32_t* h);
// Text of several lines, broken to fit max_w. kind: 0 plain and to the left, 1 a title, bold and centered.
// The lines are laid out at px and only then scaled, so that they break in the same places at every scale.
RE_API int32_t re_lines_raster(const char* text, size_t len, float px, float max_w, float scale, uint32_t kind, uint64_t* tex, uint32_t* w, uint32_t* h);
// Where the caret goes before byte `at`, and the byte nearest to a point, both in pixels of the texture at scale 1.
RE_API int32_t re_lines_caret(const char* text, size_t len, float px, float max_w, uint32_t kind, size_t at, float* x, float* y, float* h);
RE_API size_t re_lines_index(const char* text, size_t len, float px, float max_w, uint32_t kind, float x, float y);
// The clipboard's text. Returns its length, 0 if there is none or it doesn't fit.
RE_API size_t re_clipboard(char* out, size_t cap);
// Draws into a new texture of its own.
RE_API int32_t re_texture_render(const ReQuad* quads, size_t n, uint32_t w, uint32_t h, uint32_t clear, uint64_t* tex);
RE_API int32_t re_texture_free(uint64_t tex);
// Pictures in and out: 4 bytes a pixel, blue first, no gaps between the rows. len must be w * h * 4.
RE_API int32_t re_texture_create(const uint8_t* data, size_t len, uint32_t w, uint32_t h, uint64_t* tex);
RE_API int32_t re_texture_read(uint64_t tex, uint8_t* out, size_t len);

// want: 1 video, 2 audio. One handle reads one stream and belongs to one thread at a time.
RE_API int32_t re_media_open(const char* path, size_t len, uint32_t want, uint64_t* out);
// Opens the sound of an MP3 given as whole frames, which are copied. Its times begin at 0 with the first of them.
RE_API int32_t re_media_open_mp3(const uint8_t* data, size_t len, uint64_t* out);
RE_API int32_t re_media_info(uint64_t media, ReMediaInfo* out);
// How far the key frames before and after a time are from each other. 0 if that isn't known.
RE_API int32_t re_media_key_gap(uint64_t media, int64_t time, int64_t* gap);
// The frames read next may begin anywhere before `time`: give re_media_read_video the time too.
RE_API int32_t re_media_seek(uint64_t media, int64_t time);
// Skips, without copying, the frames that end at or before min_time.
RE_API int32_t re_media_read_video(uint64_t media, int64_t min_time, ReFrame* out);
// 48 kHz stereo f32. pts is the time of the first frame written.
RE_API int32_t re_media_read_audio(uint64_t media, float* out, uint32_t cap_frames, uint32_t* got, int64_t* pts);
// Frames that were read stay valid until they are released.
RE_API int32_t re_media_close(uint64_t media);
RE_API int32_t re_frame_release(uint64_t tex);

// All calls but re_audio_position are made by one thread. With no device there is a silent one, which keeps time.
// re_audio_wait_write fails when the device is gone or another one is the default: open again. The position stays.
RE_API int32_t re_audio_open();
RE_API int32_t re_audio_wait_write(const float* data, uint32_t frames, uint32_t* written);
RE_API int32_t re_audio_pause(uint32_t paused);
RE_API int32_t re_audio_reset();
RE_API int32_t re_audio_position(int64_t* time);
RE_API void re_audio_close();

// Writes an MP4 (H.264, AAC). One export at a time, all calls from one thread. Times are in 100 ns units.
// The same without sound, and with a key frame every `keys` frames, so that seeking in it is quick.
RE_API int32_t re_light_begin(const char* path, size_t len, uint32_t w, uint32_t h, uint32_t fps, uint32_t bitrate, uint32_t keys);
RE_API int32_t re_export_begin(const char* path, size_t len, uint32_t w, uint32_t h, uint32_t fps, uint32_t bitrate, uint32_t* hardware);
RE_API int32_t re_export_video(const ReQuad* quads, size_t n, int64_t time, int64_t duration);
RE_API int32_t re_export_audio(const float* data, uint32_t frames, int64_t time);
RE_API int32_t re_export_finish();
RE_API void re_export_abort();

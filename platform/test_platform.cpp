// Tests re_platform.dll with no Rattle in the process, so that a fault can be blamed on one side.
//   test_platform video FILE FRAMES TURNS   FRAMES 0: a damaged file, only must not crash
//   test_platform audio FILE SECONDS
//   test_platform core
//   test_platform locks   hangs if drawing and letting go of a picture take the locks in different orders
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include "re_platform.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <math.h>
#include <atomic>
#include <thread>
#include <vector>

static int bad = 0;
#define CHECK(c) do { if (!(c)) { char e[200]; size_t n = re_last_error(e, 199); e[n] = 0; \
    printf("  FAIL line %d: %s [%s]\n", __LINE__, #c, e); bad++; } } while (0)

static void video(const char* f, int frames, uint32_t turns) {
    uint64_t m = 0;
    int32_t r = re_media_open(f, strlen(f), 1, &m);
    if (!frames && r) { printf("  refused: %d\n", r); return; }
    CHECK(r == 0);
    if (r) return;
    ReMediaInfo i;
    CHECK(re_media_info(m, &i) == 0 && i.w && i.h && i.duration > 0);
    CHECK(!frames || i.turns == turns);
    std::vector<int64_t> at;
    ReFrame x;
    int64_t last = -1;
    while ((r = re_media_read_video(m, -1, &x)) == 0) {
        CHECK(x.pts > last);
        last = x.pts;
        at.push_back(x.pts);
        CHECK(re_frame_release(x.tex) == 0);
    }
    re_media_info(m, &i);
    printf("  %s: %ux%u, %zu frames, turns %u, hardware %u, end %d\n", f, i.w, i.h, at.size(), i.turns, i.hardware, r);
    if (!frames) { re_media_close(m); return; }
    CHECK(r == RE_EOS);
    CHECK((int)at.size() == frames);
    srand(7);
    for (int k = 0; k < 25 && at.size() > 2; k++) {  // a seek gives the frame that is on screen at that time
        size_t n = rand() % (at.size() - 1);
        int64_t t = (at[n] + at[n + 1]) / 2;
        CHECK(re_media_seek(m, t) == 0);
        CHECK(re_media_read_video(m, t, &x) == 0);
        if (x.pts != at[n]) { printf("  FAIL seek %lld gave %lld, not %lld\n", (long long)t, (long long)x.pts, (long long)at[n]); bad++; }
        re_frame_release(x.tex);
    }
    CHECK(re_media_seek(m, 0) == 0);
    ReFrame held[8];
    for (auto& h : held) CHECK(re_media_read_video(m, -1, &h) == 0);
    CHECK(re_media_read_video(m, -1, &x) == RE_BUSY);  // the limit on held frames
    CHECK(re_frame_release(held[0].tex) == 0);
    CHECK(re_frame_release(held[0].tex) == RE_BAD_HANDLE);  // a stale handle is refused
    CHECK(re_media_read_video(m, -1, &x) == 0);
    CHECK(re_media_close(m) == 0);
    CHECK(re_media_close(m) == RE_BAD_HANDLE);
    CHECK(re_frame_release(x.tex) == 0);  // a frame outlives its media
    for (int i = 1; i < 8; i++) CHECK(re_frame_release(held[i].tex) == 0);
    CHECK(re_frame_release(x.tex) == RE_BAD_HANDLE);
}

static void locks() {
    std::atomic<bool> stop{false};
    ReQuad q{};
    q.w = q.h = 16; q.color = 0xffffffff;
    auto once = [&q] {
        uint64_t t = 0;
        return re_texture_render(&q, 1, 16, 16, 0, &t) == 0 && re_texture_free(t) == 0;
    };
    std::atomic<int> failed{0};
    std::thread other([&] { while (!stop) if (!once()) failed++; });
    for (int i = 0; i < 20000; i++) if (!once()) failed++;
    stop = true;
    other.join();
    CHECK(failed == 0);
}

static void audio(const char* f, double seconds) {
    uint64_t m = 0;
    int32_t r = re_media_open(f, strlen(f), 2, &m);
    if (seconds == 0) { CHECK(r == RE_NO_STREAM); return; }
    CHECK(r == 0);
    if (r) return;
    static float b[2 * 4800];
    uint32_t got;
    int64_t pts, n = 0;
    float peak = 0;
    while ((r = re_media_read_audio(m, b, 4800, &got, &pts)) == 0) {
        n += got;
        for (uint32_t i = 0; i < got * 2; i++) if (b[i] > peak) peak = b[i];
    }
    printf("  %s: %.3f s, peak %.3f\n", f, n / 48000.0, peak);
    CHECK(r == RE_EOS && peak > 0.05f && peak < 0.5f);
    CHECK(n / 48000.0 > seconds - 0.1 && n / 48000.0 < seconds + 0.1);
    re_media_close(m);
}

// Two seconds of three flat colours, a third of the picture each, and a tone.
static void write(const char* f) {
    uint32_t hw = 0;
    CHECK(re_export_begin(f, strlen(f), 1280, 720, 30, 6000000, &hw) == 0);
    printf("  hardware encoder: %u\n", hw);
    ReQuad q[3] = {};
    const uint32_t color[3] = {0xff2020e0, 0xff20c020, 0xffe04020};
    for (int i = 0; i < 3; i++) q[i] = {i * 1280 / 3.f, 0, 1280 / 3.f, 720, 0, 0, 1, 1, color[i], 0, 0, 0, 0};
    std::vector<float> a(1600 * 2);
    for (int i = 0; i < 60; i++) {
        for (int k = 0; k < 1600; k++) a[k * 2] = a[k * 2 + 1] = 0.25f * sinf((i * 1600 + k) * 440 * 6.2831853f / 48000);
        CHECK(re_export_video(q, 3, i * 10000000LL / 30, 333333) == 0);
        CHECK(re_export_audio(a.data(), 1600, i * 10000000LL / 30) == 0);
    }
    CHECK(re_export_finish() == 0);
    CHECK(re_export_finish() == RE_BAD_HANDLE);
    const char* no = "Z:/no/such/folder.mp4";
    CHECK(re_export_begin(no, strlen(no), 1280, 720, 30, 6000000, &hw) < 0);
}

static void core() {
    CHECK(re_abi_version() == RE_ABI);
    CHECK(re_keep_awake(1) == 0 && re_keep_awake(0) == 0);
    uint64_t t[3], z;
    uint32_t w, h;
    const char* s = "Tiếng Việt: ắ ằ ẵ ậ ễ ộ ự đ";
    for (auto& x : t) CHECK(re_text_raster(s, strlen(s), 16, &x, &w, &h) == 0 && w > 100 && h > 10);
    ReQuad q[2] = {{0, 0, 50, 50, 0, 0, 1, 1, 0xff0000ff, 8, 0, 0, 0}, {5, 5, (float)w, (float)h, 0, 0, 1, 1, ~0u, 0, 1, 0, t[0]}};
    CHECK(re_frame_draw(q, 2, 0xff202020, 0) == 0);
    CHECK(re_texture_free(t[0]) == 0 && re_texture_free(t[0]) == RE_BAD_HANDLE);
    CHECK(re_frame_draw(q, 2, 0xff202020, 0) == 0);  // draws with a stale handle
    CHECK(re_text_raster("", 0, 16, &z, &w, &h) == 0);
    CHECK(re_texture_free(z) == 0);
    // Lines break in the same places at every scale, and the caret and the mouse agree about where the letters are.
    const char* title = "Xin chào các bạn, đây là một dòng chữ dài";
    size_t tl = strlen(title);
    uint32_t w2, h2;
    CHECK(re_lines_raster(title, tl, 90, 600, 1, 1, &z, &w, &h) == 0 && re_texture_free(z) == 0 && w <= 640 && h > 200);
    for (float k : {0.21f, 0.37f, 0.6667f}) {
        CHECK(re_lines_raster(title, tl, 90, 600, k, 1, &z, &w2, &h2) == 0 && re_texture_free(z) == 0);
        CHECK(fabsf(w2 - w * k) < 2 && fabsf(h2 - h * k) < 2);
    }
    for (uint32_t kind : {0u, 1u}) for (size_t i = 0; i < tl; i++) {
        if ((title[i] & 0xC0) == 0x80 || title[i] == ' ') continue;
        float x, y, ch;
        CHECK(re_lines_caret(title, tl, 20, 150, kind, i, &x, &y, &ch) == 0 && ch > 20);
        CHECK(re_lines_index(title, tl, 20, 150, kind, x + 1, y + ch / 2) == i);
    }
    CHECK(re_media_open("no such file", 12, 1, &z) < 0);
    uint64_t pic;
    CHECK(re_texture_render(q, 1, 160, 90, 0, &pic) == 0 && re_texture_free(pic) == 0);
    ReMemory mem;
    CHECK(re_memory_stats(&mem) == 0 && mem.private_ws > 0);
    printf("  private working set %.1f MB, vram %.1f MB\n", mem.private_ws / 1e6, mem.vram / 1e6);
    CHECK(re_audio_open() == 0);
    std::vector<float> quiet(9600);
    uint32_t n;
    int64_t a = 0;
    CHECK(re_audio_wait_write(quiet.data(), 4800, &n) == 0 && n > 0);
    CHECK(re_audio_pause(0) == 0);
    for (int i = 0; i < 40 && a <= 0; i++) { CHECK(re_audio_wait_write(quiet.data(), 4800, &n) == 0); re_audio_position(&a); }
    CHECK(a > 0);  // the clock runs
    CHECK(re_audio_reset() == 0 && re_audio_position(&a) == 0 && a == 0);
    // Without a device the clock runs all the same, at the right speed, and stops when paused.
    re_test_lose(3);
    int32_t gone = 0;
    for (int i = 0; i < 300 && !gone; i++) { gone = re_audio_wait_write(quiet.data(), 4800, &n); Sleep(5); }
    CHECK(gone < 0 && re_audio_open() == 0 && re_audio_pause(0) == 0);
    LARGE_INTEGER t0, t1, f;
    QueryPerformanceFrequency(&f);
    QueryPerformanceCounter(&t0);
    int64_t fed = 0;
    do { CHECK(re_audio_wait_write(quiet.data(), 4800, &n) == 0); fed += n; QueryPerformanceCounter(&t1); } while (t1.QuadPart - t0.QuadPart < f.QuadPart / 2);
    CHECK(re_audio_position(&a) == 0 && a > 4900000 && a < 5300000 && fed >= 24000 && fed <= 36000);
    int64_t b = 0;
    CHECK(re_audio_pause(1) == 0 && re_audio_position(&a) == 0);
    Sleep(30);
    CHECK(re_audio_position(&b) == 0 && a == b);
    re_test_lose(4);
    // A lost GPU is said to be, and can be had again.
    CHECK(re_frame_draw(q, 1, 0, 0) == 0);
    re_test_lose(1);
    CHECK(re_frame_draw(q, 1, 0, 0) == RE_LOST);
    for (int i = 0; i < 3; i++) CHECK(re_restore() == 0 && re_frame_draw(q, 1, 0, 0) == 0);
    CHECK(re_texture_render(q, 1, 160, 90, 0, &pic) == 0 && re_texture_free(pic) == 0);
}

int main(int n, char** v) {
    uint32_t adapter = getenv("RE_ADAPTER") ? atoi(getenv("RE_ADAPTER")) : 0;
    int32_t r = re_init(800, 600, adapter, 0);
    CHECK(r == 0);
    if (!r) {
        if (n == 5 && !strcmp(v[1], "video")) video(v[2], atoi(v[3]), atoi(v[4]));
        else if (n == 4 && !strcmp(v[1], "audio")) audio(v[2], atof(v[3]));
        else if (n == 3 && !strcmp(v[1], "write")) write(v[2]);
        else if (n == 2 && !strcmp(v[1], "locks")) locks();
        else core();
        re_shutdown();
    }
    printf("%s\n", bad ? "FAILED" : "ok");
    return bad != 0;
}

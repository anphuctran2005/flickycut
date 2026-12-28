#include "internal.h"
#include <atomic>
#include <math.h>
#include <mmreg.h>
#include <audioclient.h>
#include <mmdeviceapi.h>
#include <thread>

static Com<IMMDeviceEnumerator> g_all;
static Com<IAudioClient> g_client;
static Com<IAudioRenderClient> g_render;
static Com<IAudioClock> g_clock;
static std::wstring g_id;  // the device's
static HANDLE g_event;
static UINT32 g_size;
static bool g_open, g_running;
static ULONGLONG g_looked;  // when the default device was last asked for
static int64_t g_last;      // the position when the device was last there to ask
// The silent device: how far it was when it last started, when that was, and how many frames it was given.
static int64_t g_played;
static LARGE_INTEGER g_since;
static int64_t g_fed;
static SRWLOCK g_lock = SRWLOCK_INIT;  // the clock is read by the main thread
static std::atomic<bool> g_test_none, g_test_gone;

static std::wstring default_device(Com<IMMDevice>& d) {
    if (g_test_none) return {};
    if (!g_all && FAILED(CoCreateInstance(__uuidof(MMDeviceEnumerator), nullptr, CLSCTX_ALL, __uuidof(IMMDeviceEnumerator), (void**)g_all.put()))) return {};
    wchar_t* s = nullptr;
    if (FAILED(g_all->GetDefaultAudioEndpoint(eRender, eMultimedia, d.put())) || FAILED(d->GetId(&s))) return {};
    std::wstring id = s;
    CoTaskMemFree(s);
    return id;
}
static HRESULT start(IMMDevice* d) {
    WAVEFORMATEX f{WAVE_FORMAT_IEEE_FLOAT, 2, 48000, 384000, 8, 32, 0};
    HRESULT hr = d->Activate(__uuidof(IAudioClient), CLSCTX_ALL, nullptr, (void**)g_client.put());
    if (SUCCEEDED(hr))
        hr = g_client->Initialize(AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_EVENTCALLBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
            2000000, 0,  // 0.2 s, which covers opening the next clip's file. A seek empties it
            &f, nullptr);
    if (SUCCEEDED(hr)) hr = g_client->SetEventHandle(g_event);
    if (SUCCEEDED(hr)) hr = g_client->GetBufferSize(&g_size);
    if (SUCCEEDED(hr)) hr = g_client->GetService(__uuidof(IAudioRenderClient), (void**)g_render.put());
    if (SUCCEEDED(hr)) hr = g_client->GetService(__uuidof(IAudioClock), (void**)g_clock.put());
    return hr;
}

FC_API int32_t fc_audio_open() {
    com_thread();
    fc_audio_close();
    Com<IMMDevice> d;
    std::wstring id = default_device(d);
    Lock l(g_lock);
    g_event = CreateEventW(nullptr, FALSE, FALSE, nullptr);
    if (id.empty() || FAILED(start(d.p))) { g_clock.reset(); g_render.reset(); g_client.reset(); g_size = 9600; }
    g_id = id;
    g_looked = GetTickCount64();
    g_last = g_played = g_fed = 0;
    g_test_gone = false;
    g_open = true;
    return FC_OK;
}

// The caller holds the lock.
static int64_t silent_position() {
    if (!g_running) return g_played;
    LARGE_INTEGER t, f;
    QueryPerformanceCounter(&t);
    QueryPerformanceFrequency(&f);
    int64_t n = t.QuadPart - g_since.QuadPart;
    return g_played + n / f.QuadPart * 10000000 + n % f.QuadPart * 10000000 / f.QuadPart;
}
static uint32_t silent_write(uint32_t frames) {
    int64_t pad;
    { Lock l(g_lock); pad = g_fed - silent_position() * 48 / 10000; }
    if (pad < 0) { g_fed -= pad; pad = 0; }
    if (pad >= g_size) { Sleep(10); return 0; }
    uint32_t n = g_size - pad < frames ? (uint32_t)(g_size - pad) : frames;
    g_fed += n;
    return n;
}

FC_API int32_t fc_audio_wait_write(const float* data, uint32_t frames, uint32_t* written) {
    *written = 0;
    if (!g_open) return FC_BAD_HANDLE;
    if (g_test_gone) return fail("audio device lost", E_FAIL);
    if (GetTickCount64() - g_looked >= 1000) {
        g_looked = GetTickCount64();
        Com<IMMDevice> d;
        std::wstring id = default_device(d);
        if (id != g_id) return fail("another audio device", S_FALSE);
    }
    if (!g_client) { *written = silent_write(frames); return FC_OK; }
    UINT32 pad = 0;
    HRESULT hr = g_client->GetCurrentPadding(&pad);
    if (SUCCEEDED(hr) && pad >= g_size) {
        WaitForSingleObject(g_event, 50);
        hr = g_client->GetCurrentPadding(&pad);
    }
    if (FAILED(hr)) return fail("audio device lost", hr);
    UINT32 n = g_size - pad < frames ? g_size - pad : frames;
    if (!n) return FC_OK;
    BYTE* p = nullptr;
    if (FAILED(hr = g_render->GetBuffer(n, &p))) return fail("audio buffer", hr);
    memcpy(p, data, n * 8);
    if (FAILED(hr = g_render->ReleaseBuffer(n, 0))) return fail("audio buffer", hr);
    *written = n;
    return FC_OK;
}
FC_API int32_t fc_audio_pause(uint32_t paused) {
    if (!g_open) return FC_BAD_HANDLE;
    if (paused == (g_running ? 0u : 1u)) return FC_OK;
    if (g_client) {
        HRESULT hr = paused ? g_client->Stop() : g_client->Start();
        if (FAILED(hr)) return fail("audio start", hr);
        g_running = !paused;
        return FC_OK;
    }
    Lock l(g_lock);
    g_played = silent_position();
    QueryPerformanceCounter(&g_since);
    g_running = !paused;
    return FC_OK;
}
FC_API int32_t fc_audio_reset() {
    int32_t r = fc_audio_pause(1);
    if (r) return r;
    HRESULT hr = g_client ? g_client->Reset() : S_OK;
    if (FAILED(hr)) return fail("audio reset", hr);
    Lock l(g_lock);
    g_last = g_played = g_fed = 0;
    return FC_OK;
}
FC_API int32_t fc_audio_position(int64_t* time) {
    Lock l(g_lock);
    *time = 0;
    if (!g_open) return FC_BAD_HANDLE;
    if (!g_client) { *time = silent_position(); return FC_OK; }
    UINT64 f = 0, p = 0, at = 0;
    if (!g_test_gone && SUCCEEDED(g_clock->GetFrequency(&f)) && f && SUCCEEDED(g_clock->GetPosition(&p, &at)))
        g_last = (int64_t)(p / f * 10000000 + p % f * 10000000 / f);
    *time = g_last;  // a device that is gone doesn't know any more, and 0 would be a jump back
    return FC_OK;
}
FC_API void fc_audio_close() {
    Lock l(g_lock);
    if (g_client && g_running) g_client->Stop();
    g_open = g_running = false;
    g_clock.reset(); g_render.reset(); g_client.reset();
    if (g_event) CloseHandle(g_event);
    g_event = nullptr;
}
void audio_test(uint32_t what) {
    if (what == 2) g_test_gone = true;
    if (what == 3) g_test_none = true;
    if (what == 4) g_test_none = false;
}

// ---- WASAPI microphone voiceover capture (48 kHz stereo 16-bit PCM WAV)
static std::thread g_rec_thread;
static std::atomic<bool> g_rec_stop_flag{false};
static std::atomic<bool> g_rec_active{false};
static std::atomic<float> g_rec_peak{0.0f};

static void write_wav_header(HANDLE f, uint32_t data_bytes) {
    uint8_t h[44] = {'R','I','F','F', 0,0,0,0, 'W','A','V','E', 'f','m','t',' ',
        16,0,0,0, 1,0, 2,0, 0x80,0xBB,0,0, 0x00,0xEE,0x02,0, 4,0, 16,0, 'd','a','t','a', 0,0,0,0};
    uint32_t riff = 36 + data_bytes;
    memcpy(h + 4, &riff, 4);
    memcpy(h + 40, &data_bytes, 4);
    DWORD w = 0;
    SetFilePointer(f, 0, nullptr, FILE_BEGIN);
    WriteFile(f, h, 44, &w, nullptr);
}

FC_API int32_t fc_rec_start(const char* path, size_t len) {
    fc_rec_stop();
    com_thread();
    Com<IMMDeviceEnumerator> en;
    Com<IMMDevice> dev;
    Com<IAudioClient> cli;
    Com<IAudioCaptureClient> cap;
    HRESULT hr = CoCreateInstance(__uuidof(MMDeviceEnumerator), nullptr, CLSCTX_ALL, __uuidof(IMMDeviceEnumerator), (void**)en.put());
    if (SUCCEEDED(hr)) hr = en->GetDefaultAudioEndpoint(eCapture, eConsole, dev.put());
    if (FAILED(hr)) return fail("no microphone", hr, FC_NO_STREAM);
    if (FAILED(hr = dev->Activate(__uuidof(IAudioClient), CLSCTX_ALL, nullptr, (void**)cli.put()))) return fail("mic client", hr);
    WAVEFORMATEX wf{WAVE_FORMAT_PCM, 2, 48000, 192000, 4, 16, 0};
    DWORD flags = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
    if (FAILED(hr = cli->Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 2000000, 0, &wf, nullptr))) return fail("mic init", hr);
    if (FAILED(hr = cli->GetService(__uuidof(IAudioCaptureClient), (void**)cap.put()))) return fail("mic capture", hr);
    std::wstring wpath = widen(path, len);
    HANDLE file = CreateFileW(wpath.c_str(), GENERIC_WRITE, FILE_SHARE_READ, nullptr, CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, nullptr);
    if (file == INVALID_HANDLE_VALUE) return fail("mic file", HRESULT_FROM_WIN32(GetLastError()));
    write_wav_header(file, 0);
    if (FAILED(hr = cli->Start())) { CloseHandle(file); return fail("mic start", hr); }
    g_rec_stop_flag = false;
    g_rec_peak = 0.0f;
    g_rec_active = true;
    g_rec_thread = std::thread([cli = std::move(cli), cap = std::move(cap), file]() mutable {
        CoInitializeEx(nullptr, COINIT_MULTITHREADED);
        uint32_t total = 0;
        while (!g_rec_stop_flag) {
            UINT32 pkt = 0;
            if (FAILED(cap->GetNextPacketSize(&pkt))) break;
            if (pkt == 0) { Sleep(10); continue; }
            while (pkt > 0) {
                BYTE* data = nullptr; UINT32 frames = 0; DWORD fl = 0;
                if (FAILED(cap->GetBuffer(&data, &frames, &fl, nullptr, nullptr))) { pkt = 0; break; }
                uint32_t bytes = frames * 4;
                float peak = 0.0f;
                if (fl & AUDCLNT_BUFFERFLAGS_SILENT) {
                    static uint8_t zeros[4096]{};
                    uint32_t rem = bytes;
                    while (rem > 0) { DWORD w = 0; uint32_t n = rem < 4096 ? rem : 4096; WriteFile(file, zeros, n, &w, nullptr); rem -= n; total += w; }
                } else {
                    const int16_t* s = (const int16_t*)data;
                    for (UINT32 i = 0; i < frames * 2; i++) { float v = fabsf(s[i] / 32768.0f); if (v > peak) peak = v; }
                    DWORD w = 0;
                    WriteFile(file, data, bytes, &w, nullptr);
                    total += w;
                }
                g_rec_peak = peak;
                cap->ReleaseBuffer(frames);
                if (FAILED(cap->GetNextPacketSize(&pkt))) break;
            }
        }
        cli->Stop();
        write_wav_header(file, total);
        CloseHandle(file);
        g_rec_peak = 0.0f;
        g_rec_active = false;
        CoUninitialize();
    });
    return FC_OK;
}
FC_API int32_t fc_rec_level(float* peak) { *peak = g_rec_peak.load(); return g_rec_active ? FC_OK : FC_NO_STREAM; }
FC_API int32_t fc_rec_stop() {
    g_rec_stop_flag = true;
    if (g_rec_thread.joinable()) g_rec_thread.join();
    g_rec_active = false;
    g_rec_peak = 0.0f;
    return FC_OK;
}
void audio_stop_all() { fc_rec_stop(); fc_audio_close(); g_all.reset(); }

#include "internal.h"
#include <mmreg.h>
#include <audioclient.h>
#include <mmdeviceapi.h>

static Com<IAudioClient> g_client;
static Com<IAudioRenderClient> g_render;
static Com<IAudioClock> g_clock;
static HANDLE g_event;
static UINT32 g_size;
static bool g_running;
static SRWLOCK g_lock = SRWLOCK_INIT;  // the clock is read by the main thread

RE_API int32_t re_audio_open() {
    com_thread();
    re_audio_close();
    Com<IMMDeviceEnumerator> e;
    Com<IMMDevice> d;
    HRESULT hr = CoCreateInstance(__uuidof(MMDeviceEnumerator), nullptr, CLSCTX_ALL, __uuidof(IMMDeviceEnumerator), (void**)e.put());
    if (SUCCEEDED(hr)) hr = e->GetDefaultAudioEndpoint(eRender, eMultimedia, d.put());
    if (FAILED(hr)) return fail("no audio device", hr, RE_NO_STREAM);
    Lock l(g_lock);
    WAVEFORMATEX f{WAVE_FORMAT_IEEE_FLOAT, 2, 48000, 384000, 8, 32, 0};
    if (SUCCEEDED(hr = d->Activate(__uuidof(IAudioClient), CLSCTX_ALL, nullptr, (void**)g_client.put())))
        hr = g_client->Initialize(AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_EVENTCALLBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
            2000000, 0,  // 0.2 s, which covers opening the next clip's file. A seek empties it
            &f, nullptr);
    g_event = CreateEventW(nullptr, FALSE, FALSE, nullptr);
    if (SUCCEEDED(hr)) hr = g_client->SetEventHandle(g_event);
    if (SUCCEEDED(hr)) hr = g_client->GetBufferSize(&g_size);
    if (SUCCEEDED(hr)) hr = g_client->GetService(__uuidof(IAudioRenderClient), (void**)g_render.put());
    if (SUCCEEDED(hr)) hr = g_client->GetService(__uuidof(IAudioClock), (void**)g_clock.put());
    if (FAILED(hr)) { g_clock.reset(); g_render.reset(); g_client.reset(); return fail("audio device", hr); }
    return RE_OK;
}

RE_API int32_t re_audio_wait_write(const float* data, uint32_t frames, uint32_t* written) {
    *written = 0;
    if (!g_client) return RE_BAD_HANDLE;
    UINT32 pad = 0;
    HRESULT hr = g_client->GetCurrentPadding(&pad);
    if (SUCCEEDED(hr) && pad >= g_size) {
        WaitForSingleObject(g_event, 50);
        hr = g_client->GetCurrentPadding(&pad);
    }
    if (FAILED(hr)) return fail("audio device lost", hr);
    UINT32 n = g_size - pad < frames ? g_size - pad : frames;
    if (!n) return RE_OK;
    BYTE* p = nullptr;
    if (FAILED(hr = g_render->GetBuffer(n, &p))) return fail("audio buffer", hr);
    memcpy(p, data, n * 8);
    if (FAILED(hr = g_render->ReleaseBuffer(n, 0))) return fail("audio buffer", hr);
    *written = n;
    return RE_OK;
}
RE_API int32_t re_audio_pause(uint32_t paused) {
    if (!g_client) return RE_BAD_HANDLE;
    if (paused == (g_running ? 0u : 1u)) return RE_OK;
    HRESULT hr = paused ? g_client->Stop() : g_client->Start();
    if (FAILED(hr)) return fail("audio start", hr);
    g_running = !paused;
    return RE_OK;
}
RE_API int32_t re_audio_reset() {
    int32_t r = re_audio_pause(1);
    if (r) return r;
    HRESULT hr = g_client->Reset();
    return FAILED(hr) ? fail("audio reset", hr) : RE_OK;
}
RE_API int32_t re_audio_position(int64_t* time) {
    Lock l(g_lock);
    *time = 0;
    if (!g_clock) return RE_BAD_HANDLE;
    UINT64 f = 0, p = 0, at = 0;
    HRESULT hr = g_clock->GetFrequency(&f);
    if (SUCCEEDED(hr)) hr = g_clock->GetPosition(&p, &at);
    if (FAILED(hr) || !f) return fail("audio clock", hr);
    *time = (int64_t)(p / f * 10000000 + p % f * 10000000 / f);
    return RE_OK;
}
RE_API void re_audio_close() {
    Lock l(g_lock);
    if (g_client && g_running) g_client->Stop();
    g_running = false;
    g_clock.reset(); g_render.reset(); g_client.reset();
    if (g_event) CloseHandle(g_event);
    g_event = nullptr;
}
void audio_stop_all() { re_audio_close(); }

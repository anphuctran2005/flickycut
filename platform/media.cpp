#include "internal.h"
#include <mfapi.h>
#include <mferror.h>
#include <mfidl.h>
#include <mfreadwrite.h>
#include <mftransform.h>
#include <shlwapi.h>
#include <strmif.h>
#include <vector>

STDAPI MFCreateMFByteStreamOnStream(IStream*, IMFByteStream**);  // mingw-w64's headers lack it

// Nor these.
MIDL_INTERFACE("26afea53-d9ed-42b5-ab80-e64f9ee34779") IMFSeekInfo : public IUnknown {
    virtual HRESULT STDMETHODCALLTYPE GetNearestKeyFrames(const GUID* format, const PROPVARIANT* at, PROPVARIANT* before, PROPVARIANT* after) = 0;
};
__CRT_UUID_DECL(IMFSeekInfo, 0x26afea53, 0xd9ed, 0x42b5, 0xab, 0x80, 0xe6, 0x4f, 0x9e, 0xe3, 0x47, 0x79)
static const GUID SCRUBBING = {0xdd0ac3d8, 0x40e3, 0x4128, {0xac, 0x48, 0xc0, 0xad, 0xd0, 0x67, 0xb7, 0x14}};  // MF_SCRUBBING_SERVICE

static const int POOL = 8;  // the hard limit on frames held for one media

struct PoolFrame { Com<ID3D11Texture2D> t; Com<ID3D11ShaderResourceView> y, uv; uint64_t handle = 0; };
struct Media {
    uint32_t want = 0;
    Com<IMFSourceReader> reader;
    FcMediaInfo info{};
    uint32_t tex_w = 0, tex_h = 0;
    Com<IMFSeekInfo> keys;
    int64_t next = -1;  // where the video read last ends, or -1 if reading can't go on from there
    PoolFrame pool[POOL];
    std::vector<float> rest;  // decoded audio that didn't fit in the caller's buffer
    size_t rest_at = 0;
    int64_t rest_pts = 0;
};
struct MediaSlot { uint32_t gen = 1; Media* m = nullptr; };
static MediaSlot g_media[64];
static const GUID LOW_LATENCY = {0x9c27891a, 0xed7a, 0x40e1, {0x88, 0xe8, 0xb2, 0x27, 0x27, 0xa0, 0x24, 0xee}};  // MF_LOW_LATENCY
static const GUID CODEC_API = {0x901db4c7, 0x31ce, 0x41a2, {0x85, 0xdc, 0x8f, 0xa0, 0xbf, 0x41, 0xb8, 0xda}};    // IID_ICodecAPI
static const GUID WORKERS = {0x9561c3e8, 0xea9e, 0x4435, {0x9b, 0x1e, 0xa9, 0x3e, 0x69, 0x18, 0x94, 0xd8}};      // CODECAPI_AVDecNumWorkerThreads
static SRWLOCK g_lock = SRWLOCK_INIT;  // guards the table and every pool's handles
static Com<IMFDXGIDeviceManager> g_mgr;

static Media* find(uint64_t h) {
    Lock l(g_lock);
    uint32_t i = (uint32_t)h - 1;
    return i < 64 && g_media[i].gen == (uint32_t)(h >> 32) ? g_media[i].m : nullptr;
}

int32_t media_start() {
    HRESULT hr = MFStartup(MF_VERSION, MFSTARTUP_LITE);
    if (FAILED(hr)) return fail("MFStartup", hr);
    UINT token;
    if (FAILED(hr = MFCreateDXGIDeviceManager(&token, g_mgr.put()))) return fail("device manager", hr);
    return FAILED(hr = g_mgr->ResetDevice(gpu(), token)) ? fail("ResetDevice", hr) : FC_OK;
}

IMFDXGIDeviceManager* media_manager() { return g_mgr.p; }

void media_stop() {
    for (MediaSlot& s : g_media) if (s.m) { delete s.m; s.m = nullptr; s.gen++; }
    g_mgr.reset();
    MFShutdown();
}

static void read_format(Media* m) {
    Com<IMFMediaType> t;
    if (FAILED(m->reader->GetCurrentMediaType(MF_SOURCE_READER_FIRST_VIDEO_STREAM, t.put()))) return;
    UINT32 a = 0, b = 0;
    MFGetAttributeSize(t.p, MF_MT_FRAME_SIZE, &a, &b);
    m->tex_w = a; m->tex_h = b;
    m->info.w = a; m->info.h = b;
    MFVideoArea area;
    if (SUCCEEDED(t->GetBlob(MF_MT_MINIMUM_DISPLAY_APERTURE, (UINT8*)&area, sizeof area, nullptr)) && area.Area.cx > 0) {
        m->info.w = area.Area.cx; m->info.h = area.Area.cy;
    }
    if (SUCCEEDED(MFGetAttributeRatio(t.p, MF_MT_FRAME_RATE, &a, &b))) { m->info.fps_num = a; m->info.fps_den = b; }
}

// Left alone it takes a thread for every core and a picture for every thread. Four are nearly as quick, with much less memory.
static void few_threads(IMFSourceReader* r) {
    Com<IMFSourceReaderEx> ex;
    GUID kind;
    Com<IMFTransform> t;
    Com<ICodecAPI> api;
    VARIANT n{};
    n.vt = VT_I4;
    n.lVal = 4;
    if (SUCCEEDED(r->QueryInterface(IID_PPV_ARGS(ex.put()))) && SUCCEEDED(ex->GetTransformForStream(MF_SOURCE_READER_FIRST_VIDEO_STREAM, 0, &kind, t.put())) &&
        SUCCEEDED(t->QueryInterface(CODEC_API, (void**)api.put()))) api->SetValue(&WORKERS, &n);
}
static bool cpu_is_quick(IMFMediaType* t) {
    GUID codec{};
    UINT32 w = 0, h = 0;
    t->GetGUID(MF_MT_SUBTYPE, &codec);
    MFGetAttributeSize(t, MF_MT_FRAME_SIZE, &w, &h);
    return codec == MFVideoFormat_H264 && (uint64_t)w * h <= 1920 * 1088;
}

static int32_t open(const wchar_t* file, IMFByteStream* bytes, uint32_t want, uint64_t* out, bool sw_retry = false) {
    const bool cpu = want == 3;
    if (cpu) want = 1;
    const bool hw = want == 1 && !cpu && !sw_retry && g_mgr.p != nullptr;
    Com<IMFAttributes> at;
    HRESULT hr = MFCreateAttributes(at.put(), 4);
    if (FAILED(hr)) return fail("attributes", hr);
    if (hw) {
        at->SetUnknown(MF_SOURCE_READER_D3D_MANAGER, g_mgr.p);
        at->SetUINT32(MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, TRUE);
        at->SetUINT32(LOW_LATENCY, TRUE);  // or the decoder takes in many frames more before it gives one out
    }
    Media* m = new Media;
    m->want = want;
    auto bad = [&](const char* s, int32_t code) { delete m; return fail(s, hr, code); };
    Com<IMFMediaType> native, t;
    auto retry_sw = [&]() -> int32_t {
        t.reset();
        native.reset();
        at.reset();
        delete m;
        return open(file, bytes, 1, out, true);
    };
    hr = bytes ? MFCreateSourceReaderFromByteStream(bytes, at.p, m->reader.put()) : MFCreateSourceReaderFromURL(file, at.p, m->reader.put());
    if (FAILED(hr)) return hw && !bytes ? retry_sw() : bad("cannot open the file", FC_UNSUPPORTED);
    DWORD stream = want == 1 ? MF_SOURCE_READER_FIRST_VIDEO_STREAM : MF_SOURCE_READER_FIRST_AUDIO_STREAM;
    m->reader->SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS, FALSE);
    if (FAILED(hr = m->reader->SetStreamSelection(stream, TRUE))) return bad("no such stream", FC_NO_STREAM);
    if (FAILED(hr = m->reader->GetNativeMediaType(stream, 0, native.put()))) return bad("no such stream", FC_NO_STREAM);
    if (cpu && !cpu_is_quick(native.p)) {
        native.reset();
        at.reset();
        delete m;
        return open(file, bytes, 1, out);
    }
    if (FAILED(hr = MFCreateMediaType(t.put()))) return bad("media type", FC_FAIL);
    if (want == 1) {
        UINT32 turn = 0;
        native->GetUINT32(MF_MT_VIDEO_ROTATION, &turn);
        m->info.turns = turn / 90 % 4;
        t->SetGUID(MF_MT_MAJOR_TYPE, MFMediaType_Video);
        t->SetGUID(MF_MT_SUBTYPE, MFVideoFormat_NV12);
    } else {
        t->SetGUID(MF_MT_MAJOR_TYPE, MFMediaType_Audio);
        t->SetGUID(MF_MT_SUBTYPE, MFAudioFormat_Float);
        t->SetUINT32(MF_MT_AUDIO_NUM_CHANNELS, 2);
        t->SetUINT32(MF_MT_AUDIO_SAMPLES_PER_SECOND, 48000);
        t->SetUINT32(MF_MT_AUDIO_BITS_PER_SAMPLE, 32);
        t->SetUINT32(MF_MT_AUDIO_BLOCK_ALIGNMENT, 8);
        t->SetUINT32(MF_MT_AUDIO_AVG_BYTES_PER_SECOND, 384000);
    }
    if (FAILED(hr = m->reader->SetCurrentMediaType(stream, nullptr, t.p)))
        return hw && !bytes ? retry_sw() : bad("no decoder for this codec", FC_UNSUPPORTED);
    if (cpu || sw_retry) few_threads(m->reader.p);
    PROPVARIANT v;
    PropVariantInit(&v);
    if (SUCCEEDED(m->reader->GetPresentationAttribute(MF_SOURCE_READER_MEDIASOURCE, MF_PD_DURATION, &v))) m->info.duration = (int64_t)v.uhVal.QuadPart;
    PropVariantClear(&v);
    if (want == 1) {
        read_format(m);
        m->reader->GetServiceForStream(MF_SOURCE_READER_MEDIASOURCE, SCRUBBING, IID_PPV_ARGS(m->keys.put()));  // not every format has it
    }
    Lock l(g_lock);
    for (uint32_t i = 0; i < 64; i++) if (!g_media[i].m) {
        g_media[i].m = m;
        *out = ((uint64_t)g_media[i].gen << 32) | (i + 1);
        return FC_OK;
    }
    delete m;
    return FC_BUSY;
}

FC_API int32_t fc_media_open(const char* path, size_t len, uint32_t want, uint64_t* out) {
    com_thread();
    *out = 0;
    return open(widen(path, len).c_str(), nullptr, want, out);
}
FC_API int32_t fc_media_open_mp3(const uint8_t* data, size_t len, uint64_t* out) {
    com_thread();
    *out = 0;
    Com<IStream> s;
    *s.put() = SHCreateMemStream(data, (UINT)len);
    if (!s.p) return fail("SHCreateMemStream", E_OUTOFMEMORY);
    Com<IMFByteStream> b;
    HRESULT hr = MFCreateMFByteStreamOnStream(s.p, b.put());
    if (FAILED(hr)) return fail("byte stream", hr);
    Com<IMFAttributes> a;
    if (SUCCEEDED(b.as(a))) a->SetString(MF_BYTESTREAM_CONTENT_TYPE, L"audio/mpeg");
    return open(nullptr, b.p, 2, out);
}

FC_API int32_t fc_media_info(uint64_t h, FcMediaInfo* out) {
    Media* m = find(h);
    if (!m) return FC_BAD_HANDLE;
    *out = m->info;
    return FC_OK;
}
FC_API int32_t fc_media_key_gap(uint64_t h, int64_t time, int64_t* gap) {
    *gap = 0;
    Media* m = find(h);
    if (!m) return FC_BAD_HANDLE;
    if (!m->keys) return FC_OK;
    PROPVARIANT v, before, after;
    PropVariantInit(&v);
    PropVariantInit(&before);
    PropVariantInit(&after);
    v.vt = VT_I8;
    v.hVal.QuadPart = time;
    if (SUCCEEDED(m->keys->GetNearestKeyFrames(&GUID_NULL, &v, &before, &after)) && before.vt == VT_I8) {
        // On a key frame both are that one, which says nothing. After the last there is no other
        int64_t end = after.vt == VT_I8 ? after.hVal.QuadPart : m->info.duration;
        if (end <= before.hVal.QuadPart && time > end + 1000000) end = m->info.duration;  // or the last one twice
        *gap = end > before.hVal.QuadPart ? end - before.hVal.QuadPart : 0;
    }
    PropVariantClear(&before);
    PropVariantClear(&after);
    return FC_OK;
}
FC_API int32_t fc_media_seek(uint64_t h, int64_t time) {
    Media* m = find(h);
    if (!m) return FC_BAD_HANDLE;
    m->rest.clear();
    m->rest_at = 0;
    PROPVARIANT v;
    PropVariantInit(&v);
    v.vt = VT_I8;
    v.hVal.QuadPart = time < 0 ? 0 : time;
    if (m->keys && m->next >= 0 && time >= m->next) {
        // If the key frame to begin from is behind, reading on gets there sooner.
        PROPVARIANT before, after;
        PropVariantInit(&before);
        PropVariantInit(&after);
        bool on = SUCCEEDED(m->keys->GetNearestKeyFrames(&GUID_NULL, &v, &before, &after)) && before.vt == VT_I8 && before.hVal.QuadPart <= m->next;
        PropVariantClear(&before);
        PropVariantClear(&after);
        if (on) return FC_OK;
    }
    m->next = -1;
    HRESULT hr = m->reader->SetCurrentPosition(GUID_NULL, v);
    return FAILED(hr) ? fail("seek", hr) : FC_OK;
}

static HRESULT make_frame(Media* m, PoolFrame& f) {
    D3D11_TEXTURE2D_DESC d{m->tex_w, m->tex_h, 1, 1, DXGI_FORMAT_NV12, {1, 0}, D3D11_USAGE_DEFAULT, D3D11_BIND_SHADER_RESOURCE, 0, 0};
    HRESULT hr = gpu()->CreateTexture2D(&d, nullptr, f.t.put());
    D3D11_SHADER_RESOURCE_VIEW_DESC s{};
    s.ViewDimension = D3D11_SRV_DIMENSION_TEXTURE2D;
    s.Texture2D.MipLevels = 1;
    s.Format = DXGI_FORMAT_R8_UNORM;
    if (SUCCEEDED(hr)) hr = gpu()->CreateShaderResourceView(f.t.p, &s, f.y.put());
    s.Format = DXGI_FORMAT_R8G8_UNORM;
    if (SUCCEEDED(hr)) hr = gpu()->CreateShaderResourceView(f.t.p, &s, f.uv.put());
    if (FAILED(hr)) f = {};
    return hr;
}

static HRESULT copy_frame(Media* m, IMFSample* s, PoolFrame& f) {
    Com<IMFMediaBuffer> b;
    HRESULT hr = s->GetBufferByIndex(0, b.put());
    if (FAILED(hr)) return hr;
    Com<IMFDXGIBuffer> dx;
    if (SUCCEEDED(b.as(dx))) {
        Com<ID3D11Texture2D> src;
        UINT sub = 0;
        if (FAILED(hr = dx->GetResource(__uuidof(ID3D11Texture2D), (void**)src.put()))) return hr;
        dx->GetSubresourceIndex(&sub);
        D3D11_TEXTURE2D_DESC d;
        src->GetDesc(&d);
        // The decoder's surface may be padded further than the media type says.
        D3D11_BOX box{0, 0, 0, d.Width < m->tex_w ? d.Width : m->tex_w, d.Height < m->tex_h ? d.Height : m->tex_h, 1};
        GpuLock g;
        gpu_ctx()->CopySubresourceRegion(f.t.p, 0, 0, 0, 0, src.p, sub, &box);
        m->info.hardware = 1;
        return S_OK;
    }
    Com<IMF2DBuffer> two;
    BYTE* p = nullptr;
    LONG pitch = 0;
    if (FAILED(hr = b.as(two)) || FAILED(hr = two->Lock2D(&p, &pitch))) return hr;
    {
        GpuLock g;
        gpu_ctx()->UpdateSubresource(f.t.p, 0, nullptr, p, pitch, 0);
    }
    two->Unlock2D();
    return S_OK;
}

FC_API int32_t fc_media_read_video(uint64_t h, int64_t min_time, FcFrame* out) {
    com_thread();
    Media* m = find(h);
    if (!m || m->want != 1) return FC_BAD_HANDLE;
    PoolFrame* f = nullptr;
    {
        Lock l(g_lock);
        for (PoolFrame& p : m->pool) if (!p.handle) { f = &p; break; }
    }
    if (!f) return FC_BUSY;
    for (;;) {
        DWORD flags = 0;
        LONGLONG pts = 0, dur = 0;
        Com<IMFSample> s;
        HRESULT hr = m->reader->ReadSample(MF_SOURCE_READER_FIRST_VIDEO_STREAM, 0, nullptr, &flags, &pts, s.put());
        if (FAILED(hr)) return fail("video read", hr);
        if (flags & MF_SOURCE_READERF_ERROR) return fail("video read", E_FAIL);
        if (flags & MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED) {
            read_format(m);
            Lock l(g_lock);
            for (PoolFrame& p : m->pool) if (!p.handle) p = {};
        }
        if (s) {
            if (FAILED(s->GetSampleDuration(&dur)) || dur <= 0)
                dur = m->info.fps_num ? 10000000LL * m->info.fps_den / m->info.fps_num : 333333;
            m->next = pts + dur;
            if (pts + dur > min_time) {
                if (!f->t && FAILED(hr = make_frame(m, *f))) return fail("frame texture", hr);
                if (FAILED(hr = copy_frame(m, s.p, *f))) return fail("frame copy", hr);
                uint64_t t = tex_add(f->t, f->y, f->uv);
                if (!t) return FC_BUSY;
                Lock l(g_lock);
                f->handle = t;
                *out = {t, pts, dur, m->info.w, m->info.h, m->tex_w, m->tex_h};
                return FC_OK;
            }
        }
        if (flags & MF_SOURCE_READERF_ENDOFSTREAM) { m->next = -1; return FC_EOS; }
    }
}

FC_API int32_t fc_frame_release(uint64_t tex) {
    if (!tex_remove(tex)) return FC_BAD_HANDLE;
    Lock l(g_lock);
    for (MediaSlot& s : g_media) if (s.m) for (PoolFrame& f : s.m->pool) if (f.handle == tex) { f.handle = 0; return FC_OK; }
    return FC_OK;
}

FC_API int32_t fc_media_read_audio(uint64_t h, float* out, uint32_t cap, uint32_t* got, int64_t* pts) {
    com_thread();
    *got = 0;
    Media* m = find(h);
    if (!m || m->want != 2) return FC_BAD_HANDLE;
    while (m->rest_at == m->rest.size()) {
        m->rest.clear();
        m->rest_at = 0;
        DWORD flags = 0;
        LONGLONG t = 0;
        Com<IMFSample> s;
        HRESULT hr = m->reader->ReadSample(MF_SOURCE_READER_FIRST_AUDIO_STREAM, 0, nullptr, &flags, &t, s.put());
        if (FAILED(hr)) return fail("audio read", hr);
        if (flags & MF_SOURCE_READERF_ERROR) return fail("audio read", E_FAIL);
        if (s) {
            Com<IMFMediaBuffer> b;
            BYTE* p = nullptr;
            DWORD n = 0;
            if (FAILED(hr = s->ConvertToContiguousBuffer(b.put())) || FAILED(hr = b->Lock(&p, nullptr, &n))) return fail("audio buffer", hr);
            m->rest.resize(n / 8 * 2);
            memcpy(m->rest.data(), p, m->rest.size() * 4);
            b->Unlock();
            m->rest_pts = t;
        } else if (flags & MF_SOURCE_READERF_ENDOFSTREAM) return FC_EOS;
    }
    size_t n = (m->rest.size() - m->rest_at) / 2;
    if (n > cap) n = cap;
    memcpy(out, m->rest.data() + m->rest_at, n * 8);
    *pts = m->rest_pts + (int64_t)(m->rest_at / 2) * 10000000 / 48000;
    m->rest_at += n * 2;
    *got = (uint32_t)n;
    return FC_OK;
}

FC_API int32_t fc_media_close(uint64_t h) {
    Media* m = nullptr;
    {
        Lock l(g_lock);
        uint32_t i = (uint32_t)h - 1;
        if (i < 64 && g_media[i].gen == (uint32_t)(h >> 32)) { m = g_media[i].m; g_media[i].m = nullptr; g_media[i].gen++; }
    }
    if (!m) return FC_BAD_HANDLE;
    delete m;  // its frames live on in the texture table until they are released
    return FC_OK;
}

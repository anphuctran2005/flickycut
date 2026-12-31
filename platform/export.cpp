#include "internal.h"
#include <codecapi.h>
#include <mfapi.h>
#include <mferror.h>
#include <mfidl.h>
#include <mfreadwrite.h>
#include <mftransform.h>
#include <vector>

static Com<IMFSinkWriter> g_writer;
static Com<IMFVideoSampleAllocatorEx> g_pool;  // its size bounds the frames waiting for the encoder
static DWORD g_video, g_audio;
static bool g_has_video, g_has_audio;
static const GUID NO_RATE = {0x2c0afa19, 0x7a97, 0x4d5a, {0x9e, 0xe8, 0x16, 0xd4, 0xfc, 0x51, 0x8d, 0x8c}};  // MF_XVP_DISABLE_FRC
// Local definitions avoid missing declarations/symbols in older mingw-w64 headers/mfuuid.
static const GUID HEVC_FMT = {0x43564548, 0x0000, 0x0010, {0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71}};       // MFVideoFormat_HEVC
static const GUID MP3_FMT = {0x00000055, 0x0000, 0x0010, {0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71}};        // MFAudioFormat_MP3
static const GUID MP3_CONTAINER = {0xe438b912, 0x83f1, 0x4de6, {0x9e, 0x3a, 0x9f, 0xfb, 0xc6, 0xdd, 0x24, 0xd1}};  // MFTranscodeContainerType_MP3
static const UINT32 HEVC_PROFILE_MAIN = 1;  // eAVEncH265VProfile_Main_420_8
static const UINT32 H264_LEVEL_5_1 = 51;    // eAVEncH264VLevel5_1
static uint32_t g_w, g_h;

struct RtvCache {
    ID3D11Texture2D* tex = nullptr;
    UINT sub = 0;
    Com<ID3D11RenderTargetView> rtv;
};
static const size_t RTV_CACHE_CAP = 16;
static RtvCache g_rtvs[RTV_CACHE_CAP];
static size_t g_rtv_next = 0;

static void clear_rtvs() {
    for (RtvCache& c : g_rtvs) {
        c.rtv.reset();
        c.tex = nullptr;
        c.sub = 0;
    }
    g_rtv_next = 0;
}

static HRESULT get_rtv(ID3D11Texture2D* t, UINT sub, Com<ID3D11RenderTargetView>& out) {
    for (RtvCache& c : g_rtvs) {
        if (c.rtv && c.tex == t && c.sub == sub) {
            out = c.rtv;
            return S_OK;
        }
    }
    D3D11_TEXTURE2D_DESC d;
    t->GetDesc(&d);
    D3D11_RENDER_TARGET_VIEW_DESC v{};
    v.Format = d.Format;
    v.ViewDimension = D3D11_RTV_DIMENSION_TEXTURE2DARRAY;
    v.Texture2DArray.FirstArraySlice = sub;
    v.Texture2DArray.ArraySize = 1;
    HRESULT hr = gpu()->CreateRenderTargetView(t, &v, out.put());
    if (FAILED(hr)) return hr;
    RtvCache* slot = nullptr;
    for (RtvCache& c : g_rtvs) {
        if (!c.rtv) { slot = &c; break; }
    }
    if (!slot) {
        slot = &g_rtvs[g_rtv_next];
        g_rtv_next = (g_rtv_next + 1) % RTV_CACHE_CAP;
    }
    slot->tex = t;
    slot->sub = sub;
    slot->rtv = out;
    return S_OK;
}

// Windows gives a program whose window isn't in front the slow cores of a processor that has two kinds, and an export is
// what one leaves alone to do something else.
static void full_speed(bool on) {
    PROCESS_POWER_THROTTLING_STATE s{PROCESS_POWER_THROTTLING_CURRENT_VERSION, on ? (ULONG)PROCESS_POWER_THROTTLING_EXECUTION_SPEED : 0, 0};
    SetProcessInformation(GetCurrentProcess(), ProcessPowerThrottling, &s, sizeof s);
}
static HRESULT video_type(const GUID& format, uint32_t w, uint32_t h, uint32_t fps, Com<IMFMediaType>& t) {
    HRESULT hr = MFCreateMediaType(t.put());
    if (FAILED(hr)) return hr;
    t->SetGUID(MF_MT_MAJOR_TYPE, MFMediaType_Video);
    t->SetGUID(MF_MT_SUBTYPE, format);
    t->SetUINT32(MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive);
    MFSetAttributeSize(t.p, MF_MT_FRAME_SIZE, w, h);
    MFSetAttributeRatio(t.p, MF_MT_FRAME_RATE, fps, 1);
    return MFSetAttributeRatio(t.p, MF_MT_PIXEL_ASPECT_RATIO, 1, 1);
}
static HRESULT audio_type(const GUID& format, uint32_t rate, Com<IMFMediaType>& t) {
    HRESULT hr = MFCreateMediaType(t.put());
    if (FAILED(hr)) return hr;
    t->SetGUID(MF_MT_MAJOR_TYPE, MFMediaType_Audio);
    t->SetGUID(MF_MT_SUBTYPE, format);
    t->SetUINT32(MF_MT_AUDIO_NUM_CHANNELS, 2);
    t->SetUINT32(MF_MT_AUDIO_SAMPLES_PER_SECOND, 48000);
    t->SetUINT32(MF_MT_AUDIO_BITS_PER_SAMPLE, 16);
    t->SetUINT32(MF_MT_AUDIO_BLOCK_ALIGNMENT, format == MFAudioFormat_PCM ? 4 : 1);
    return t->SetUINT32(MF_MT_AUDIO_AVG_BYTES_PER_SECOND, rate);
}
static bool has_mft(const GUID& cat, const GUID& major, const GUID& subtype, UINT32 flags) {
    MFT_REGISTER_TYPE_INFO out_type{major, subtype};
    IMFActivate** acts = nullptr;
    UINT32 count = 0;
    HRESULT hr = MFTEnumEx(cat, flags, nullptr, &out_type, &acts, &count);
    if (SUCCEEDED(hr) && acts) {
        for (UINT32 i = 0; i < count; i++) {
            if (acts[i]) acts[i]->Release();
        }
        CoTaskMemFree(acts);
        return count > 0;
    }
    return false;
}
static HRESULT begin(const wchar_t* path, const FcExportSpec& spec, const char** step) {
    Com<IMFAttributes> at, sa;
    Com<IMFMediaType> vo, vi, ao, ai;
    HRESULT hr;
    bool is_video = spec.format == FC_EXPORT_MP4;
    bool is_mp3 = spec.format == FC_EXPORT_MP3;
    bool want_audio = !spec.keys;
    uint32_t audio_bps = spec.audio_bitrate ? spec.audio_bitrate : 192000u;
    uint32_t audio_bytes_per_sec = audio_bps / 8;

    *step = "cannot write there";
    if (FAILED(hr = MFCreateAttributes(at.put(), is_video ? 4 : 2))) return hr;
    if (is_video) {
        at->SetUnknown(MF_SINK_WRITER_D3D_MANAGER, media_manager());
        at->SetUINT32(MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, TRUE);
    }
    at->SetGUID(MF_TRANSCODE_CONTAINERTYPE, is_mp3 ? MP3_CONTAINER : MFTranscodeContainerType_MPEG4);
    if (FAILED(hr = MFCreateSinkWriterFromURL(path, nullptr, at.p, g_writer.put()))) return hr;

    if (is_video) {
        bool hevc = spec.codec == FC_CODEC_HEVC;
        *step = hevc ? "HEVC encoder" : "H.264 encoder";
        if (FAILED(hr = video_type(hevc ? HEVC_FMT : MFVideoFormat_H264, spec.w, spec.h, spec.fps, vo))) return hr;
        vo->SetUINT32(MF_MT_AVG_BITRATE, spec.bitrate);
        if (hevc) {
            vo->SetUINT32(MF_MT_MPEG2_PROFILE, HEVC_PROFILE_MAIN);
        } else {
            vo->SetUINT32(MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_High);
            if (spec.w > 1920 || spec.h > 1080) vo->SetUINT32(MF_MT_MPEG2_LEVEL, H264_LEVEL_5_1);
        }
        vo->SetUINT32(MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235);
        vo->SetUINT32(MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709);
        vo->SetUINT32(MF_MT_VIDEO_PRIMARIES, MFVideoPrimaries_BT709);
        vo->SetUINT32(MF_MT_TRANSFER_FUNCTION, MFVideoTransFunc_709);
        if (spec.keys) vo->SetUINT32(MF_MT_MAX_KEYFRAME_SPACING, spec.keys);
        if (FAILED(hr = g_writer->AddStream(vo.p, &g_video))) return hr;
        if (FAILED(hr = video_type(MFVideoFormat_ARGB32, spec.w, spec.h, spec.fps, vi))) return hr;
        vi->SetUINT32(MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_0_255);
        Com<IMFAttributes> how;
        if (spec.keys) {
            if (FAILED(hr = MFCreateAttributes(how.put(), 2))) return hr;
            how->SetUINT32(CODECAPI_AVEncMPVGOPSize, spec.keys);
            how->SetUINT32(CODECAPI_AVEncMPVDefaultBPictureCount, 0);
        }
        if (FAILED(hr = g_writer->SetInputMediaType(g_video, vi.p, how.p))) return hr;
        // What turns the colors into the encoder's would also leave out and double frames until they come evenly.
        Com<IMFSinkWriterEx> ex;
        if (spec.keys && SUCCEEDED(g_writer.as(ex))) for (DWORD i = 0; i < 4; i++) {
            GUID kind;
            Com<IMFTransform> t;
            Com<IMFAttributes> a;
            if (FAILED(ex->GetTransformForStream(g_video, i, &kind, t.put()))) break;
            if (kind == MFT_CATEGORY_VIDEO_PROCESSOR && SUCCEEDED(t->GetAttributes(a.put()))) a->SetUINT32(NO_RATE, TRUE);
        }
        g_has_video = true;
    }

    if (want_audio) {
        *step = is_mp3 ? "MP3 encoder" : "AAC encoder";
        if (FAILED(hr = audio_type(is_mp3 ? MP3_FMT : MFAudioFormat_AAC, audio_bytes_per_sec, ao)) ||
            FAILED(hr = g_writer->AddStream(ao.p, &g_audio))) return hr;
        if (FAILED(hr = audio_type(MFAudioFormat_PCM, 192000, ai)) ||
            FAILED(hr = g_writer->SetInputMediaType(g_audio, ai.p, nullptr))) return hr;
        g_has_audio = true;
    }

    if (is_video) {
        *step = "frames for the encoder";
        if (FAILED(hr = MFCreateVideoSampleAllocatorEx(__uuidof(IMFVideoSampleAllocatorEx), (void**)g_pool.put()))) return hr;
        if (FAILED(hr = g_pool->SetDirectXManager(media_manager())) || FAILED(hr = MFCreateAttributes(sa.put(), 2))) return hr;
        sa->SetUINT32(MF_SA_D3D11_BINDFLAGS, D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE);
        sa->SetUINT32(MF_SA_D3D11_USAGE, D3D11_USAGE_DEFAULT);
        if (FAILED(hr = g_pool->InitializeSampleAllocatorEx(2, 8, sa.p, vi.p))) return hr;
    }

    *step = "start";
    return g_writer->BeginWriting();
}

FC_API int32_t fc_export_caps(uint32_t* caps) {
    if (!caps) return fail("export caps", E_POINTER);
    com_thread();
    uint32_t out = 0;
    const UINT32 sw_flags = MFT_ENUM_FLAG_SYNCMFT | MFT_ENUM_FLAG_ASYNCMFT | MFT_ENUM_FLAG_LOCALMFT;
    if (has_mft(MFT_CATEGORY_VIDEO_ENCODER, MFMediaType_Video, HEVC_FMT, MFT_ENUM_FLAG_HARDWARE))
        out |= FC_CAP_HEVC_HW;
    if (has_mft(MFT_CATEGORY_VIDEO_ENCODER, MFMediaType_Video, HEVC_FMT, sw_flags))
        out |= FC_CAP_HEVC_SW;
    if (has_mft(MFT_CATEGORY_AUDIO_ENCODER, MFMediaType_Audio, MP3_FMT, sw_flags | MFT_ENUM_FLAG_SORTANDFILTER))
        out |= FC_CAP_MP3_ENC;
    *caps = out;
    return FC_OK;
}

FC_API int32_t fc_export_begin_ex(const char* path, size_t len, const FcExportSpec* spec, uint32_t* hardware) {
    if (!path || !len || !spec) return fail("export spec", E_INVALIDARG);
    if (hardware) *hardware = 0;
    if (spec->format != FC_EXPORT_MP4 && spec->format != FC_EXPORT_M4A && spec->format != FC_EXPORT_MP3)
        return fail("export format", E_NOTIMPL, FC_UNSUPPORTED);
    if (spec->format == FC_EXPORT_MP4) {
        if (!spec->w || !spec->h || !spec->fps) return fail("export size", E_INVALIDARG);
        if (spec->codec != FC_CODEC_H264 && spec->codec != FC_CODEC_HEVC)
            return fail("export codec", E_INVALIDARG, FC_UNSUPPORTED);
    }
    com_thread();
    fc_export_abort();
    const char* step = "";
    g_w = spec->format == FC_EXPORT_MP4 ? spec->w : 0;
    g_h = spec->format == FC_EXPORT_MP4 ? spec->h : 0;
    HRESULT hr = begin(widen(path, len).c_str(), *spec, &step);
    if (FAILED(hr)) { fc_export_abort(); return fail(step, hr); }
    if (!spec->keys) full_speed(true);
    if (g_has_video && hardware) {
        Com<IMFSinkWriterEx> ex;
        if (SUCCEEDED(g_writer.as(ex))) for (DWORD i = 0; i < 4; i++) {
            GUID kind;
            Com<IMFTransform> t;
            if (FAILED(ex->GetTransformForStream(g_video, i, &kind, t.put()))) break;
            Com<IMFAttributes> a;
            UINT32 n = 0;
            if (kind == MFT_CATEGORY_VIDEO_ENCODER && SUCCEEDED(t->GetAttributes(a.put())))
                *hardware = SUCCEEDED(a->GetStringLength(MFT_ENUM_HARDWARE_URL_Attribute, &n)) ? 1 : 0;
        }
    }
    return FC_OK;
}

FC_API int32_t fc_light_begin(const char* path, size_t len, uint32_t w, uint32_t h, uint32_t fps, uint32_t bitrate, uint32_t keys) {
    FcExportSpec spec{w, h, fps, bitrate, FC_CODEC_H264, FC_EXPORT_MP4, 0, keys ? keys : 1};
    return fc_export_begin_ex(path, len, &spec, nullptr);
}
FC_API int32_t fc_export_begin(const char* path, size_t len, uint32_t w, uint32_t h, uint32_t fps, uint32_t bitrate, uint32_t* hardware) {
    FcExportSpec spec{w, h, fps, bitrate, FC_CODEC_H264, FC_EXPORT_MP4, 0, 0};
    return fc_export_begin_ex(path, len, &spec, hardware);
}

FC_API int32_t fc_export_video(const FcQuad* q, size_t n, int64_t time, int64_t duration) {
    if (!g_writer || !g_has_video || !g_pool) return FC_BAD_HANDLE;
    Com<IMFSample> s;
    HRESULT hr;
    for (int i = 0; (hr = g_pool->AllocateSample(s.put())) == MF_E_SAMPLEALLOCATOR_EMPTY && i < 10000; i++) Sleep(1);
    if (FAILED(hr)) return fail("encoder frame", hr);
    Com<IMFMediaBuffer> b;
    Com<IMFDXGIBuffer> dx;
    Com<IMF2DBuffer> two;
    Com<ID3D11Texture2D> t;
    Com<ID3D11RenderTargetView> r;
    UINT sub = 0;
    if (FAILED(hr = s->GetBufferByIndex(0, b.put())) || FAILED(hr = b.as(dx)) ||
        FAILED(hr = dx->GetResource(__uuidof(ID3D11Texture2D), (void**)t.put()))) return fail("encoder frame", hr);
    dx->GetSubresourceIndex(&sub);
    if (FAILED(hr = get_rtv(t.p, sub, r))) return fail("encoder target", hr);
    { GpuLock g; hr = draw_quads(r.p, g_w, g_h, q, n, 0xff000000); }
    if (FAILED(hr)) return fail("draw", hr);
    DWORD size = 0;
    if (SUCCEEDED(b.as(two)) && SUCCEEDED(two->GetContiguousLength(&size))) b->SetCurrentLength(size);
    s->SetSampleTime(time);
    s->SetSampleDuration(duration);
    hr = g_writer->WriteSample(g_video, s.p);
    return FAILED(hr) ? fail("video write", hr) : FC_OK;
}

FC_API int32_t fc_export_audio(const float* data, uint32_t frames, int64_t time) {
    if (!g_writer || !g_has_audio) return FC_BAD_HANDLE;
    Com<IMFMediaBuffer> b;
    Com<IMFSample> s;
    BYTE* p = nullptr;
    HRESULT hr = MFCreateMemoryBuffer(frames * 4, b.put());
    if (FAILED(hr) || FAILED(hr = b->Lock(&p, nullptr, nullptr))) return fail("audio buffer", hr);
    for (uint32_t i = 0; i < frames * 2; i++) {
        float x = data[i] < -1 ? -1 : data[i] > 1 ? 1 : data[i];
        ((int16_t*)p)[i] = (int16_t)(x * 32767.0f);
    }
    b->Unlock();
    b->SetCurrentLength(frames * 4);
    if (FAILED(hr = MFCreateSample(s.put()))) return fail("audio sample", hr);
    s->AddBuffer(b.p);
    s->SetSampleTime(time);
    s->SetSampleDuration((int64_t)frames * 10000000 / 48000);
    hr = g_writer->WriteSample(g_audio, s.p);
    return FAILED(hr) ? fail("audio write", hr) : FC_OK;
}

FC_API int32_t fc_export_finish() {
    if (!g_writer) return FC_BAD_HANDLE;
    HRESULT hr = g_writer->Finalize();
    fc_export_abort();
    return FAILED(hr) ? fail("finish", hr) : FC_OK;
}
FC_API void fc_export_abort() {
    if (g_writer) full_speed(false);
    g_has_video = false;
    g_has_audio = false;
    g_w = 0;
    g_h = 0;
    clear_rtvs();
    g_writer.reset();
    if (g_pool) g_pool->UninitializeSampleAllocator();
    g_pool.reset();
}

// Pictures from files, by Windows' own decoders. Their DLL is loaded with the first picture, and not before.
#include <initguid.h>
#include "internal.h"
#include <wincodec.h>
#include <vector>

// How to turn a picture that a camera wrote on its side. WIC mirrors first, and then turns.
static WICBitmapTransformOptions turned(IWICBitmapFrameDecode* frame) {
    static const int HOW[9] = {0, 0, WICBitmapTransformFlipHorizontal, WICBitmapTransformRotate180, WICBitmapTransformFlipVertical,
        WICBitmapTransformRotate270 | WICBitmapTransformFlipHorizontal, WICBitmapTransformRotate90,
        WICBitmapTransformRotate90 | WICBitmapTransformFlipHorizontal, WICBitmapTransformRotate270};
    Com<IWICMetadataQueryReader> meta;
    PROPVARIANT v;
    PropVariantInit(&v);
    int how = 0;
    if (SUCCEEDED(frame->GetMetadataQueryReader(meta.put())) && SUCCEEDED(meta->GetMetadataByName(L"System.Photo.Orientation", &v)) &&
        v.vt == VT_UI2 && v.uiVal <= 8) how = HOW[v.uiVal];
    PropVariantClear(&v);
    return (WICBitmapTransformOptions)how;
}

FC_API int32_t fc_picture_open(const char* path, size_t len, uint32_t most, FcFrame* out) {
    com_thread();
    *out = {};
    if (!most || most > 4096) return FC_FAIL;
    Com<IWICImagingFactory> f;
    Com<IWICBitmapDecoder> file;
    Com<IWICBitmapFrameDecode> frame;
    UINT w = 0, h = 0;
    HRESULT hr = CoCreateInstance(CLSID_WICImagingFactory, nullptr, CLSCTX_INPROC_SERVER, IID_PPV_ARGS(f.put()));
    if (FAILED(hr)) return fail("WIC", hr);
    if (FAILED(hr = f->CreateDecoderFromFilename(widen(path, len).c_str(), nullptr, GENERIC_READ, WICDecodeMetadataCacheOnDemand, file.put())) ||
        FAILED(hr = file->GetFrame(0, frame.put())) || FAILED(hr = frame->GetSize(&w, &h))) return fail("not a picture", hr, FC_UNSUPPORTED);
    if (!w || !h) return FC_UNSUPPORTED;
    WICBitmapTransformOptions how = turned(frame.p);

    const UINT side = w > h ? w : h;
    UINT tw = w, th = h;
    if (side > most) {
        tw = (UINT)(((uint64_t)w * most + side / 2) / side); th = (UINT)(((uint64_t)h * most + side / 2) / side);
        if (!tw) tw = 1;
        if (!th) th = 1;
    }
    Com<IWICBitmapSource> s;
    s.p = frame.p; s.p->AddRef();
    WICPixelFormatGUID format{};
    frame->GetPixelFormat(&format);
    auto shrink = [&]() {
        if (tw == w && th == h) return S_OK;
        Com<IWICBitmapScaler> x;
        HRESULT hr = f->CreateBitmapScaler(x.put());
        if (SUCCEEDED(hr)) hr = x->Initialize(s.p, tw, th, WICBitmapInterpolationModeFant);
        if (SUCCEEDED(hr)) { s.reset(); s.p = x.p; x.p = nullptr; }
        return hr;
    };
    auto convert = [&]() {
        Com<IWICFormatConverter> x;
        HRESULT hr = f->CreateFormatConverter(x.put());
        if (SUCCEEDED(hr)) hr = x->Initialize(s.p, GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, nullptr, 0, WICBitmapPaletteTypeCustom);
        if (SUCCEEDED(hr)) { s.reset(); s.p = x.p; x.p = nullptr; }
        return hr;
    };
    // A JPEG's decoder can leave out what won't be seen if it is asked for less at once. What is transparent must be
    // premultiplied before it is made smaller, or its hidden colors would show at the edges.
    if (format == GUID_WICPixelFormat24bppBGR) { if (SUCCEEDED(hr = shrink())) hr = convert(); }
    else if (SUCCEEDED(hr = convert())) hr = shrink();
    if (FAILED(hr)) return fail("picture", hr);
    if (how) {
        Com<IWICBitmap> whole;
        Com<IWICBitmapFlipRotator> x;
        if (FAILED(hr = f->CreateBitmapFromSource(s.p, WICBitmapCacheOnLoad, whole.put())) || FAILED(hr = f->CreateBitmapFlipRotator(x.put())) ||
            FAILED(hr = x->Initialize(whole.p, how))) return fail("picture", hr);
        s.reset(); s.p = x.p; x.p = nullptr;
        if (how & WICBitmapTransformRotate90) { std::swap(w, h); std::swap(tw, th); }  // 270 has that bit too
    }
    std::vector<uint8_t> data((size_t)tw * th * 4);
    if (FAILED(hr = s->CopyPixels(nullptr, tw * 4, (UINT)data.size(), data.data()))) return fail("picture", hr, FC_UNSUPPORTED);

    // With smaller versions of itself, so that it stays smooth in a small preview.
    D3D11_TEXTURE2D_DESC d{tw, th, 0, 1, DXGI_FORMAT_B8G8R8A8_UNORM, {1, 0}, D3D11_USAGE_DEFAULT,
        D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE, 0, D3D11_RESOURCE_MISC_GENERATE_MIPS};
    Com<ID3D11Texture2D> t;
    Com<ID3D11ShaderResourceView> v;
    if (FAILED(hr = gpu()->CreateTexture2D(&d, nullptr, t.put())) || FAILED(hr = gpu()->CreateShaderResourceView(t.p, nullptr, v.put()))) return fail("picture texture", hr);
    { GpuLock g; gpu_ctx()->UpdateSubresource(t.p, 0, nullptr, data.data(), tw * 4, 0); gpu_ctx()->GenerateMips(v.p); }
    out->tex = tex_add(t, v, {});
    if (!out->tex) return FC_BUSY;
    out->w = w; out->h = h; out->tex_w = tw; out->tex_h = th;
    return FC_OK;
}

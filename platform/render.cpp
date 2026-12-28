#include <initguid.h>
#include "internal.h"
#include <d2d1.h>
#include <d3dcompiler.h>
#include <dwrite.h>
#include <psapi.h>
#include <math.h>
#include <vector>

// PROCESS_MEMORY_COUNTERS_EX2, which mingw-w64's headers lack.
struct Counters2 { PROCESS_MEMORY_COUNTERS_EX ex; SIZE_T private_ws; ULONG64 shared_commit; };

static Com<ID3D11Device> g_dev;
static Com<ID3D11DeviceContext> g_ctx;
static Com<ID3D11Multithread> g_mt;
static Com<IDXGIAdapter1> g_adapter;
static Com<IDXGISwapChain1> g_swap;
static HANDLE g_ready;  // signalled when the display can take another frame
static Com<ID3D11RenderTargetView> g_rtv;
static Com<ID3D11VertexShader> g_vs;
static Com<ID3D11PixelShader> g_ps;
static Com<ID3D11InputLayout> g_layout;
static Com<ID3D11Buffer> g_inst, g_cb;
static Com<ID3D11BlendState> g_blend;
static Com<ID3D11SamplerState> g_samp;
static Com<ID3D11RasterizerState> g_rast;
static Com<ID2D1Factory> g_d2d;
static Com<IDWriteFactory> g_dw;
static uint32_t g_w, g_h;
bool g_test_lost;
static const uint32_t MAX_QUADS = 8192;

struct Slot { uint32_t gen = 1; bool used = false; Com<ID3D11Texture2D> t; Com<ID3D11ShaderResourceView> a, b; };
static const uint32_t SLOTS = 2048;
static Slot g_slots[SLOTS];
static SRWLOCK g_slot_lock = SRWLOCK_INIT;

GpuLock::GpuLock() { g_mt->Enter(); }
GpuLock::~GpuLock() { g_mt->Leave(); }
ID3D11Device* gpu() { return g_dev.p; }
ID3D11DeviceContext* gpu_ctx() { return g_ctx.p; }

uint64_t tex_add(Com<ID3D11Texture2D> t, Com<ID3D11ShaderResourceView> a, Com<ID3D11ShaderResourceView> b) {
    Lock l(g_slot_lock);
    for (uint32_t i = 0; i < SLOTS; i++) {
        Slot& s = g_slots[i];
        if (s.used) continue;
        s.used = true;
        s.t = std::move(t); s.a = std::move(a); s.b = std::move(b);
        return ((uint64_t)s.gen << 32) | (i + 1);
    }
    return 0;
}
static Slot* find(uint64_t h) {
    uint32_t i = (uint32_t)h - 1;
    return i < SLOTS && g_slots[i].used && g_slots[i].gen == (uint32_t)(h >> 32) ? &g_slots[i] : nullptr;
}
bool tex_remove(uint64_t h) {
    // Let go of after the lock: that takes D3D's own, and drawing takes this one while it holds D3D's.
    Com<ID3D11Texture2D> t;
    Com<ID3D11ShaderResourceView> a, b;
    Lock l(g_slot_lock);
    Slot* s = find(h);
    if (!s) return false;
    s->used = false; s->gen++;
    t = std::move(s->t); a = std::move(s->a); b = std::move(s->b);
    return true;
}
FC_API int32_t fc_texture_free(uint64_t h) { return tex_remove(h) ? FC_OK : FC_BAD_HANDLE; }
FC_API int32_t fc_texture_again(uint64_t h, uint64_t* again) {
    *again = 0;
    Com<ID3D11Texture2D> t;
    Com<ID3D11ShaderResourceView> a, b;
    { Lock l(g_slot_lock); if (Slot* s = find(h)) { t = s->t; a = s->a; b = s->b; } }
    if (!t) return FC_BAD_HANDLE;
    *again = tex_add(t, a, b);
    return *again ? FC_OK : FC_BUSY;
}

static const char SHADER[] = R"(
cbuffer C : register(b0) { float2 screen; float2 pad; };
struct I { float4 r : R; float4 uv : U; float4 col : C; float rad : D; uint kind : K; uint turns : T; float4 look : L; float angle : A; float4 blur : B; float ba : BA; uint id : SV_VertexID; };
struct O { float4 p : SV_Position; float2 uv : U; float2 q : Q; nointerpolation float2 half_ : H;
           nointerpolation float4 col : C; nointerpolation float rad : D; nointerpolation uint kind : K; nointerpolation float4 look : L; nointerpolation float soft : S; nointerpolation float4 rim : M;
           nointerpolation float4 r : R; nointerpolation float4 uv_ : UV; nointerpolation uint turns : T; nointerpolation float angle : A; nointerpolation float4 blur : B; nointerpolation float ba : BA; nointerpolation float travel : V; };
O vs(I i) {
    float2 c = float2(i.id & 1, i.id >> 1);
    O o;
    o.travel = length(i.blur.xy) + 0.5 * length(i.blur.zw) + abs(i.ba) * 0.5 * length(i.r.zw);
    float2 p = i.r.xy + c * i.r.zw;
    o.soft = i.angle != 0 || (i.kind & 16);
    if (o.travel >= 0.25) {
        // Cover the whole path across the shutter, plus a pixel for the soft edge.
        float2 mid = i.r.xy + i.r.zw * 0.5;
        float2 c0 = mid - i.blur.xy * 0.5, c1 = mid + i.blur.xy * 0.5;
        float2 h0 = max(i.r.zw - i.blur.zw * 0.5, 0) * 0.5 + 1, h1 = max(i.r.zw + i.blur.zw * 0.5, 0) * 0.5 + 1;
        float s0, k0, s1, k1;
        sincos(i.angle - i.ba * 0.5, s0, k0);
        sincos(i.angle + i.ba * 0.5, s1, k1);
        float2 e0 = abs(i.ba) > 0.01 ? length(h0).xx : float2(abs(k0) * h0.x + abs(s0) * h0.y, abs(s0) * h0.x + abs(k0) * h0.y);
        float2 e1 = abs(i.ba) > 0.01 ? length(h1).xx : float2(abs(k1) * h1.x + abs(s1) * h1.y, abs(s1) * h1.x + abs(k1) * h1.y);
        p = lerp(min(c0 - e0, c1 - e1), max(c0 + e0, c1 + e1), c);
    } else if (o.soft) {
        float2 e = (c - 0.5) * (i.r.zw + 2);  // a pixel more on each side, where the edge fades out
        c = e / i.r.zw + 0.5;
        float s, k;
        sincos(i.angle, s, k);
        p = i.r.xy + i.r.zw / 2 + float2(e.x * k - e.y * s, e.x * s + e.y * k);
    }
    o.p = float4(p.x / screen.x * 2 - 1, 1 - p.y / screen.y * 2, 0, 1);
    float2 t = c;
    if (i.turns == 1) t = float2(c.y, 1 - c.x);
    if (i.turns == 2) t = 1 - c;
    if (i.turns == 3) t = float2(1 - c.y, c.x);
    o.uv = i.uv.xy + t * i.uv.zw;
    o.rim = float4(min(i.uv.xy, i.uv.xy + i.uv.zw), max(i.uv.xy, i.uv.xy + i.uv.zw));
    o.half_ = i.r.zw / 2;
    o.q = (c - 0.5) * i.r.zw;
    o.col = i.col; o.rad = i.rad; o.kind = i.kind; o.look = i.look;
    o.r = i.r; o.uv_ = i.uv; o.turns = i.turns; o.angle = i.angle; o.blur = i.blur; o.ba = i.ba;
    return o;
}
Texture2D a : register(t0); Texture2D b : register(t1); SamplerState s : register(s0);
float4 ps(O i) : SV_Target {
    uint kind = i.kind & 7;
    if (i.travel >= 0.25) {
        int n = clamp((int)ceil(i.travel * 1.25), 4, 48);
        float2 mid = i.r.xy + i.r.zw * 0.5;
        float2 e = 0;
        if (kind == 2 || kind == 3) { a.GetDimensions(e.x, e.y); e = 0.5 / e; }
        float4 acc = 0;
        [loop]
        for (int k = 0; k < n; k++) {
            float u = ((float)k + 0.5) / (float)n - 0.5;
            float2 cs = mid + u * i.blur.xy;
            float2 wh = max(i.r.zw + u * i.blur.zw, 0.001);
            float2 hs = wh * 0.5;
            float sn, cn;
            sincos(i.angle + u * i.ba, sn, cn);
            float2 dp = i.p.xy - cs;
            float2 qs = float2(dp.x * cn + dp.y * sn, -dp.x * sn + dp.y * cn);
            float2 ed = abs(qs) - hs + i.rad;
            float cov = saturate(0.5 - (length(max(ed, 0)) + min(max(ed.x, ed.y), 0) - i.rad));
            if (cov <= 0) continue;
            float2 tc = qs / wh + 0.5;
            float2 t = tc;
            if (i.turns == 1) t = float2(tc.y, 1 - tc.x);
            if (i.turns == 2) t = 1 - tc;
            if (i.turns == 3) t = float2(1 - tc.y, tc.x);
            float2 uv = i.uv_.xy + t * i.uv_.zw;
            float4 c = i.col;
            if (kind == 1) c.a *= a.SampleLevel(s, uv, 0).a;
            if (kind == 4) c.rgb = a.SampleLevel(s, uv, 0).rgb;
            if (kind == 5) {
                float4 tx = a.SampleLevel(s, uv, 0);
                c.rgb = tx.rgb / max(tx.a, 0.001);
                c.a *= tx.a;
            }
            if (kind == 2 || kind == 3) {
                float y = 1.164384 * (a.SampleLevel(s, clamp(uv, i.rim.xy + e, i.rim.zw - e), 0).r - 0.062745);
                float2 q = b.SampleLevel(s, clamp(uv, i.rim.xy + 2 * e, i.rim.zw - 2 * e), 0).rg - 0.501961;
                c.rgb = kind == 2 ? float3(y + 1.792741 * q.y, y - 0.213249 * q.x - 0.532909 * q.y, y + 2.112402 * q.x)
                                  : float3(y + 1.596027 * q.y, y - 0.391762 * q.x - 0.812968 * q.y, y + 2.017232 * q.x);
            }
            if (kind >= 2 && any(i.look)) {
                c.rgb = saturate(c.rgb * float3(1 + 0.25 * i.look.w, 1, 1 - 0.25 * i.look.w));
                c.rgb = pow(c.rgb, exp2(-i.look.x));
                c.rgb = saturate((c.rgb - 0.5) * (1 + 0.75 * i.look.y) + 0.5);
                c.rgb = lerp(dot(c.rgb, float3(0.2126, 0.7152, 0.0722)).xxx, c.rgb, 1 + i.look.z);
            }
            c.a *= cov;
            acc += float4(saturate(c.rgb) * c.a, c.a);
        }
        acc /= (float)n;
        return float4(acc.rgb, i.kind & 8 ? 0 : acc.a);
    }
    float2 d = abs(i.q) - i.half_ + i.rad;
    float cover = i.rad > 0 || i.soft ? saturate(0.5 - (length(max(d, 0)) + min(max(d.x, d.y), 0) - i.rad)) : 1;
    float4 c = i.col;
    if (kind == 1) c.a *= a.Sample(s, i.uv).a;
    if (kind == 4) c.rgb = a.Sample(s, i.uv).rgb;
    if (kind == 5) {
        float4 t = a.Sample(s, i.uv);
        c.rgb = t.rgb / max(t.a, 0.001);
        c.a *= t.a;
    }
    if (kind == 2 || kind == 3) {
        // A decoder's surface is larger than the picture, and what lies in the rest must not show at the edges.
        float2 e;
        a.GetDimensions(e.x, e.y);
        e = 0.5 / e;
        float y = 1.164384 * (a.Sample(s, clamp(i.uv, i.rim.xy + e, i.rim.zw - e)).r - 0.062745);
        float2 q = b.Sample(s, clamp(i.uv, i.rim.xy + 2 * e, i.rim.zw - 2 * e)).rg - 0.501961;
        c.rgb = kind == 2 ? float3(y + 1.792741 * q.y, y - 0.213249 * q.x - 0.532909 * q.y, y + 2.112402 * q.x)
                            : float3(y + 1.596027 * q.y, y - 0.391762 * q.x - 0.812968 * q.y, y + 2.017232 * q.x);
    }
    if (kind >= 2 && any(i.look)) {
        c.rgb = saturate(c.rgb * float3(1 + 0.25 * i.look.w, 1, 1 - 0.25 * i.look.w));
        c.rgb = pow(c.rgb, exp2(-i.look.x));
        c.rgb = saturate((c.rgb - 0.5) * (1 + 0.75 * i.look.y) + 0.5);
        c.rgb = lerp(dot(c.rgb, float3(0.2126, 0.7152, 0.0722)).xxx, c.rgb, 1 + i.look.z);
    }
    c.a *= cover;
    return float4(saturate(c.rgb) * c.a, i.kind & 8 ? 0 : c.a);
})";

static int32_t make_shaders() {
    HMODULE lib = LoadLibraryExW(L"d3dcompiler_47.dll", nullptr, LOAD_LIBRARY_SEARCH_SYSTEM32);
    if (!lib) return fail("d3dcompiler_47", HRESULT_FROM_WIN32(GetLastError()));
    auto compile = (pD3DCompile)(void*)GetProcAddress(lib, "D3DCompile");
    HRESULT hr = E_FAIL;
    {
        Com<ID3DBlob> v, p, e;
        hr = compile(SHADER, sizeof SHADER - 1, nullptr, nullptr, nullptr, "vs", "vs_5_0", 0, 0, v.put(), e.put());
        if (SUCCEEDED(hr)) hr = compile(SHADER, sizeof SHADER - 1, nullptr, nullptr, nullptr, "ps", "ps_5_0", 0, 0, p.put(), e.put());
        if (SUCCEEDED(hr)) hr = g_dev->CreateVertexShader(v->GetBufferPointer(), v->GetBufferSize(), nullptr, g_vs.put());
        if (SUCCEEDED(hr)) hr = g_dev->CreatePixelShader(p->GetBufferPointer(), p->GetBufferSize(), nullptr, g_ps.put());
        const auto F4 = DXGI_FORMAT_R32G32B32A32_FLOAT;
        const auto PI = D3D11_INPUT_PER_INSTANCE_DATA;
        D3D11_INPUT_ELEMENT_DESC el[] = {
            {"R", 0, F4, 0, offsetof(FcQuad, x), PI, 1}, {"U", 0, F4, 0, offsetof(FcQuad, u), PI, 1},
            {"C", 0, DXGI_FORMAT_R8G8B8A8_UNORM, 0, offsetof(FcQuad, color), PI, 1},
            {"D", 0, DXGI_FORMAT_R32_FLOAT, 0, offsetof(FcQuad, radius), PI, 1},
            {"K", 0, DXGI_FORMAT_R32_UINT, 0, offsetof(FcQuad, kind), PI, 1},
            {"T", 0, DXGI_FORMAT_R32_UINT, 0, offsetof(FcQuad, turns), PI, 1},
            {"L", 0, DXGI_FORMAT_R8G8B8A8_SNORM, 0, offsetof(FcQuad, look), PI, 1},
            {"A", 0, DXGI_FORMAT_R32_FLOAT, 0, offsetof(FcQuad, angle), PI, 1},
            {"B", 0, F4, 0, offsetof(FcQuad, bx), PI, 1},
            {"BA", 0, DXGI_FORMAT_R32_FLOAT, 0, offsetof(FcQuad, ba), PI, 1}};
        if (SUCCEEDED(hr)) hr = g_dev->CreateInputLayout(el, 10, v->GetBufferPointer(), v->GetBufferSize(), g_layout.put());
    }
    FreeLibrary(lib);  // the compiler is large and is not needed again
    return SUCCEEDED(hr) ? FC_OK : fail("shader", hr);
}

int32_t render_create(HWND hwnd, uint32_t adapter) {
    Com<IDXGIFactory2> f;
    HRESULT hr = CreateDXGIFactory1(__uuidof(IDXGIFactory2), (void**)f.put());
    if (FAILED(hr)) return fail("DXGI", hr);
    if (FAILED(hr = f->EnumAdapters1(adapter, g_adapter.put()))) return fail("no such adapter", hr);
    hr = D3D11CreateDevice(g_adapter.p, D3D_DRIVER_TYPE_UNKNOWN, nullptr,
        D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT, nullptr, 0, D3D11_SDK_VERSION, g_dev.put(), nullptr, g_ctx.put());
    if (FAILED(hr)) return fail("D3D11CreateDevice", hr);
    if (FAILED(hr = g_ctx.as(g_mt))) return fail("ID3D11Multithread", hr);
    g_mt->SetMultithreadProtected(TRUE);
    DXGI_SWAP_CHAIN_DESC1 d{};
    d.Format = DXGI_FORMAT_B8G8R8A8_UNORM;
    d.SampleDesc.Count = 1;
    d.BufferUsage = DXGI_USAGE_RENDER_TARGET_OUTPUT;
    d.BufferCount = 2;
    d.SwapEffect = DXGI_SWAP_EFFECT_FLIP_DISCARD;
    d.Scaling = DXGI_SCALING_NONE;
    d.Flags = DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT;
    if (FAILED(hr = f->CreateSwapChainForHwnd(g_dev.p, hwnd, &d, nullptr, nullptr, g_swap.put()))) return fail("swap chain", hr);
    f->MakeWindowAssociation(hwnd, DXGI_MWA_NO_ALT_ENTER);
    Com<IDXGISwapChain2> s2;
    if (FAILED(hr = g_swap.as(s2))) return fail("IDXGISwapChain2", hr);
    s2->SetMaximumFrameLatency(1);
    g_ready = s2->GetFrameLatencyWaitableObject();
    if (int32_t r = make_shaders()) return r;
    D3D11_BUFFER_DESC b{MAX_QUADS * sizeof(FcQuad), D3D11_USAGE_DYNAMIC, D3D11_BIND_VERTEX_BUFFER, D3D11_CPU_ACCESS_WRITE, 0, 0};
    if (FAILED(hr = g_dev->CreateBuffer(&b, nullptr, g_inst.put()))) return fail("buffer", hr);
    b.ByteWidth = 16;
    b.BindFlags = D3D11_BIND_CONSTANT_BUFFER;
    if (FAILED(hr = g_dev->CreateBuffer(&b, nullptr, g_cb.put()))) return fail("buffer", hr);
    D3D11_BLEND_DESC bl{};
    bl.RenderTarget[0] = {TRUE, D3D11_BLEND_ONE, D3D11_BLEND_INV_SRC_ALPHA, D3D11_BLEND_OP_ADD,
        D3D11_BLEND_ONE, D3D11_BLEND_INV_SRC_ALPHA, D3D11_BLEND_OP_ADD, D3D11_COLOR_WRITE_ENABLE_ALL};
    if (FAILED(hr = g_dev->CreateBlendState(&bl, g_blend.put()))) return fail("blend", hr);
    D3D11_SAMPLER_DESC sd{};
    sd.Filter = D3D11_FILTER_MIN_MAG_MIP_LINEAR;
    sd.AddressU = sd.AddressV = sd.AddressW = D3D11_TEXTURE_ADDRESS_CLAMP;
    sd.MaxLOD = D3D11_FLOAT32_MAX;
    if (FAILED(hr = g_dev->CreateSamplerState(&sd, g_samp.put()))) return fail("sampler", hr);
    D3D11_RASTERIZER_DESC rd{};
    rd.FillMode = D3D11_FILL_SOLID;
    rd.CullMode = D3D11_CULL_NONE;
    if (FAILED(hr = g_dev->CreateRasterizerState(&rd, g_rast.put()))) return fail("rasterizer", hr);
    hr = D2D1CreateFactory(D2D1_FACTORY_TYPE_MULTI_THREADED, __uuidof(ID2D1Factory), nullptr, (void**)g_d2d.put());
    if (FAILED(hr)) return fail("Direct2D", hr);
    hr = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED, __uuidof(IDWriteFactory), (IUnknown**)g_dw.put());
    return FAILED(hr) ? fail("DirectWrite", hr) : FC_OK;
}

void render_destroy() {
    for (Slot& s : g_slots) if (s.used) { s.used = false; s.gen++; s.t.reset(); s.a.reset(); s.b.reset(); }
    g_dw.reset(); g_d2d.reset(); g_rast.reset(); g_samp.reset(); g_blend.reset(); g_cb.reset(); g_inst.reset();
    g_layout.reset(); g_ps.reset(); g_vs.reset(); g_rtv.reset(); g_swap.reset();
    if (g_ready) CloseHandle(g_ready);
    g_ready = nullptr;
    g_adapter.reset(); g_mt.reset();
    if (g_ctx) { g_ctx->ClearState(); g_ctx->Flush(); }
    g_ctx.reset(); g_dev.reset();
    g_w = g_h = 0;
}

HRESULT draw_quads(ID3D11RenderTargetView* to, uint32_t w, uint32_t h, const FcQuad* q, size_t n, uint32_t clear) {
    if (n > MAX_QUADS) n = MAX_QUADS;
    HRESULT hr;
    float c[4] = {(clear & 255) / 255.f, (clear >> 8 & 255) / 255.f, (clear >> 16 & 255) / 255.f, 1};
    g_ctx->OMSetRenderTargets(1, &to, nullptr);
    g_ctx->ClearRenderTargetView(to, c);
    D3D11_MAPPED_SUBRESOURCE m;
    if (FAILED(hr = g_ctx->Map(g_cb.p, 0, D3D11_MAP_WRITE_DISCARD, 0, &m))) return hr;
    float s[4] = {(float)w, (float)h, 0, 0};
    memcpy(m.pData, s, 16);
    g_ctx->Unmap(g_cb.p, 0);
    if (n) {
        if (FAILED(hr = g_ctx->Map(g_inst.p, 0, D3D11_MAP_WRITE_DISCARD, 0, &m))) return hr;
        memcpy(m.pData, q, n * sizeof(FcQuad));
        g_ctx->Unmap(g_inst.p, 0);
    }
    D3D11_VIEWPORT vp{0, 0, (float)w, (float)h, 0, 1};
    UINT stride = sizeof(FcQuad), zero = 0;
    g_ctx->RSSetViewports(1, &vp);
    g_ctx->RSSetState(g_rast.p);
    g_ctx->OMSetBlendState(g_blend.p, nullptr, ~0u);
    g_ctx->IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
    g_ctx->IASetInputLayout(g_layout.p);
    g_ctx->IASetVertexBuffers(0, 1, &g_inst.p, &stride, &zero);
    g_ctx->VSSetShader(g_vs.p, nullptr, 0);
    g_ctx->VSSetConstantBuffers(0, 1, &g_cb.p);
    g_ctx->PSSetShader(g_ps.p, nullptr, 0);
    g_ctx->PSSetSamplers(0, 1, &g_samp.p);
    Lock l(g_slot_lock);
    for (size_t i = 0; i < n;) {
        size_t k = i + 1;
        while (k < n && q[k].tex == q[i].tex) k++;
        Slot* t = q[i].tex ? find(q[i].tex) : nullptr;
        if (t || !q[i].tex) {  // a stale texture draws nothing
            ID3D11ShaderResourceView* v[2] = {t ? t->a.p : nullptr, t ? t->b.p : nullptr};
            g_ctx->PSSetShaderResources(0, 2, v);
            g_ctx->DrawInstanced(4, (UINT)(k - i), 0, (UINT)i);
        }
        i = k;
    }
    ID3D11ShaderResourceView* none[2] = {};
    g_ctx->PSSetShaderResources(0, 2, none);
    g_ctx->OMSetRenderTargets(0, nullptr, nullptr);
    return S_OK;
}

static int32_t frame_draw(const FcQuad* q, size_t n, uint32_t clear, uint32_t vsync) {
    RECT r{};
    GetClientRect(window_handle(), &r);
    if (r.right <= 0 || r.bottom <= 0) return FC_BUSY;  // minimized
    // Present holds D3D's lock while it waits for the display, which would stop the decoder. So wait here, with no
    // lock, and Present returns at once. Every Present needs its own wait, or the count would run ahead.
    WaitForSingleObject(g_ready, 100);
    HRESULT hr;
    {
        GpuLock g;
        if (!g_rtv || g_w != (uint32_t)r.right || g_h != (uint32_t)r.bottom) {
            g_rtv.reset();
            g_w = r.right; g_h = r.bottom;
            if (FAILED(hr = g_swap->ResizeBuffers(0, g_w, g_h, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT))) return fail("ResizeBuffers", hr);
            Com<ID3D11Texture2D> back;
            if (FAILED(hr = g_swap->GetBuffer(0, __uuidof(ID3D11Texture2D), (void**)back.put()))) return fail("GetBuffer", hr);
            if (FAILED(hr = g_dev->CreateRenderTargetView(back.p, nullptr, g_rtv.put()))) return fail("target", hr);
        }
        if (FAILED(hr = draw_quads(g_rtv.p, g_w, g_h, q, n, clear))) return fail("draw", hr);
    }
    hr = g_swap->Present(vsync ? 1 : 0, 0);
    return FAILED(hr) ? fail("Present", hr) : FC_OK;
}

FC_API int32_t fc_frame_draw(const FcQuad* q, size_t n, uint32_t clear, uint32_t vsync) {
    if (!g_dev) return FC_LOST;
    int32_t r = g_test_lost ? FC_FAIL : frame_draw(q, n, clear, vsync);
    return r == FC_FAIL && (g_test_lost || FAILED(g_dev->GetDeviceRemovedReason())) ? FC_LOST : r;
}

FC_API int32_t fc_texture_render(const FcQuad* q, size_t n, uint32_t w, uint32_t h, uint32_t clear, uint64_t* tex) {
    *tex = 0;
    D3D11_TEXTURE2D_DESC d{w, h, 1, 1, DXGI_FORMAT_B8G8R8A8_UNORM, {1, 0}, D3D11_USAGE_DEFAULT,
        D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE, 0, 0};
    Com<ID3D11Texture2D> t;
    Com<ID3D11ShaderResourceView> v;
    Com<ID3D11RenderTargetView> r;
    HRESULT hr = g_dev->CreateTexture2D(&d, nullptr, t.put());
    if (SUCCEEDED(hr)) hr = g_dev->CreateShaderResourceView(t.p, nullptr, v.put());
    if (SUCCEEDED(hr)) hr = g_dev->CreateRenderTargetView(t.p, nullptr, r.put());
    if (SUCCEEDED(hr)) { GpuLock g; hr = draw_quads(r.p, w, h, q, n, clear); }
    if (FAILED(hr)) return fail("texture", hr);
    *tex = tex_add(t, v, {});
    return *tex ? FC_OK : FC_BUSY;
}

FC_API int32_t fc_texture_create(const uint8_t* data, size_t len, uint32_t w, uint32_t h, uint64_t* tex) {
    *tex = 0;
    if (!w || !h || w > 4096 || h > 4096 || len != (size_t)w * h * 4) return FC_FAIL;
    D3D11_TEXTURE2D_DESC d{w, h, 1, 1, DXGI_FORMAT_B8G8R8A8_UNORM, {1, 0}, D3D11_USAGE_IMMUTABLE, D3D11_BIND_SHADER_RESOURCE, 0, 0};
    D3D11_SUBRESOURCE_DATA s{data, w * 4, 0};
    Com<ID3D11Texture2D> t;
    Com<ID3D11ShaderResourceView> v;
    HRESULT hr = g_dev->CreateTexture2D(&d, &s, t.put());
    if (SUCCEEDED(hr)) hr = g_dev->CreateShaderResourceView(t.p, nullptr, v.put());
    if (FAILED(hr)) return fail("texture", hr);
    *tex = tex_add(t, v, {});
    return *tex ? FC_OK : FC_BUSY;
}
FC_API int32_t fc_texture_read(uint64_t tex, uint8_t* out, size_t len) {
    Com<ID3D11Texture2D> t, copy;
    { Lock l(g_slot_lock); if (Slot* s = find(tex)) t = s->t; }
    if (!t) return FC_BAD_HANDLE;
    D3D11_TEXTURE2D_DESC d;
    t->GetDesc(&d);
    if (d.Format != DXGI_FORMAT_B8G8R8A8_UNORM || len != (size_t)d.Width * d.Height * 4) return FC_FAIL;
    d.Usage = D3D11_USAGE_STAGING; d.BindFlags = 0; d.CPUAccessFlags = D3D11_CPU_ACCESS_READ;
    HRESULT hr = g_dev->CreateTexture2D(&d, nullptr, copy.put());
    if (FAILED(hr)) return fail("texture", hr);
    GpuLock g;
    g_ctx->CopyResource(copy.p, t.p);
    D3D11_MAPPED_SUBRESOURCE m;
    if (FAILED(hr = g_ctx->Map(copy.p, 0, D3D11_MAP_READ, 0, &m))) return fail("texture read", hr);
    for (uint32_t y = 0; y < d.Height; y++) memcpy(out + (size_t)y * d.Width * 4, (uint8_t*)m.pData + (size_t)y * m.RowPitch, d.Width * 4);
    g_ctx->Unmap(copy.p, 0);
    return FC_OK;
}

// Draws a layout in white on a texture of its own, `left` pixels in from its side.
static int32_t raster(IDWriteTextLayout* lay, float left, float scale, uint32_t w, uint32_t h, uint64_t* tex) {
    HRESULT hr;
    D3D11_TEXTURE2D_DESC d{w, h, 1, 1, DXGI_FORMAT_B8G8R8A8_UNORM, {1, 0}, D3D11_USAGE_DEFAULT,
        D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE, 0, 0};
    Com<ID3D11Texture2D> t;
    Com<ID3D11ShaderResourceView> v;
    Com<IDXGISurface> surf;
    Com<ID2D1RenderTarget> rt;
    Com<ID2D1SolidColorBrush> br;
    if (FAILED(hr = g_dev->CreateTexture2D(&d, nullptr, t.put()))) return fail("text texture", hr);
    if (FAILED(hr = g_dev->CreateShaderResourceView(t.p, nullptr, v.put()))) return fail("text view", hr);
    if (FAILED(hr = t.as(surf))) return fail("text surface", hr);
    GpuLock g;
    D2D1_RENDER_TARGET_PROPERTIES p{D2D1_RENDER_TARGET_TYPE_DEFAULT, {DXGI_FORMAT_B8G8R8A8_UNORM, D2D1_ALPHA_MODE_PREMULTIPLIED},
        96, 96, D2D1_RENDER_TARGET_USAGE_NONE, D2D1_FEATURE_LEVEL_DEFAULT};
    if (FAILED(hr = g_d2d->CreateDxgiSurfaceRenderTarget(surf.p, &p, rt.put()))) return fail("text target", hr);
    D2D1_COLOR_F white{1, 1, 1, 1}, clear{0, 0, 0, 0};
    if (FAILED(hr = rt->CreateSolidColorBrush(&white, nullptr, br.put()))) return fail("text brush", hr);
    rt->SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
    D2D1_MATRIX_3X2_F m{};
    m._11 = m._22 = scale;
    rt->BeginDraw();
    rt->Clear(&clear);
    rt->SetTransform(&m);
    rt->DrawTextLayout(D2D1_POINT_2F{left, 0}, lay, br.p, D2D1_DRAW_TEXT_OPTIONS_NONE);
    if (FAILED(hr = rt->EndDraw())) return fail("text draw", hr);
    *tex = tex_add(t, v, {});
    return *tex ? FC_OK : FC_BUSY;
}
static HRESULT layout(const std::wstring& s, float px, float max_w, bool bold, Com<IDWriteTextLayout>& lay) {
    Com<IDWriteTextFormat> f;
    HRESULT hr = g_dw->CreateTextFormat(L"Segoe UI", nullptr, bold ? DWRITE_FONT_WEIGHT_BOLD : DWRITE_FONT_WEIGHT_NORMAL,
        DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, px, L"vi-VN", f.put());
    return FAILED(hr) ? hr : g_dw->CreateTextLayout(s.data(), (UINT32)s.size(), f.p, max_w, 4096, lay.put());
}
static uint32_t texels(float x) { return x < 1 ? 1 : x > 4096 ? 4096 : (uint32_t)ceilf(x); }

FC_API int32_t fc_text_raster(const char* text, size_t len, float px, uint64_t* tex, uint32_t* w, uint32_t* h) {
    Com<IDWriteTextLayout> lay;
    HRESULT hr = layout(widen(text, len), px, 4096, false, lay);
    if (FAILED(hr)) return fail("text layout", hr);
    lay->SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
    DWRITE_TEXT_METRICS m;
    lay->GetMetrics(&m);
    *w = texels(ceilf(m.widthIncludingTrailingWhitespace) + 2);
    *h = texels(m.height);
    return raster(lay.p, 1, 1, *w, *h, tex);
}

// A layout of several lines, and how far to the right it is drawn on its texture. Letters may lean out of their box.
static HRESULT lines(const std::wstring& s, float px, float max_w, uint32_t kind, Com<IDWriteTextLayout>& lay, DWRITE_TEXT_METRICS& m, float& left) {
    HRESULT hr = layout(s, px, max_w, kind == 1, lay);
    if (FAILED(hr)) return hr;
    if (kind == 1) lay->SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER);
    hr = lay->GetMetrics(&m);
    left = ceilf(px * 0.1f) - m.left;
    return hr;
}
FC_API int32_t fc_lines_raster(const char* text, size_t len, float px, float max_w, float scale, uint32_t kind, uint64_t* tex, uint32_t* w, uint32_t* h) {
    Com<IDWriteTextLayout> lay;
    DWRITE_TEXT_METRICS m;
    float left;
    HRESULT hr = lines(widen(text, len), px, max_w, kind, lay, m, left);
    if (FAILED(hr)) return fail("text layout", hr);
    *w = texels((m.width + 2 * (left + m.left)) * scale);
    *h = texels(m.height * scale);
    return raster(lay.p, left, scale, *w, *h, tex);
}
FC_API int32_t fc_lines_caret(const char* text, size_t len, float px, float max_w, uint32_t kind, size_t at, float* x, float* y, float* h) {
    Com<IDWriteTextLayout> lay;
    DWRITE_TEXT_METRICS m;
    DWRITE_HIT_TEST_METRICS hit;
    float left;
    HRESULT hr = lines(widen(text, len), px, max_w, kind, lay, m, left);
    if (SUCCEEDED(hr)) hr = lay->HitTestTextPosition((UINT32)widen(text, at < len ? at : len).size(), FALSE, x, y, &hit);
    if (FAILED(hr)) return fail("caret", hr);
    *x += left;
    *h = hit.height;
    return FC_OK;
}
FC_API size_t fc_lines_index(const char* text, size_t len, float px, float max_w, uint32_t kind, float x, float y) {
    std::wstring s = widen(text, len);
    Com<IDWriteTextLayout> lay;
    DWRITE_TEXT_METRICS m;
    DWRITE_HIT_TEST_METRICS hit;
    BOOL after = FALSE, in = FALSE;
    float left;
    if (FAILED(lines(s, px, max_w, kind, lay, m, left)) || FAILED(lay->HitTestPoint(x - left, y, &after, &in, &hit))) return len;
    size_t n = hit.textPosition + (after ? hit.length : 0);
    if (n >= s.size()) return len;
    return n ? (size_t)WideCharToMultiByte(CP_UTF8, 0, s.data(), (int)n, nullptr, 0, nullptr, nullptr) : 0;
}

FC_API size_t fc_adapter_name(char* out, size_t cap) {
    DXGI_ADAPTER_DESC1 d{};
    if (g_adapter) g_adapter->GetDesc1(&d);
    return narrow(d.Description, out, cap);
}
FC_API int32_t fc_memory_stats(FcMemory* out) {
    Counters2 c{};
    c.ex.cb = sizeof c;
    *out = {};
    if (!K32GetProcessMemoryInfo(GetCurrentProcess(), (PROCESS_MEMORY_COUNTERS*)&c, sizeof c))
        return fail("GetProcessMemoryInfo", HRESULT_FROM_WIN32(GetLastError()));
    out->private_ws = c.private_ws;
    out->private_bytes = c.ex.PrivateUsage;
    MEMORYSTATUSEX s{};
    s.dwLength = sizeof s;
    if (GlobalMemoryStatusEx(&s)) out->free = s.ullAvailPhys;
    Com<IDXGIAdapter3> a;
    DXGI_QUERY_VIDEO_MEMORY_INFO i{}, k{};
    if (g_adapter && SUCCEEDED(g_adapter.as(a))) {
        a->QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &i);
        a->QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_NON_LOCAL, &k);
        out->vram = i.CurrentUsage + k.CurrentUsage;
    }
    return FC_OK;
}

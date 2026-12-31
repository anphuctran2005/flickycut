#include <initguid.h>
#include "internal.h"
#include <d2d1.h>
#include <d3dcompiler.h>
#include <dwrite.h>
#include <dwrite_3.h>
#include <psapi.h>
#include <math.h>
#include <set>
#include <string>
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
static Com<ID3D11VertexShader> g_vs, g_fx_vs;
static Com<ID3D11PixelShader> g_ps, g_fx_ps, g_comp_ps;
static Com<ID3D11InputLayout> g_layout;
static Com<ID3D11Buffer> g_inst, g_cb, g_fx_cb, g_comp_cb;
static Com<ID3D11BlendState> g_blend;
static Com<ID3D11SamplerState> g_samp;
static Com<ID3D11RasterizerState> g_rast;
static Com<ID2D1Factory> g_d2d;
static Com<IDWriteFactory> g_dw;
static Com<IDWriteFontCollection1> g_custom_fonts;
static uint32_t g_w, g_h;
bool g_test_lost;
static const uint32_t MAX_QUADS = 8192;

struct Slot { uint32_t gen = 1; bool used = false; int32_t fx = -1; Com<ID3D11Texture2D> t; Com<ID3D11ShaderResourceView> a, b; };
static const uint32_t SLOTS = 2048;
static Slot g_slots[SLOTS];
static SRWLOCK g_slot_lock = SRWLOCK_INIT;
struct LutSlot { uint32_t gen = 1; bool used = false; uint32_t size = 0; Com<ID3D11Texture3D> t; Com<ID3D11ShaderResourceView> srv; };
static const uint32_t LUT_SLOTS = 32;
static const uint32_t LUT_TAG = 0x4C550000u;
static LutSlot g_lut_slots[LUT_SLOTS];
struct FxRt { uint32_t w = 0, h = 0; bool busy = false; Com<ID3D11Texture2D> t; Com<ID3D11ShaderResourceView> srv; Com<ID3D11RenderTargetView> rtv; };
static const uint32_t FX_POOL = 12;
static FxRt g_fx_pool[FX_POOL];
static Com<ID3D11Texture2D> g_stage;
static uint32_t g_stage_w, g_stage_h;
static DXGI_FORMAT g_stage_fmt = DXGI_FORMAT_UNKNOWN;

GpuLock::GpuLock() { g_mt->Enter(); }
GpuLock::~GpuLock() { g_mt->Leave(); }
ID3D11Device* gpu() { return g_dev.p; }
ID3D11DeviceContext* gpu_ctx() { return g_ctx.p; }

static uint64_t tex_add_fx(Com<ID3D11Texture2D> t, Com<ID3D11ShaderResourceView> a, Com<ID3D11ShaderResourceView> b, int32_t fx) {
    Lock l(g_slot_lock);
    for (uint32_t i = 0; i < SLOTS; i++) {
        Slot& s = g_slots[i];
        if (s.used) continue;
        s.used = true; s.fx = fx;
        s.t = std::move(t); s.a = std::move(a); s.b = std::move(b);
        return ((uint64_t)s.gen << 32) | (i + 1);
    }
    return 0;
}
uint64_t tex_add(Com<ID3D11Texture2D> t, Com<ID3D11ShaderResourceView> a, Com<ID3D11ShaderResourceView> b) {
    return tex_add_fx(std::move(t), std::move(a), std::move(b), -1);
}
static Slot* find(uint64_t h) {
    uint32_t i = (uint32_t)h - 1;
    return i < SLOTS && g_slots[i].used && g_slots[i].gen == (uint32_t)(h >> 32) ? &g_slots[i] : nullptr;
}
static LutSlot* find_lut(uint64_t h) {
    uint32_t lo = (uint32_t)h;
    if ((lo & 0xFFFF0000u) != LUT_TAG) return nullptr;
    uint32_t i = (lo & 0xFFFFu) - 1;
    return i < LUT_SLOTS && g_lut_slots[i].used && g_lut_slots[i].gen == (uint32_t)(h >> 32) ? &g_lut_slots[i] : nullptr;
}
bool tex_remove(uint64_t h) {
    // Let go of after the lock: that takes D3D's own, and drawing takes this one while it holds D3D's.
    Com<ID3D11Texture2D> t;
    Com<ID3D11ShaderResourceView> a, b;
    Lock l(g_slot_lock);
    Slot* s = find(h);
    if (!s) return false;
    if (s->fx >= 0 && s->fx < (int32_t)FX_POOL) g_fx_pool[s->fx].busy = false;
    s->used = false; s->fx = -1; s->gen++;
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

static const char FX_SHADER[] = R"(
cbuffer F : register(b0) { float2 inv; float str; float tm; uint kind; uint pass_; float2 dir; };
struct V { float4 p : SV_Position; float2 uv : U; };
V fx_vs(uint id : SV_VertexID) {
    V o;
    o.uv = float2((id << 1) & 2, id & 2);
    o.p = float4(o.uv * float2(2, -2) + float2(-1, 1), 0, 1);
    return o;
}
Texture2D t0 : register(t0); Texture2D t1 : register(t1); SamplerState s : register(s0);
float hash12(float2 p) {
    float3 p3 = frac(float3(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return frac((p3.x + p3.y) * p3.z);
}
float4 fx_ps(V i) : SV_Target {
    float2 uv = i.uv;
    if (kind == 1 && pass_ == 0) {
        // Soft-knee bright pass for Bloom.
        float4 c = t0.SampleLevel(s, uv, 0);
        float l = dot(c.rgb, float3(0.2126, 0.7152, 0.0722));
        float th = lerp(0.75, 0.32, str), knee = 0.25;
        float w = smoothstep(th - knee, th + knee, l);
        return float4(c.rgb * w, c.a * w);
    }
    if ((kind == 1 || kind == 5) && pass_ == 1) {
        // 13-tap separable Gaussian blur; dir carries step in UV scaled to height.
        static const float W[7] = { 0.19648255, 0.17571315, 0.12170275, 0.06598397, 0.02800156, 0.00930004, 0.00241732 };
        float4 acc = t0.SampleLevel(s, uv, 0) * W[0];
        [unroll]
        for (int k = 1; k < 7; k++) {
            float2 o = dir * (float)k;
            acc += (t0.SampleLevel(s, uv + o, 0) + t0.SampleLevel(s, uv - o, 0)) * W[k];
        }
        return acc;
    }
    if (kind == 1 && pass_ == 2) {
        // Additive Bloom composite, keeping premultiplied invariant rgb <= a.
        float4 o = t0.SampleLevel(s, uv, 0);
        float4 b = t1.SampleLevel(s, uv, 0);
        float3 rgb = saturate(o.rgb + b.rgb * (str * 1.45));
        float a = saturate(max(o.a, max(rgb.r, max(rgb.g, rgb.b))));
        return float4(rgb, a);
    }
    if (kind == 2) {
        // Vignette.
        float4 c = t0.SampleLevel(s, uv, 0);
        float d = length((uv - 0.5) * 1.42);
        float v = 1.0 - str * 0.85 * smoothstep(0.35, 1.15, d);
        return float4(c.rgb * v, c.a);
    }
    if (kind == 3) {
        // Luma-weighted film grain at 24 fps cadence.
        float4 c = t0.SampleLevel(s, uv, 0);
        float2 px = floor(uv / inv);
        float n = (hash12(px + floor(tm * 24.0) * 17.31) - 0.5) * 2.0;
        float l = dot(c.rgb / max(c.a, 0.001), float3(0.2126, 0.7152, 0.0722));
        float w = 1.0 - 0.6 * abs(l - 0.5) * 2.0;
        return float4(saturate(c.rgb + n * 0.18 * str * w * c.a), c.a);
    }
    if (kind == 4) {
        // Contrast Adaptive Sharpening (CAS-style) to avoid haloing.
        float4 c = t0.SampleLevel(s, uv, 0);
        float3 n = t0.SampleLevel(s, uv + float2(0, -inv.y), 0).rgb;
        float3 b = t0.SampleLevel(s, uv + float2(0, inv.y), 0).rgb;
        float3 l = t0.SampleLevel(s, uv + float2(-inv.x, 0), 0).rgb;
        float3 r = t0.SampleLevel(s, uv + float2(inv.x, 0), 0).rgb;
        float3 mn = min(c.rgb, min(min(n, b), min(l, r)));
        float3 mx = max(c.rgb, max(max(n, b), max(l, r)));
        float3 amp = saturate(min(mn, 1.0 - mx) / max(mx, 0.001));
        float3 w = -sqrt(amp) * (0.20 * str);
        float3 out_ = (c.rgb + (n + b + l + r) * w) / (1.0 + 4.0 * w);
        return float4(saturate(out_), c.a);
    }
    if (kind == 6) {
        // Radial zoom blur.
        float2 d = (uv - 0.5) * (0.12 * str);
        float4 acc = 0;
        [unroll]
        for (int k = 0; k < 16; k++) acc += t0.SampleLevel(s, uv - d * ((float)k / 15.0), 0);
        return acc / 16.0;
    }
    if (kind == 7) {
        // Radial chromatic aberration.
        float2 d = (uv - 0.5) * (0.024 * str);
        float4 cr = t0.SampleLevel(s, uv + d, 0);
        float4 cg = t0.SampleLevel(s, uv, 0);
        float4 cb = t0.SampleLevel(s, uv - d, 0);
        return float4(cr.r, cg.g, cb.b, saturate((cr.a + cg.a + cb.a) / 3.0));
    }
    if (kind == 8) {
        // Fisheye barrel distortion.
        float2 p = uv * 2.0 - 1.0;
        float r2 = dot(p, p);
        float k = str * 0.45;
        float2 u = 0.5 + 0.5 * p * (1.0 + k * r2) / (1.0 + k);
        float2 ed = min(u, 1.0 - u) / max(inv, 1e-5);
        float cov = saturate(min(ed.x, ed.y));
        return t0.SampleLevel(s, saturate(u), 0) * cov;
    }
    if (kind == 9) {
        // Horizontal slice glitch + RGB split.
        float qt = floor(tm * 15.0);
        float band = floor(uv.y * 18.0);
        float rnd = hash12(float2(band, qt));
        float active = step(0.62 - 0.25 * str, rnd);
        float shift = (hash12(float2(band + 13.7, qt)) - 0.5) * 0.10 * str * active;
        float split = 0.014 * str * (0.4 + 0.6 * active);
        float4 cr = t0.SampleLevel(s, float2(uv.x + shift + split, uv.y), 0);
        float4 cg = t0.SampleLevel(s, float2(uv.x + shift, uv.y), 0);
        float4 cb = t0.SampleLevel(s, float2(uv.x + shift - split, uv.y), 0);
        return float4(cr.r, cg.g, cb.b, cg.a);
    }
    if (kind == 10) {
        // VHS retro: gentle tracking wave, chroma bleed, scanlines, subtle grain.
        float wave = sin(uv.y * 28.0 + tm * 7.0) * 0.0025 * str;
        float2 u = float2(uv.x + wave, uv.y);
        float bleed = 0.006 * str;
        float4 cr = t0.SampleLevel(s, u + float2(bleed, 0), 0);
        float4 cg = t0.SampleLevel(s, u, 0);
        float4 cb = t0.SampleLevel(s, u - float2(bleed, 0), 0);
        float scan = 1.0 - 0.16 * str * (0.5 + 0.5 * sin(uv.y * 360.0 * 3.14159265));
        float n = (hash12(floor(uv / inv) + floor(tm * 30.0) * 11.1) - 0.5) * 0.08 * str;
        return float4(saturate(float3(cr.r, cg.g, cb.b) * scan + n * cg.a), cg.a);
    }
    if (kind == 11) {
        // Organic multi-frequency camera shake with slight zoom-in to keep borders covered.
        float z = 1.0 / (1.0 + 0.08 * str);
        float2 off = float2(sin(tm * 17.3) * 0.6 + sin(tm * 31.1) * 0.4, cos(tm * 19.7) * 0.6 + sin(tm * 27.3) * 0.4) * (0.025 * str);
        float ang = (sin(tm * 13.7) * 0.6 + cos(tm * 23.1) * 0.4) * (0.04 * str);
        float sn, cn; sincos(ang, sn, cn);
        float2 p = (uv - 0.5) * z;
        float2 u = float2(p.x * cn - p.y * sn, p.x * sn + p.y * cn) + 0.5 + off;
        return t0.SampleLevel(s, saturate(u), 0);
    }
    if (kind == 12) {
        // Smooth rhythmic flash (2 beats/s).
        float4 c = t0.SampleLevel(s, uv, 0);
        float pulse = pow(0.5 + 0.5 * sin(tm * 12.5663706), 4.0);
        return float4(saturate(c.rgb + c.a * pulse * str * 0.65), c.a);
    }
    return t0.SampleLevel(s, uv, 0);
})";

static int32_t make_shaders() {
    HMODULE lib = LoadLibraryExW(L"d3dcompiler_47.dll", nullptr, LOAD_LIBRARY_SEARCH_SYSTEM32);
    if (!lib) return fail("d3dcompiler_47", HRESULT_FROM_WIN32(GetLastError()));
    auto compile = (pD3DCompile)(void*)GetProcAddress(lib, "D3DCompile");
    HRESULT hr = E_FAIL;
    {
        Com<ID3DBlob> v, p, fv, fp, e;
        hr = compile(SHADER, sizeof SHADER - 1, nullptr, nullptr, nullptr, "vs", "vs_5_0", 0, 0, v.put(), e.put());
        if (SUCCEEDED(hr)) hr = compile(SHADER, sizeof SHADER - 1, nullptr, nullptr, nullptr, "ps", "ps_5_0", 0, 0, p.put(), e.put());
        if (SUCCEEDED(hr)) hr = compile(FX_SHADER, sizeof FX_SHADER - 1, nullptr, nullptr, nullptr, "fx_vs", "vs_5_0", 0, 0, fv.put(), e.put());
        if (SUCCEEDED(hr)) hr = compile(FX_SHADER, sizeof FX_SHADER - 1, nullptr, nullptr, nullptr, "fx_ps", "ps_5_0", 0, 0, fp.put(), e.put());
        if (SUCCEEDED(hr)) hr = g_dev->CreateVertexShader(v->GetBufferPointer(), v->GetBufferSize(), nullptr, g_vs.put());
        if (SUCCEEDED(hr)) hr = g_dev->CreatePixelShader(p->GetBufferPointer(), p->GetBufferSize(), nullptr, g_ps.put());
        if (SUCCEEDED(hr)) hr = g_dev->CreateVertexShader(fv->GetBufferPointer(), fv->GetBufferSize(), nullptr, g_fx_vs.put());
        if (SUCCEEDED(hr)) hr = g_dev->CreatePixelShader(fp->GetBufferPointer(), fp->GetBufferSize(), nullptr, g_fx_ps.put());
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
    // Try 1: selected adapter with BGRA + video support.
    hr = D3D11CreateDevice(g_adapter.p, D3D_DRIVER_TYPE_UNKNOWN, nullptr,
        D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT, nullptr, 0, D3D11_SDK_VERSION, g_dev.put(), nullptr, g_ctx.put());
    if (FAILED(hr)) {
        // Try 2: selected adapter with BGRA only (older GPUs/drivers lacking video support flag).
        g_dev.reset(); g_ctx.reset();
        hr = D3D11CreateDevice(g_adapter.p, D3D_DRIVER_TYPE_UNKNOWN, nullptr,
            D3D11_CREATE_DEVICE_BGRA_SUPPORT, nullptr, 0, D3D11_SDK_VERSION, g_dev.put(), nullptr, g_ctx.put());
    }
    if (FAILED(hr)) {
        // Try 3: software WARP fallback for VMs, headless sessions, or broken drivers.
        g_dev.reset(); g_ctx.reset();
        hr = D3D11CreateDevice(nullptr, D3D_DRIVER_TYPE_WARP, nullptr,
            D3D11_CREATE_DEVICE_BGRA_SUPPORT, nullptr, 0, D3D11_SDK_VERSION, g_dev.put(), nullptr, g_ctx.put());
        if (SUCCEEDED(hr)) {
            Com<IDXGIDevice> dxgi_dev;
            Com<IDXGIAdapter> ad;
            if (SUCCEEDED(g_dev.as(dxgi_dev)) && SUCCEEDED(dxgi_dev->GetAdapter(ad.put()))) {
                Com<IDXGIAdapter1> ad1;
                if (SUCCEEDED(ad.as(ad1))) g_adapter = std::move(ad1);
            }
        }
    }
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
    b.ByteWidth = 32;
    if (FAILED(hr = g_dev->CreateBuffer(&b, nullptr, g_fx_cb.put()))) return fail("buffer", hr);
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
    for (Slot& s : g_slots) if (s.used) { s.used = false; s.fx = -1; s.gen++; s.t.reset(); s.a.reset(); s.b.reset(); }
    for (LutSlot& s : g_lut_slots) if (s.used) { s.used = false; s.size = 0; s.gen++; s.srv.reset(); s.t.reset(); }
    for (FxRt& r : g_fx_pool) { r.w = r.h = 0; r.busy = false; r.rtv.reset(); r.srv.reset(); r.t.reset(); }
    g_stage.reset(); g_stage_w = g_stage_h = 0; g_stage_fmt = DXGI_FORMAT_UNKNOWN;
    g_custom_fonts.reset(); g_dw.reset(); g_d2d.reset(); g_rast.reset(); g_samp.reset(); g_blend.reset(); g_comp_cb.reset(); g_fx_cb.reset(); g_cb.reset(); g_inst.reset();
    g_layout.reset(); g_comp_ps.reset(); g_fx_ps.reset(); g_fx_vs.reset(); g_ps.reset(); g_vs.reset(); g_rtv.reset(); g_swap.reset();
    if (g_ready) CloseHandle(g_ready);
    g_ready = nullptr;
    g_adapter.reset(); g_mt.reset();
    if (g_ctx) { g_ctx->ClearState(); g_ctx->Flush(); }
    g_ctx.reset(); g_dev.reset();
    g_w = g_h = 0;
}

static HRESULT draw_quads_ex(ID3D11RenderTargetView* to, uint32_t w, uint32_t h, const FcQuad* q, size_t n, uint32_t clear, bool clear_alpha) {
    if (n > MAX_QUADS) n = MAX_QUADS;
    HRESULT hr;
    float c[4] = {(clear & 255) / 255.f, (clear >> 8 & 255) / 255.f, (clear >> 16 & 255) / 255.f, clear_alpha ? 0.f : 1.f};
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
HRESULT draw_quads(ID3D11RenderTargetView* to, uint32_t w, uint32_t h, const FcQuad* q, size_t n, uint32_t clear) {
    return draw_quads_ex(to, w, h, q, n, clear, false);
}

static int32_t fx_acquire(uint32_t w, uint32_t h) {
    int32_t pick = -1;
    {
        Lock l(g_slot_lock);
        for (uint32_t i = 0; i < FX_POOL; i++) if (!g_fx_pool[i].busy && g_fx_pool[i].w == w && g_fx_pool[i].h == h) { g_fx_pool[i].busy = true; return (int32_t)i; }
        for (uint32_t i = 0; i < FX_POOL; i++) if (!g_fx_pool[i].busy && !g_fx_pool[i].t) { g_fx_pool[i].busy = true; pick = (int32_t)i; break; }
        if (pick < 0) for (uint32_t i = 0; i < FX_POOL; i++) if (!g_fx_pool[i].busy) { g_fx_pool[i].busy = true; pick = (int32_t)i; break; }
    }
    if (pick < 0) return -1;
    FxRt& r = g_fx_pool[pick];
    r.rtv.reset(); r.srv.reset(); r.t.reset(); r.w = r.h = 0;
    D3D11_TEXTURE2D_DESC d{w, h, 1, 1, DXGI_FORMAT_B8G8R8A8_UNORM, {1, 0}, D3D11_USAGE_DEFAULT,
        D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE, 0, 0};
    HRESULT hr = g_dev->CreateTexture2D(&d, nullptr, r.t.put());
    if (SUCCEEDED(hr)) hr = g_dev->CreateShaderResourceView(r.t.p, nullptr, r.srv.put());
    if (SUCCEEDED(hr)) hr = g_dev->CreateRenderTargetView(r.t.p, nullptr, r.rtv.put());
    if (FAILED(hr)) { r.rtv.reset(); r.srv.reset(); r.t.reset(); Lock l(g_slot_lock); r.busy = false; return -1; }
    r.w = w; r.h = h;
    return pick;
}
static void fx_release(int32_t idx) { if (idx >= 0) { Lock l(g_slot_lock); g_fx_pool[idx].busy = false; } }
static HRESULT fx_pass(ID3D11RenderTargetView* to, uint32_t w, uint32_t h, ID3D11ShaderResourceView* a, ID3D11ShaderResourceView* b, uint32_t kind, uint32_t pass_, float str, float tm, float dx, float dy) {
    struct Cb { float ix, iy, str, tm; uint32_t kind, pass_; float dx, dy; } cb{1.f / w, 1.f / h, str, tm, kind, pass_, dx, dy};
    D3D11_MAPPED_SUBRESOURCE m;
    HRESULT hr = g_ctx->Map(g_fx_cb.p, 0, D3D11_MAP_WRITE_DISCARD, 0, &m);
    if (FAILED(hr)) return hr;
    memcpy(m.pData, &cb, sizeof cb);
    g_ctx->Unmap(g_fx_cb.p, 0);
    D3D11_VIEWPORT vp{0, 0, (float)w, (float)h, 0, 1};
    g_ctx->OMSetRenderTargets(1, &to, nullptr);
    g_ctx->RSSetViewports(1, &vp);
    g_ctx->RSSetState(g_rast.p);
    g_ctx->OMSetBlendState(nullptr, nullptr, ~0u);
    g_ctx->IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
    g_ctx->IASetInputLayout(nullptr);
    g_ctx->VSSetShader(g_fx_vs.p, nullptr, 0);
    g_ctx->PSSetShader(g_fx_ps.p, nullptr, 0);
    g_ctx->PSSetConstantBuffers(0, 1, &g_fx_cb.p);
    g_ctx->PSSetSamplers(0, 1, &g_samp.p);
    ID3D11ShaderResourceView* srvs[2] = {a, b};
    g_ctx->PSSetShaderResources(0, 2, srvs);
    g_ctx->Draw(3, 0);
    ID3D11ShaderResourceView* none[2] = {};
    g_ctx->PSSetShaderResources(0, 2, none);
    g_ctx->OMSetRenderTargets(0, nullptr, nullptr);
    return S_OK;
}
FC_API int32_t fc_fx_apply(const FcQuad* q, size_t n, uint32_t w, uint32_t h, const FcEffect* fx, size_t fx_n, uint64_t* tex) {
    *tex = 0;
    if (!g_dev) return FC_LOST;
    if (!w || !h || w > 4096 || h > 4096) return FC_FAIL;
    int32_t cur = fx_acquire(w, h), tmp = fx_n ? fx_acquire(w, h) : -1;
    if (cur < 0 || (fx_n && tmp < 0)) { fx_release(cur); fx_release(tmp); return FC_BUSY; }
    HRESULT hr = S_OK;
    {
        GpuLock g;
        hr = draw_quads_ex(g_fx_pool[cur].rtv.p, w, h, q, n, 0, true);
        float scale = (float)h / 720.f;
        for (size_t i = 0; SUCCEEDED(hr) && i < fx_n; i++) {
            const FcEffect& e = fx[i];
            if (e.strength <= 0.f) continue;
            if (e.kind == 1) {
                uint32_t hw = w > 1 ? w / 2 : 1, hh = h > 1 ? h / 2 : 1;
                int32_t ha = fx_acquire(hw, hh), hb = fx_acquire(hw, hh);
                if (ha < 0 || hb < 0) { fx_release(ha); fx_release(hb); hr = E_OUTOFMEMORY; break; }
                float step = (2.0f + 4.0f * e.strength) * scale;
                hr = fx_pass(g_fx_pool[ha].rtv.p, hw, hh, g_fx_pool[cur].srv.p, nullptr, 1, 0, e.strength, e.time, 0, 0);
                if (SUCCEEDED(hr)) hr = fx_pass(g_fx_pool[hb].rtv.p, hw, hh, g_fx_pool[ha].srv.p, nullptr, 1, 1, e.strength, e.time, step / hw, 0);
                if (SUCCEEDED(hr)) hr = fx_pass(g_fx_pool[ha].rtv.p, hw, hh, g_fx_pool[hb].srv.p, nullptr, 1, 1, e.strength, e.time, 0, step / hh);
                if (SUCCEEDED(hr)) hr = fx_pass(g_fx_pool[tmp].rtv.p, w, h, g_fx_pool[cur].srv.p, g_fx_pool[ha].srv.p, 1, 2, e.strength, e.time, 0, 0);
                fx_release(ha); fx_release(hb);
                std::swap(cur, tmp);
            } else if (e.kind == 5) {
                uint32_t hw = w > 1 ? w / 2 : 1, hh = h > 1 ? h / 2 : 1;
                int32_t ha = fx_acquire(hw, hh), hb = fx_acquire(hw, hh);
                if (ha < 0 || hb < 0) { fx_release(ha); fx_release(hb); hr = E_OUTOFMEMORY; break; }
                float step = (4.5f * e.strength) * scale;
                hr = fx_pass(g_fx_pool[ha].rtv.p, hw, hh, g_fx_pool[cur].srv.p, nullptr, 0, 0, e.strength, e.time, 0, 0);
                if (SUCCEEDED(hr)) hr = fx_pass(g_fx_pool[hb].rtv.p, hw, hh, g_fx_pool[ha].srv.p, nullptr, 5, 1, e.strength, e.time, step / w, 0);
                if (SUCCEEDED(hr)) hr = fx_pass(g_fx_pool[ha].rtv.p, hw, hh, g_fx_pool[hb].srv.p, nullptr, 5, 1, e.strength, e.time, 0, step / h);
                if (SUCCEEDED(hr)) hr = fx_pass(g_fx_pool[cur].rtv.p, w, h, g_fx_pool[ha].srv.p, nullptr, 0, 0, e.strength, e.time, 0, 0);
                fx_release(ha); fx_release(hb);
            } else {
                hr = fx_pass(g_fx_pool[tmp].rtv.p, w, h, g_fx_pool[cur].srv.p, nullptr, e.kind, 0, e.strength, e.time, 0, 0);
                std::swap(cur, tmp);
            }
        }
    }
    fx_release(tmp);
    if (FAILED(hr)) { fx_release(cur); return fail("fx", hr); }
    *tex = tex_add_fx(g_fx_pool[cur].t, g_fx_pool[cur].srv, {}, cur);
    if (!*tex) { fx_release(cur); return FC_BUSY; }
    return FC_OK;
}

static const char COMP_SHADER[] = R"(
cbuffer C : register(b0) {
    uint4 p0;         // x=blend, y=mask_kind, z=mask_invert, w=chroma_on
    float4 p1;        // x=opacity, y=chroma_sim, z=chroma_smooth, w=chroma_spill
    float4 mbox;      // x=mask_x, y=mask_y, z=mask_w, w=mask_h
    float4 mpar;      // x=mask_angle, y=mask_feather, z=aspect, w=lut_strength
    float4 ckey;      // xyz=chroma_rgb, w=lut_size
    float4 flags;     // x=has_curve, y=has_wheels, z=has_hsl, w=has_base
    float4 wheels[3]; // 0=lift, 1=gamma, 2=gain (r,g,b,luma)
    float4 hsl[8];    // xyz=(hue,sat,lum), w=0
};
struct V { float4 p : SV_Position; float2 uv : U; };
Texture2D t_base : register(t0);
Texture2D t_fg : register(t1);
Texture3D t_lut : register(t2);
Texture2D t_curve : register(t3);
SamplerState s : register(s0);

float3 rgb_to_ycbcr(float3 rgb) {
    float y = dot(rgb, float3(0.2126, 0.7152, 0.0722));
    float cb = (rgb.b - y) / 1.8556;
    float cr = (rgb.r - y) / 1.5748;
    return float3(y, cb, cr);
}
float3 ycbcr_to_rgb(float3 ycc) {
    float r = ycc.x + 1.5748 * ycc.z;
    float g = ycc.x - 0.187324 * ycc.y - 0.468124 * ycc.z;
    float b = ycc.x + 1.8556 * ycc.y;
    return float3(r, g, b);
}
float3 rgb_to_hsl(float3 c) {
    float mx = max(c.r, max(c.g, c.b));
    float mn = min(c.r, min(c.g, c.b));
    float d = mx - mn;
    float l = 0.5 * (mx + mn);
    if (d < 1e-5) return float3(0.0, 0.0, l);
    float sat = l > 0.5 ? d / max(2.0 - mx - mn, 1e-5) : d / max(mx + mn, 1e-5);
    float h;
    if (mx == c.r) h = (c.g - c.b) / d + (c.g < c.b ? 6.0 : 0.0);
    else if (mx == c.g) h = (c.b - c.r) / d + 2.0;
    else h = (c.r - c.g) / d + 4.0;
    return float3(h / 6.0, saturate(sat), saturate(l));
}
float3 hsl_to_rgb(float3 q) {
    float h = frac(q.x) * 6.0;
    float sat = saturate(q.y);
    float l = saturate(q.z);
    float c = (1.0 - abs(2.0 * l - 1.0)) * sat;
    float x = c * (1.0 - abs(fmod(h, 2.0) - 1.0));
    float3 rgb;
    if (h < 1.0) rgb = float3(c, x, 0.0);
    else if (h < 2.0) rgb = float3(x, c, 0.0);
    else if (h < 3.0) rgb = float3(0.0, c, x);
    else if (h < 4.0) rgb = float3(0.0, x, c);
    else if (h < 5.0) rgb = float3(x, 0.0, c);
    else rgb = float3(c, 0.0, x);
    return rgb + (l - 0.5 * c);
}
float3 soft_light_ch(float3 b, float3 src) {
    float3 d = (b <= 0.25) ? (((16.0 * b - 12.0) * b + 4.0) * b) : sqrt(max(b, 0.0));
    return (src <= 0.5)
        ? (b - (1.0 - 2.0 * src) * b * (1.0 - b))
        : (b + (2.0 * src - 1.0) * (d - b));
}
float3 blend_rgb(uint mode, float3 b, float3 src) {
    if (mode == 1) return b * src;
    if (mode == 2) return 1.0 - (1.0 - b) * (1.0 - src);
    if (mode == 3) return (b < 0.5) ? (2.0 * b * src) : (1.0 - 2.0 * (1.0 - b) * (1.0 - src));
    if (mode == 4) return saturate(b + src);
    if (mode == 5) return soft_light_ch(b, src);
    return src;
}
float4 comp_ps(V i) : SV_Target {
    float2 uv = i.uv;
    float4 fg = t_fg.SampleLevel(s, uv, 0);
    float fg_a = saturate(fg.a);
    float3 c = fg_a > 1e-4 ? saturate(fg.rgb / fg_a) : float3(0.0, 0.0, 0.0);

    // 1. BT.709 YCbCr Chroma Key + spill suppression.
    float chroma_a = 1.0;
    if (p0.w != 0 && fg_a > 1e-4) {
        float3 ky = rgb_to_ycbcr(ckey.xyz);
        float3 py = rgb_to_ycbcr(c);
        float dist = length(py.yz - ky.yz);
        float sim = max(p1.y, 0.0);
        float sm = max(p1.z, 1e-4);
        chroma_a = smoothstep(sim, sim + sm, dist);
        float spill = p1.w * (1.0 - smoothstep(sim, sim + sm * 2.0, dist));
        if (spill > 0.0) {
            py.yz = lerp(py.yz, float2(0.0, 0.0), saturate(spill));
            c = saturate(ycbcr_to_rgb(py));
        }
    }

    // 2. 3D LUT trilinear lookup with half-texel offset.
    if (ckey.w >= 2.0 && mpar.w > 0.0) {
        float3 uvw = c * ((ckey.w - 1.0) / ckey.w) + (0.5 / ckey.w);
        float3 lc = t_lut.SampleLevel(s, uvw, 0).rgb;
        c = lerp(c, lc, saturate(mpar.w));
    }

    // 3. Curves 1D lookup (256x1 RGBA8: R, G, B, Master).
    if (flags.x > 0.5) {
        float cs = 255.0 / 256.0;
        float cb = 0.5 / 256.0;
        c.r = t_curve.SampleLevel(s, float2(c.r * cs + cb, 0.5), 0).r;
        c.g = t_curve.SampleLevel(s, float2(c.g * cs + cb, 0.5), 0).g;
        c.b = t_curve.SampleLevel(s, float2(c.b * cs + cb, 0.5), 0).b;
        c.r = t_curve.SampleLevel(s, float2(c.r * cs + cb, 0.5), 0).a;
        c.g = t_curve.SampleLevel(s, float2(c.g * cs + cb, 0.5), 0).a;
        c.b = t_curve.SampleLevel(s, float2(c.b * cs + cb, 0.5), 0).a;
    }

    // 4. Color Wheels: Lift, Gamma, Gain.
    if (flags.y > 0.5) {
        float3 lift  = wheels[0].rgb + wheels[0].a;
        float3 gamma = wheels[1].rgb + wheels[1].a;
        float3 gain  = wheels[2].rgb + wheels[2].a;
        c = saturate(c + lift * (1.0 - c));
        c = pow(max(c, 0.0), exp2(-gamma));
        c = saturate(c * (1.0 + gain));
    }

    // 5. 8-band HSL adjustment.
    if (flags.z > 0.5) {
        static const float BAND_H[8] = {
            0.0, 30.0 / 360.0, 60.0 / 360.0, 120.0 / 360.0,
            180.0 / 360.0, 210.0 / 360.0, 270.0 / 360.0, 330.0 / 360.0
        };
        float3 q = rgb_to_hsl(c);
        if (q.y > 0.001) {
            float dh = 0.0, ds = 0.0, dl = 0.0;
            float sat_gate = smoothstep(0.0, 0.08, q.y);
            [unroll]
            for (int k = 0; k < 8; k++) {
                float d = abs(q.x - BAND_H[k]);
                d = min(d, 1.0 - d);
                float w = (1.0 - smoothstep(0.0, 0.11, d)) * sat_gate;
                dh += hsl[k].x * w * (1.0 / 12.0);
                ds += hsl[k].y * w;
                dl += hsl[k].z * w * 0.5;
            }
            q.x = frac(q.x + dh + 1.0);
            q.y = saturate(q.y * (1.0 + ds));
            q.z = saturate(q.z + dl * (1.0 - abs(q.z * 2.0 - 1.0)));
            c = saturate(hsl_to_rgb(q));
        }
    }

    // 6. SDF Masks (Linear, Rect, Circle + feather + invert).
    float mask_a = 1.0;
    if (p0.y != 0) {
        float sn, cn;
        sincos(-mpar.x, sn, cn);
        float2 d = uv - mbox.xy;
        float2 p = float2(d.x * cn - d.y * sn, d.x * sn + d.y * cn);
        float f = max(mpar.y * 0.5, 1e-4);
        if (p0.y == 1) {
            mask_a = smoothstep(-f, f, p.x);
        } else if (p0.y == 2) {
            float2 b = max(mbox.zw, 1e-4);
            float2 q = abs(p) - b;
            float sd = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0);
            mask_a = smoothstep(f, -f, sd);
        } else if (p0.y == 3) {
            float2 b = max(mbox.zw, 1e-4);
            float sd = (length(p / b) - 1.0) * min(b.x, b.y);
            mask_a = smoothstep(f, -f, sd);
        }
        if (p0.z != 0) mask_a = 1.0 - mask_a;
    }

    // 7. Composite fg over base with blend mode (premultiplied alpha).
    float sa = saturate(fg_a * p1.x * mask_a * chroma_a);
    if (flags.w < 0.5) return float4(saturate(c * sa), sa);
    float4 base = t_base.SampleLevel(s, uv, 0);
    float ba = saturate(base.a);
    float3 bc = ba > 1e-4 ? saturate(base.rgb / ba) : float3(0.0, 0.0, 0.0);
    float3 blended = saturate(blend_rgb(p0.x, bc, c));
    float3 out_rgb = (1.0 - sa) * (bc * ba) + (1.0 - ba) * (c * sa) + (ba * sa) * blended;
    float out_a = sa + ba * (1.0 - sa);
    return float4(saturate(out_rgb), saturate(out_a));
})";

struct CompCb {
    uint32_t blend, mask_kind, mask_invert, chroma_on;
    float opacity, chroma_sim, chroma_smooth, chroma_spill;
    float mask_x, mask_y, mask_w, mask_h;
    float mask_angle, mask_feather, aspect, lut_strength;
    float chroma_r, chroma_g, chroma_b, lut_size;
    float has_curve, has_wheels, has_hsl, has_base;
    float wheels[12];
    float hsl[32];
};
static_assert(sizeof(CompCb) == 272 && (sizeof(CompCb) % 16) == 0, "CompCb must match HLSL cbuffer layout");

static int32_t ensure_comp_shader() {
    if (g_comp_ps && g_comp_cb) return FC_OK;
    HRESULT hr = S_OK;
    if (!g_comp_ps) {
        HMODULE lib = LoadLibraryExW(L"d3dcompiler_47.dll", nullptr, LOAD_LIBRARY_SEARCH_SYSTEM32);
        if (!lib) return fail("d3dcompiler_47", HRESULT_FROM_WIN32(GetLastError()));
        auto compile = (pD3DCompile)(void*)GetProcAddress(lib, "D3DCompile");
        hr = compile ? S_OK : E_FAIL;
        if (SUCCEEDED(hr)) {
            Com<ID3DBlob> cp, err;
            hr = compile(COMP_SHADER, sizeof COMP_SHADER - 1, nullptr, nullptr, nullptr, "comp_ps", "ps_5_0", 0, 0, cp.put(), err.put());
            if (SUCCEEDED(hr)) hr = g_dev->CreatePixelShader(cp->GetBufferPointer(), cp->GetBufferSize(), nullptr, g_comp_ps.put());
        }
        FreeLibrary(lib);
        if (FAILED(hr)) return fail("comp shader", hr);
    }
    if (!g_comp_cb) {
        D3D11_BUFFER_DESC b{sizeof(CompCb), D3D11_USAGE_DYNAMIC, D3D11_BIND_CONSTANT_BUFFER, D3D11_CPU_ACCESS_WRITE, 0, 0};
        if (FAILED(hr = g_dev->CreateBuffer(&b, nullptr, g_comp_cb.put()))) return fail("comp buffer", hr);
    }
    return FC_OK;
}

FC_API int32_t fc_lut3d_create(const uint8_t* rgba, uint32_t size, uint64_t* tex) {
    if (!tex) return FC_FAIL;
    *tex = 0;
    if (!g_dev) return FC_LOST;
    if (!rgba || size < 2 || size > 65) return FC_FAIL;
    D3D11_TEXTURE3D_DESC d{};
    d.Width = size;
    d.Height = size;
    d.Depth = size;
    d.MipLevels = 1;
    d.Format = DXGI_FORMAT_R8G8B8A8_UNORM;
    d.Usage = D3D11_USAGE_IMMUTABLE;
    d.BindFlags = D3D11_BIND_SHADER_RESOURCE;
    D3D11_SUBRESOURCE_DATA sd{rgba, size * 4, size * size * 4};
    Com<ID3D11Texture3D> t;
    Com<ID3D11ShaderResourceView> srv;
    HRESULT hr = g_dev->CreateTexture3D(&d, &sd, t.put());
    if (SUCCEEDED(hr)) hr = g_dev->CreateShaderResourceView(t.p, nullptr, srv.put());
    if (FAILED(hr)) return fail("lut3d", hr);
    Lock l(g_slot_lock);
    for (uint32_t i = 0; i < LUT_SLOTS; i++) {
        LutSlot& s = g_lut_slots[i];
        if (s.used) continue;
        s.used = true; s.size = size;
        s.t = std::move(t); s.srv = std::move(srv);
        *tex = ((uint64_t)s.gen << 32) | LUT_TAG | (i + 1);
        return FC_OK;
    }
    return FC_BUSY;
}

FC_API int32_t fc_lut3d_free(uint64_t tex) {
    if (!g_dev) return FC_LOST;
    Com<ID3D11Texture3D> t;
    Com<ID3D11ShaderResourceView> srv;
    {
        Lock l(g_slot_lock);
        LutSlot* s = find_lut(tex);
        if (!s) return FC_BAD_HANDLE;
        s->used = false; s->size = 0; s->gen++;
        t = std::move(s->t); srv = std::move(s->srv);
    }
    GpuLock g;
    srv.reset();
    t.reset();
    return FC_OK;
}

FC_API int32_t fc_comp_apply(uint64_t base_tex, uint64_t fg_tex, uint32_t w, uint32_t h, const FcCompParams* p, uint64_t* out_tex) {
    if (!out_tex) return FC_FAIL;
    *out_tex = 0;
    if (!g_dev) return FC_LOST;
    if (!p || !w || !h || w > 4096 || h > 4096) return FC_FAIL;

    Com<ID3D11ShaderResourceView> base_srv, fg_srv, lut_srv, curve_srv;
    uint32_t lut_size = 0;
    {
        Lock l(g_slot_lock);
        Slot* fg = find(fg_tex);
        if (!fg) return FC_BAD_HANDLE;
        fg_srv = fg->a;
        if (base_tex) {
            Slot* bs = find(base_tex);
            if (!bs) return FC_BAD_HANDLE;
            base_srv = bs->a;
        }
        if (p->lut_tex) {
            LutSlot* ls = find_lut(p->lut_tex);
            if (!ls) return FC_BAD_HANDLE;
            lut_srv = ls->srv;
            lut_size = ls->size;
        }
        if (p->curve_tex) {
            Slot* cs = find(p->curve_tex);
            if (!cs) return FC_BAD_HANDLE;
            curve_srv = cs->a;
        }
    }

    int32_t dst = fx_acquire(w, h);
    if (dst < 0) return FC_BUSY;

    CompCb cb{};
    cb.blend = p->blend;
    cb.mask_kind = p->mask_kind;
    cb.mask_invert = p->mask_invert ? 1u : 0u;
    cb.chroma_on = p->chroma_on ? 1u : 0u;
    cb.opacity = p->opacity < 0.f ? 0.f : (p->opacity > 1.f ? 1.f : p->opacity);
    cb.chroma_sim = p->chroma_sim;
    cb.chroma_smooth = p->chroma_smooth;
    cb.chroma_spill = p->chroma_spill;
    cb.mask_x = p->mask_x;
    cb.mask_y = p->mask_y;
    cb.mask_w = p->mask_w;
    cb.mask_h = p->mask_h;
    cb.mask_angle = p->mask_angle;
    cb.mask_feather = p->mask_feather;
    cb.aspect = (float)w / (float)h;
    cb.lut_strength = p->lut_strength;
    cb.chroma_r = ((p->chroma_color >> 16) & 255) / 255.f;
    cb.chroma_g = ((p->chroma_color >> 8) & 255) / 255.f;
    cb.chroma_b = (p->chroma_color & 255) / 255.f;
    cb.lut_size = lut_srv ? (float)lut_size : 0.f;
    cb.has_curve = curve_srv ? 1.f : 0.f;
    cb.has_base = base_srv ? 1.f : 0.f;
    bool any_wheels = false;
    for (int i = 0; i < 12; i++) { cb.wheels[i] = p->wheels[i]; if (p->wheels[i] != 0.f) any_wheels = true; }
    cb.has_wheels = any_wheels ? 1.f : 0.f;
    bool any_hsl = false;
    for (int b = 0; b < 8; b++) {
        cb.hsl[b * 4 + 0] = p->hsl[b * 3 + 0];
        cb.hsl[b * 4 + 1] = p->hsl[b * 3 + 1];
        cb.hsl[b * 4 + 2] = p->hsl[b * 3 + 2];
        cb.hsl[b * 4 + 3] = 0.f;
        if (p->hsl[b * 3 + 0] != 0.f || p->hsl[b * 3 + 1] != 0.f || p->hsl[b * 3 + 2] != 0.f) any_hsl = true;
    }
    cb.has_hsl = any_hsl ? 1.f : 0.f;

    HRESULT hr = S_OK;
    int32_t sh_err = FC_OK;
    {
        GpuLock g;
        sh_err = ensure_comp_shader();
        if (sh_err == FC_OK) {
            D3D11_MAPPED_SUBRESOURCE m;
            hr = g_ctx->Map(g_comp_cb.p, 0, D3D11_MAP_WRITE_DISCARD, 0, &m);
            if (SUCCEEDED(hr)) {
                memcpy(m.pData, &cb, sizeof cb);
                g_ctx->Unmap(g_comp_cb.p, 0);
                D3D11_VIEWPORT vp{0, 0, (float)w, (float)h, 0, 1};
                g_ctx->OMSetRenderTargets(1, &g_fx_pool[dst].rtv.p, nullptr);
                g_ctx->RSSetViewports(1, &vp);
                g_ctx->RSSetState(g_rast.p);
                g_ctx->OMSetBlendState(nullptr, nullptr, ~0u);
                g_ctx->IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
                g_ctx->IASetInputLayout(nullptr);
                g_ctx->VSSetShader(g_fx_vs.p, nullptr, 0);
                g_ctx->PSSetShader(g_comp_ps.p, nullptr, 0);
                g_ctx->PSSetConstantBuffers(0, 1, &g_comp_cb.p);
                g_ctx->PSSetSamplers(0, 1, &g_samp.p);
                ID3D11ShaderResourceView* srvs[4] = {base_srv.p, fg_srv.p, lut_srv.p, curve_srv.p};
                g_ctx->PSSetShaderResources(0, 4, srvs);
                g_ctx->Draw(3, 0);
                ID3D11ShaderResourceView* none[4] = {};
                g_ctx->PSSetShaderResources(0, 4, none);
                g_ctx->OMSetRenderTargets(0, nullptr, nullptr);
            }
        }
    }
    if (sh_err != FC_OK) { fx_release(dst); return sh_err; }
    if (FAILED(hr)) { fx_release(dst); return fail("comp", hr); }
    *out_tex = tex_add_fx(g_fx_pool[dst].t, g_fx_pool[dst].srv, {}, dst);
    if (!*out_tex) { fx_release(dst); return FC_BUSY; }
    return FC_OK;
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
    if (!g_dev) return FC_LOST;
    Com<ID3D11Texture2D> t;
    { Lock l(g_slot_lock); if (Slot* s = find(tex)) t = s->t; }
    if (!t) return FC_BAD_HANDLE;
    D3D11_TEXTURE2D_DESC d;
    t->GetDesc(&d);
    if (d.Format != DXGI_FORMAT_B8G8R8A8_UNORM || len != (size_t)d.Width * d.Height * 4) return FC_FAIL;
    GpuLock g;
    if (!g_stage || g_stage_w != d.Width || g_stage_h != d.Height || g_stage_fmt != d.Format) {
        g_stage.reset();
        g_stage_w = g_stage_h = 0;
        g_stage_fmt = DXGI_FORMAT_UNKNOWN;
        D3D11_TEXTURE2D_DESC sd{d.Width, d.Height, 1, 1, d.Format, {1, 0}, D3D11_USAGE_STAGING, 0, D3D11_CPU_ACCESS_READ, 0};
        HRESULT hr = g_dev->CreateTexture2D(&sd, nullptr, g_stage.put());
        if (FAILED(hr)) return fail("texture", hr);
        g_stage_w = d.Width;
        g_stage_h = d.Height;
        g_stage_fmt = d.Format;
    }
    g_ctx->CopyResource(g_stage.p, t.p);
    D3D11_MAPPED_SUBRESOURCE m;
    HRESULT hr = g_ctx->Map(g_stage.p, 0, D3D11_MAP_READ, 0, &m);
    if (FAILED(hr)) return fail("texture read", hr);
    for (uint32_t y = 0; y < d.Height; y++) memcpy(out + (size_t)y * d.Width * 4, (uint8_t*)m.pData + (size_t)y * m.RowPitch, d.Width * 4);
    g_ctx->Unmap(g_stage.p, 0);
    return FC_OK;
}

static D2D1_COLOR_F d2d_color(uint32_t c) {
    return D2D1_COLOR_F{(c & 255) / 255.f, ((c >> 8) & 255) / 255.f, ((c >> 16) & 255) / 255.f, ((c >> 24) & 255) / 255.f};
}

// Draws a layout on a texture of its own, `left` pixels in from its side.
// When hl_start < hl_end (UTF-16 indices), draws in text_color with [hl_start..hl_end) in hl_color (premultiplied RGBA).
static int32_t raster(IDWriteTextLayout* lay, float left, float scale, uint32_t w, uint32_t h, uint64_t* tex,
    uint32_t text_color = 0xFFFF'FFFF, size_t hl_start = 0, size_t hl_end = 0, uint32_t hl_color = 0) {
    HRESULT hr;
    D3D11_TEXTURE2D_DESC d{w, h, 1, 1, DXGI_FORMAT_B8G8R8A8_UNORM, {1, 0}, D3D11_USAGE_DEFAULT,
        D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE, 0, 0};
    Com<ID3D11Texture2D> t;
    Com<ID3D11ShaderResourceView> v;
    Com<IDXGISurface> surf;
    if (FAILED(hr = g_dev->CreateTexture2D(&d, nullptr, t.put()))) return fail("text texture", hr);
    if (FAILED(hr = g_dev->CreateShaderResourceView(t.p, nullptr, v.put()))) return fail("text view", hr);
    if (FAILED(hr = t.as(surf))) return fail("text surface", hr);
    {
        // Keep every D2D object's lifetime inside GpuLock so rt/brush Release() cannot invert lock order (D2D -> D3D11 vs D3D11 -> D2D).
        GpuLock g;
        Com<ID2D1RenderTarget> rt;
        Com<ID2D1SolidColorBrush> br, br_hl;
        D2D1_RENDER_TARGET_PROPERTIES p{D2D1_RENDER_TARGET_TYPE_DEFAULT, {DXGI_FORMAT_B8G8R8A8_UNORM, D2D1_ALPHA_MODE_PREMULTIPLIED},
            96, 96, D2D1_RENDER_TARGET_USAGE_NONE, D2D1_FEATURE_LEVEL_DEFAULT};
        if (FAILED(hr = g_d2d->CreateDxgiSurfaceRenderTarget(surf.p, &p, rt.put()))) return fail("text target", hr);
        bool hl = hl_start < hl_end;
        D2D1_COLOR_F main_col = hl ? d2d_color(text_color) : D2D1_COLOR_F{1, 1, 1, 1}, clear{0, 0, 0, 0};
        if (FAILED(hr = rt->CreateSolidColorBrush(&main_col, nullptr, br.put()))) return fail("text brush", hr);
        if (hl) {
            D2D1_COLOR_F hc = d2d_color(hl_color);
            if (FAILED(hr = rt->CreateSolidColorBrush(&hc, nullptr, br_hl.put()))) return fail("text hl brush", hr);
            lay->SetDrawingEffect(br_hl.p, DWRITE_TEXT_RANGE{(UINT32)hl_start, (UINT32)(hl_end - hl_start)});
        }
        rt->SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        D2D1_MATRIX_3X2_F m{};
        m._11 = m._22 = scale;
        rt->BeginDraw();
        rt->Clear(&clear);
        rt->SetTransform(&m);
        rt->DrawTextLayout(D2D1_POINT_2F{left, 0}, lay, br.p, D2D1_DRAW_TEXT_OPTIONS_NONE);
        hr = rt->EndDraw();
        if (hl) lay->SetDrawingEffect(nullptr, DWRITE_TEXT_RANGE{(UINT32)hl_start, (UINT32)(hl_end - hl_start)});
        if (FAILED(hr)) return fail("text draw", hr);
    }
    *tex = tex_add(t, v, {});
    return *tex ? FC_OK : FC_BUSY;
}
static HRESULT layout_ex(const std::wstring& s, const std::wstring& font, float px, float max_w, bool bold, bool italic, Com<IDWriteTextLayout>& lay) {
    Com<IDWriteTextFormat> f;
    const wchar_t* name = font.empty() ? L"Segoe UI" : font.c_str();
    IDWriteFontCollection* coll = nullptr;
    if (!font.empty() && g_custom_fonts) {
        UINT32 idx = 0; BOOL exists = FALSE;
        if (SUCCEEDED(g_custom_fonts->FindFamilyName(name, &idx, &exists)) && exists) coll = g_custom_fonts.p;
    }
    HRESULT hr = g_dw->CreateTextFormat(name, coll, bold ? DWRITE_FONT_WEIGHT_BOLD : DWRITE_FONT_WEIGHT_NORMAL,
        italic ? DWRITE_FONT_STYLE_ITALIC : DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, px, L"vi-VN", f.put());
    return FAILED(hr) ? hr : g_dw->CreateTextLayout(s.data(), (UINT32)s.size(), f.p, max_w, 4096, lay.put());
}
static uint32_t texels(float x) { return x < 1 ? 1 : x > 4096 ? 4096 : (uint32_t)ceilf(x); }

static void collect_font_names(IDWriteFontCollection* coll, std::set<std::string>& names) {
    if (!coll) return;
    UINT32 n = coll->GetFontFamilyCount();
    for (UINT32 i = 0; i < n; i++) {
        Com<IDWriteFontFamily> fam;
        Com<IDWriteLocalizedStrings> fn;
        if (FAILED(coll->GetFontFamily(i, fam.put())) || FAILED(fam->GetFamilyNames(fn.put()))) continue;
        UINT32 idx = 0; BOOL exists = FALSE;
        if (FAILED(fn->FindLocaleName(L"en-us", &idx, &exists)) || !exists) idx = 0;
        UINT32 len = 0;
        if (FAILED(fn->GetStringLength(idx, &len)) || len == 0) continue;
        std::wstring w(len + 1, 0);
        if (FAILED(fn->GetString(idx, w.data(), len + 1))) continue;
        w.resize(len);
        int need = WideCharToMultiByte(CP_UTF8, 0, w.data(), (int)w.size(), nullptr, 0, nullptr, nullptr);
        if (need <= 0) continue;
        std::string u(need, 0);
        WideCharToMultiByte(CP_UTF8, 0, w.data(), (int)w.size(), u.data(), need, nullptr, nullptr);
        names.insert(std::move(u));
    }
}

FC_API size_t fc_fonts_list(char* out, size_t cap) {
    if (!g_dw || !out || !cap) return 0;
    std::set<std::string> names;
    Com<IDWriteFontCollection> sys;
    if (SUCCEEDED(g_dw->GetSystemFontCollection(sys.put(), FALSE))) collect_font_names(sys.p, names);
    collect_font_names(g_custom_fonts.p, names);
    size_t pos = 0;
    for (const std::string& s : names) {
        size_t need = s.size() + (pos ? 1 : 0);
        if (pos + need > cap) break;
        if (pos) out[pos++] = '\n';
        memcpy(out + pos, s.data(), s.size());
        pos += s.size();
    }
    return pos;
}

FC_API int32_t fc_fonts_load(const char* dir, size_t len) {
    if (!g_dw) return FC_FAIL;
    Com<IDWriteFactory5> dw5;
    if (FAILED(g_dw.as(dw5))) return FC_UNSUPPORTED;
    Com<IDWriteFontSetBuilder1> builder;
    if (FAILED(dw5->CreateFontSetBuilder(builder.put()))) return FC_FAIL;
    std::wstring base = widen(dir, len);
    while (!base.empty() && (base.back() == L'\\' || base.back() == L'/')) base.pop_back();
    int32_t count = 0;
    const wchar_t* pats[2] = {L"\\*.ttf", L"\\*.otf"};
    for (const wchar_t* pat : pats) {
        WIN32_FIND_DATAW fd{};
        HANDLE h = FindFirstFileW((base + pat).c_str(), &fd);
        if (h == INVALID_HANDLE_VALUE) continue;
        do {
            if (fd.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) continue;
            std::wstring full = base + L"\\" + fd.cFileName;
            Com<IDWriteFontFile> ff;
            if (SUCCEEDED(dw5->CreateFontFileReference(full.c_str(), nullptr, ff.put())) && SUCCEEDED(builder->AddFontFile(ff.p))) count++;
        } while (FindNextFileW(h, &fd));
        FindClose(h);
    }
    if (count == 0) { g_custom_fonts.reset(); return 0; }
    Com<IDWriteFontSet> set;
    Com<IDWriteFontCollection1> coll;
    if (FAILED(builder->CreateFontSet(set.put())) || FAILED(dw5->CreateFontCollectionFromFontSet(set.p, coll.put()))) return FC_FAIL;
    g_custom_fonts = std::move(coll);
    return count;
}

FC_API int32_t fc_text_raster(const char* text, size_t len, float px, uint64_t* tex, uint32_t* w, uint32_t* h) {
    Com<IDWriteTextLayout> lay;
    HRESULT hr = layout_ex(widen(text, len), L"", px, 4096, false, false, lay);
    if (FAILED(hr)) return fail("text layout", hr);
    lay->SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
    DWRITE_TEXT_METRICS m;
    lay->GetMetrics(&m);
    *w = texels(ceilf(m.widthIncludingTrailingWhitespace) + 2);
    *h = texels(m.height);
    return raster(lay.p, 1, 1, *w, *h, tex);
}

// A layout of several lines, and how far to the right it is drawn on its texture. Letters may lean out of their box.
// flags: bit 0 = bold, bit 1 = italic, bits 2..3 = align (0 center, 1 left, 2 right).
static HRESULT lines_ex(const std::wstring& s, const std::wstring& font, float px, float max_w, uint32_t flags,
    Com<IDWriteTextLayout>& lay, DWRITE_TEXT_METRICS& m, float& left) {
    bool bold = (flags & 1) != 0, italic = (flags & 2) != 0;
    uint32_t align = (flags >> 2) & 3;
    HRESULT hr = layout_ex(s, font, px, max_w, bold, italic, lay);
    if (FAILED(hr)) return hr;
    if (align == 0) lay->SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER);
    else if (align == 2) lay->SetTextAlignment(DWRITE_TEXT_ALIGNMENT_TRAILING);
    hr = lay->GetMetrics(&m);
    left = ceilf(px * (italic ? 0.18f : 0.1f)) - m.left;
    return hr;
}
FC_API int32_t fc_title_raster(const char* text, size_t len, const char* font, size_t font_len, float px, float max_w, float scale, uint32_t flags,
    uint32_t text_color, size_t hl_start, size_t hl_end, uint32_t hl_color, uint64_t* tex, uint32_t* w, uint32_t* h) {
    Com<IDWriteTextLayout> lay;
    DWRITE_TEXT_METRICS m;
    float left;
    HRESULT hr = lines_ex(widen(text, len), font && font_len ? widen(font, font_len) : L"", px, max_w, flags, lay, m, left);
    if (FAILED(hr)) return fail("text layout", hr);
    *w = texels((m.width + 2 * (left + m.left)) * scale);
    *h = texels(m.height * scale);
    size_t u16_a = 0, u16_b = 0;
    if (hl_start < hl_end && hl_start < len) {
        size_t b = hl_end < len ? hl_end : len;
        u16_a = widen(text, hl_start).size();
        u16_b = widen(text, b).size();
    }
    return raster(lay.p, left, scale, *w, *h, tex, text_color, u16_a, u16_b, hl_color);
}
FC_API int32_t fc_title_caret(const char* text, size_t len, const char* font, size_t font_len, float px, float max_w, uint32_t flags, size_t at, float* x, float* y, float* h) {
    Com<IDWriteTextLayout> lay;
    DWRITE_TEXT_METRICS m;
    DWRITE_HIT_TEST_METRICS hit;
    float left;
    HRESULT hr = lines_ex(widen(text, len), font && font_len ? widen(font, font_len) : L"", px, max_w, flags, lay, m, left);
    if (SUCCEEDED(hr)) hr = lay->HitTestTextPosition((UINT32)widen(text, at < len ? at : len).size(), FALSE, x, y, &hit);
    if (FAILED(hr)) return fail("caret", hr);
    *x += left;
    *h = hit.height;
    return FC_OK;
}
FC_API size_t fc_title_index(const char* text, size_t len, const char* font, size_t font_len, float px, float max_w, uint32_t flags, float x, float y) {
    std::wstring s = widen(text, len);
    Com<IDWriteTextLayout> lay;
    DWRITE_TEXT_METRICS m;
    DWRITE_HIT_TEST_METRICS hit;
    BOOL after = FALSE, in = FALSE;
    float left;
    if (FAILED(lines_ex(s, font && font_len ? widen(font, font_len) : L"", px, max_w, flags, lay, m, left)) || FAILED(lay->HitTestPoint(x - left, y, &after, &in, &hit))) return len;
    size_t n = hit.textPosition + (after ? hit.length : 0);
    if (n >= s.size()) return len;
    return n ? (size_t)WideCharToMultiByte(CP_UTF8, 0, s.data(), (int)n, nullptr, 0, nullptr, nullptr) : 0;
}

FC_API int32_t fc_lines_raster(const char* text, size_t len, float px, float max_w, float scale, uint32_t kind, uint64_t* tex, uint32_t* w, uint32_t* h) {
    return fc_title_raster(text, len, "", 0, px, max_w, scale, kind == 1 ? 1u : (1u << 2), 0xFFFF'FFFF, 0, 0, 0, tex, w, h);
}
FC_API int32_t fc_lines_caret(const char* text, size_t len, float px, float max_w, uint32_t kind, size_t at, float* x, float* y, float* h) {
    return fc_title_caret(text, len, "", 0, px, max_w, kind == 1 ? 1u : (1u << 2), at, x, y, h);
}
FC_API size_t fc_lines_index(const char* text, size_t len, float px, float max_w, uint32_t kind, float x, float y) {
    return fc_title_index(text, len, "", 0, px, max_w, kind == 1 ? 1u : (1u << 2), x, y);
}

FC_API int32_t fc_logo_raster(uint32_t size, uint64_t* tex) {
    *tex = 0;
    if (size < 16 || size > 1024 || !g_dev || !g_d2d) return FC_FAIL;
    HRESULT hr;
    D3D11_TEXTURE2D_DESC d{size, size, 1, 1, DXGI_FORMAT_B8G8R8A8_UNORM, {1, 0}, D3D11_USAGE_DEFAULT,
        D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE, 0, 0};
    Com<ID3D11Texture2D> t;
    Com<ID3D11ShaderResourceView> v;
    Com<IDXGISurface> surf;
    if (FAILED(hr = g_dev->CreateTexture2D(&d, nullptr, t.put()))) return fail("logo tex", hr);
    if (FAILED(hr = g_dev->CreateShaderResourceView(t.p, nullptr, v.put()))) return fail("logo view", hr);
    if (FAILED(hr = t.as(surf))) return fail("logo surf", hr);
    {
        GpuLock g;
        Com<ID2D1RenderTarget> rt;
        D2D1_RENDER_TARGET_PROPERTIES p{D2D1_RENDER_TARGET_TYPE_DEFAULT, {DXGI_FORMAT_B8G8R8A8_UNORM, D2D1_ALPHA_MODE_PREMULTIPLIED},
            96, 96, D2D1_RENDER_TARGET_USAGE_NONE, D2D1_FEATURE_LEVEL_DEFAULT};
        if (FAILED(hr = g_d2d->CreateDxgiSurfaceRenderTarget(surf.p, &p, rt.put()))) return fail("logo rt", hr);
        rt->SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        float s = (float)size, h = s * 0.5f;
        auto pt = [&](float nx, float ny) { return D2D1_POINT_2F{h + nx * h, h + ny * h}; };
        // Background gradient + gold rim + play triangle + diagonal cut slit + spark line.
        D2D1_GRADIENT_STOP bg_stops[2] = {{0.f, {38/255.f, 34/255.f, 30/255.f, 1.f}}, {1.f, {19/255.f, 17/255.f, 15/255.f, 1.f}}};
        D2D1_GRADIENT_STOP gold_stops[2] = {{0.f, {252/255.f, 224/255.f, 120/255.f, 1.f}}, {1.f, {220/255.f, 156/255.f, 34/255.f, 1.f}}};
        Com<ID2D1GradientStopCollection> bg_sc, gold_sc;
        Com<ID2D1LinearGradientBrush> bg_br, gold_br;
        Com<ID2D1SolidColorBrush> rim_br, slit_br, spark_br;
        Com<ID2D1PathGeometry> tri;
        Com<ID2D1GeometrySink> sink;
        Com<ID2D1StrokeStyle> round_cap;
        D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES lp_bg{pt(0, -0.9f), pt(0, 0.9f)};
        D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES lp_gold{pt(-0.4f, -0.45f), pt(0.5f, 0.45f)};
        if (FAILED(hr = rt->CreateGradientStopCollection(bg_stops, 2, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP, bg_sc.put()))) return fail("logo stops", hr);
        if (FAILED(hr = rt->CreateLinearGradientBrush(&lp_bg, nullptr, bg_sc.p, bg_br.put()))) return fail("logo bg", hr);
        if (FAILED(hr = rt->CreateGradientStopCollection(gold_stops, 2, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP, gold_sc.put()))) return fail("logo gstops", hr);
        if (FAILED(hr = rt->CreateLinearGradientBrush(&lp_gold, nullptr, gold_sc.p, gold_br.put()))) return fail("logo gold", hr);
        D2D1_COLOR_F c_rim{224/255.f, 180/255.f, 58/255.f, 0.72f}, c_slit{24/255.f, 21/255.f, 19/255.f, 1.f}, c_spark{1.f, 0.97f, 0.86f, 0.95f}, clear{0, 0, 0, 0};
        if (FAILED(hr = rt->CreateSolidColorBrush(&c_rim, nullptr, rim_br.put()))) return fail("logo rim", hr);
        if (FAILED(hr = rt->CreateSolidColorBrush(&c_slit, nullptr, slit_br.put()))) return fail("logo slit", hr);
        if (FAILED(hr = rt->CreateSolidColorBrush(&c_spark, nullptr, spark_br.put()))) return fail("logo spark", hr);
        D2D1_STROKE_STYLE_PROPERTIES sp{}; sp.startCap = sp.endCap = D2D1_CAP_STYLE_ROUND; sp.lineJoin = D2D1_LINE_JOIN_ROUND;
        if (FAILED(hr = g_d2d->CreateStrokeStyle(&sp, nullptr, 0, round_cap.put()))) return fail("logo stroke", hr);
        if (FAILED(hr = g_d2d->CreatePathGeometry(tri.put())) || FAILED(hr = tri->Open(sink.put()))) return fail("logo path", hr);
        sink->BeginFigure(pt(-0.34f, -0.46f), D2D1_FIGURE_BEGIN_FILLED);
        sink->AddLine(pt(0.50f, 0.0f));
        sink->AddLine(pt(-0.34f, 0.46f));
        sink->EndFigure(D2D1_FIGURE_END_CLOSED);
        sink->Close();
        D2D1_ROUNDED_RECT rr{{s * 0.05f, s * 0.05f, s * 0.95f, s * 0.95f}, s * 0.22f, s * 0.22f};
        rt->BeginDraw();
        rt->Clear(&clear);
        rt->FillRoundedRectangle(&rr, bg_br.p);
        rt->DrawRoundedRectangle(&rr, rim_br.p, s * 0.028f);
        rt->FillGeometry(tri.p, gold_br.p);
        rt->DrawGeometry(tri.p, gold_br.p, s * 0.045f, round_cap.p);
        rt->DrawLine(pt(-0.52f, 0.44f), pt(0.56f, -0.46f), slit_br.p, s * 0.115f, round_cap.p);
        rt->DrawLine(pt(-0.44f, 0.37f), pt(0.48f, -0.39f), spark_br.p, s * 0.032f, round_cap.p);
        if (FAILED(hr = rt->EndDraw())) return fail("logo draw", hr);
    }
    *tex = tex_add(t, v, {});
    return *tex ? FC_OK : FC_BUSY;
}

FC_API int32_t fc_sticker_raster(uint32_t id, uint32_t size, FcFrame* out) {
    *out = {};
    if (id >= 16 || size < 32 || size > 1024 || !g_dev || !g_d2d || !g_dw) return FC_FAIL;
    HRESULT hr;
    D3D11_TEXTURE2D_DESC d{size, size, 1, 1, DXGI_FORMAT_B8G8R8A8_UNORM, {1, 0}, D3D11_USAGE_DEFAULT,
        D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE, 0, 0};
    Com<ID3D11Texture2D> t;
    Com<ID3D11ShaderResourceView> v;
    Com<IDXGISurface> surf;
    if (FAILED(hr = g_dev->CreateTexture2D(&d, nullptr, t.put()))) return fail("sticker tex", hr);
    if (FAILED(hr = g_dev->CreateShaderResourceView(t.p, nullptr, v.put()))) return fail("sticker view", hr);
    if (FAILED(hr = t.as(surf))) return fail("sticker surf", hr);
    {
    GpuLock g;
    Com<ID2D1RenderTarget> rt;
    D2D1_RENDER_TARGET_PROPERTIES p{D2D1_RENDER_TARGET_TYPE_DEFAULT, {DXGI_FORMAT_B8G8R8A8_UNORM, D2D1_ALPHA_MODE_PREMULTIPLIED},
        96, 96, D2D1_RENDER_TARGET_USAGE_NONE, D2D1_FEATURE_LEVEL_DEFAULT};
    if (FAILED(hr = g_d2d->CreateDxgiSurfaceRenderTarget(surf.p, &p, rt.put()))) return fail("sticker rt", hr);
    rt->SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
    rt->SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
    float s = (float)size, h = s * 0.5f;
    auto pt = [&](float nx, float ny) { return D2D1_POINT_2F{h + nx * h, h + ny * h}; };
    auto brush = [&](float r, float gr, float b, float a = 1.f) {
        Com<ID2D1SolidColorBrush> br;
        D2D1_COLOR_F c{r, gr, b, a};
        rt->CreateSolidColorBrush(&c, nullptr, br.put());
        return br;
    };
    Com<ID2D1StrokeStyle> rcap;
    D2D1_STROKE_STYLE_PROPERTIES sp{}; sp.startCap = sp.endCap = D2D1_CAP_STYLE_ROUND; sp.lineJoin = D2D1_LINE_JOIN_ROUND;
    g_d2d->CreateStrokeStyle(&sp, nullptr, 0, rcap.put());
    auto poly = [&](const std::vector<D2D1_POINT_2F>& pts, ID2D1Brush* fill, ID2D1Brush* stroke, float sw) {
        Com<ID2D1PathGeometry> g0; Com<ID2D1GeometrySink> sk;
        if (FAILED(g_d2d->CreatePathGeometry(g0.put())) || FAILED(g0->Open(sk.put()))) return;
        sk->BeginFigure(pts[0], D2D1_FIGURE_BEGIN_FILLED);
        for (size_t i = 1; i < pts.size(); i++) sk->AddLine(pts[i]);
        sk->EndFigure(D2D1_FIGURE_END_CLOSED);
        sk->Close();
        if (fill) rt->FillGeometry(g0.p, fill);
        if (stroke && sw > 0) rt->DrawGeometry(g0.p, stroke, sw, rcap.p);
    };
    auto badge = [&](const wchar_t* txt, float r, float gr, float b) {
        auto bg = brush(r, gr, b), wh = brush(1, 1, 1), dk = brush(0.08f, 0.08f, 0.08f, 0.45f);
        D2D1_ROUNDED_RECT sh{{s * 0.09f, s * 0.28f, s * 0.93f, s * 0.76f}, s * 0.16f, s * 0.16f};
        D2D1_ROUNDED_RECT rr{{s * 0.07f, s * 0.25f, s * 0.91f, s * 0.73f}, s * 0.16f, s * 0.16f};
        rt->FillRoundedRectangle(&sh, dk.p);
        rt->FillRoundedRectangle(&rr, bg.p);
        rt->DrawRoundedRectangle(&rr, wh.p, s * 0.032f);
        Com<IDWriteTextFormat> fmt; Com<IDWriteTextLayout> lay;
        if (SUCCEEDED(g_dw->CreateTextFormat(L"Segoe UI", nullptr, DWRITE_FONT_WEIGHT_BLACK, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, s * 0.27f, L"en-US", fmt.put()))) {
            fmt->SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER);
            fmt->SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            if (SUCCEEDED(g_dw->CreateTextLayout(txt, (UINT32)wcslen(txt), fmt.p, s * 0.84f, s * 0.48f, lay.put()))) {
                rt->DrawTextLayout(D2D1_POINT_2F{s * 0.07f, s * 0.24f}, lay.p, wh.p, D2D1_DRAW_TEXT_OPTIONS_NONE);
            }
        }
    };

    D2D1_COLOR_F clear{0, 0, 0, 0};
    rt->BeginDraw();
    rt->Clear(&clear);
    auto wh = brush(1, 1, 1), dk = brush(0.10f, 0.09f, 0.08f);
    switch (id) {
    case 0: // Bold red arrow
        poly({pt(-0.78f, -0.22f), pt(0.08f, -0.22f), pt(0.08f, -0.52f), pt(0.82f, 0.0f), pt(0.08f, 0.52f), pt(0.08f, 0.22f), pt(-0.78f, 0.22f)},
            brush(1.0f, 0.23f, 0.19f).p, wh.p, s * 0.035f);
        break;
    case 1: { // Curved yellow callout arrow
        auto yl = brush(1.0f, 0.84f, 0.04f);
        Com<ID2D1PathGeometry> g0; Com<ID2D1GeometrySink> sk;
        if (SUCCEEDED(g_d2d->CreatePathGeometry(g0.put())) && SUCCEEDED(g0->Open(sk.put()))) {
            sk->BeginFigure(pt(-0.68f, -0.55f), D2D1_FIGURE_BEGIN_HOLLOW);
            sk->AddQuadraticBezier({pt(-0.65f, 0.42f), pt(0.45f, 0.36f)});
            sk->EndFigure(D2D1_FIGURE_END_OPEN); sk->Close();
            rt->DrawGeometry(g0.p, dk.p, s * 0.13f, rcap.p);
            rt->DrawGeometry(g0.p, yl.p, s * 0.085f, rcap.p);
        }
        poly({pt(0.24f, 0.04f), pt(0.76f, 0.36f), pt(0.24f, 0.66f)}, yl.p, dk.p, s * 0.028f);
        break;
    }
    case 2: { // Red emphasis ring
        D2D1_ELLIPSE el{pt(0, 0), s * 0.40f, s * 0.34f};
        rt->DrawEllipse(&el, wh.p, s * 0.095f);
        rt->DrawEllipse(&el, brush(1.0f, 0.20f, 0.18f).p, s * 0.062f);
        break;
    }
    case 3: { // Yellow highlight box
        D2D1_ROUNDED_RECT rr{{s * 0.08f, s * 0.18f, s * 0.92f, s * 0.82f}, s * 0.09f, s * 0.09f};
        rt->DrawRoundedRectangle(&rr, dk.p, s * 0.075f);
        rt->DrawRoundedRectangle(&rr, brush(1.0f, 0.84f, 0.04f).p, s * 0.045f);
        break;
    }
    case 4: { // 5-point gold star
        std::vector<D2D1_POINT_2F> pts;
        for (int i = 0; i < 10; i++) {
            float a = -1.5707963f + i * 0.6283185f;
            float rad = (i % 2 == 0) ? 0.82f : 0.36f;
            pts.push_back(pt(cosf(a) * rad, sinf(a) * rad));
        }
        poly(pts, brush(1.0f, 0.82f, 0.12f).p, wh.p, s * 0.032f);
        break;
    }
    case 5: { // Red heart
        Com<ID2D1PathGeometry> g0; Com<ID2D1GeometrySink> sk;
        if (SUCCEEDED(g_d2d->CreatePathGeometry(g0.put())) && SUCCEEDED(g0->Open(sk.put()))) {
            sk->BeginFigure(pt(0.0f, 0.72f), D2D1_FIGURE_BEGIN_FILLED);
            sk->AddBezier({pt(-0.92f, 0.18f), pt(-0.88f, -0.68f), pt(0.0f, -0.32f)});
            sk->AddBezier({pt(0.88f, -0.68f), pt(0.92f, 0.18f), pt(0.0f, 0.72f)});
            sk->EndFigure(D2D1_FIGURE_END_CLOSED); sk->Close();
            rt->FillGeometry(g0.p, brush(0.98f, 0.20f, 0.34f).p);
            rt->DrawGeometry(g0.p, wh.p, s * 0.032f, rcap.p);
        }
        break;
    }
    case 6: // Lightning bolt
        poly({pt(0.14f, -0.84f), pt(-0.52f, 0.06f), pt(-0.04f, 0.06f), pt(-0.18f, 0.84f), pt(0.54f, -0.10f), pt(0.06f, -0.10f)},
            brush(1.0f, 0.86f, 0.08f).p, dk.p, s * 0.036f);
        break;
    case 7: // Golden crown
        poly({pt(-0.74f, 0.46f), pt(-0.78f, -0.26f), pt(-0.34f, 0.06f), pt(0.0f, -0.52f), pt(0.34f, 0.06f), pt(0.78f, -0.26f), pt(0.74f, 0.46f)},
            brush(0.98f, 0.76f, 0.16f).p, wh.p, s * 0.03f);
        rt->FillEllipse(D2D1_ELLIPSE{pt(0, -0.52f), s * 0.045f, s * 0.045f}, brush(1.0f, 0.25f, 0.25f).p);
        break;
    case 8: { // Green checkmark
        D2D1_ELLIPSE el{pt(0, 0), s * 0.40f, s * 0.40f};
        rt->FillEllipse(&el, brush(0.20f, 0.78f, 0.35f).p);
        rt->DrawEllipse(&el, wh.p, s * 0.03f);
        rt->DrawLine(pt(-0.34f, 0.02f), pt(-0.08f, 0.30f), wh.p, s * 0.085f, rcap.p);
        rt->DrawLine(pt(-0.08f, 0.30f), pt(0.38f, -0.28f), wh.p, s * 0.085f, rcap.p);
        break;
    }
    case 9: { // Red X mark
        D2D1_ELLIPSE el{pt(0, 0), s * 0.40f, s * 0.40f};
        rt->FillEllipse(&el, brush(0.96f, 0.24f, 0.22f).p);
        rt->DrawEllipse(&el, wh.p, s * 0.03f);
        rt->DrawLine(pt(-0.30f, -0.30f), pt(0.30f, 0.30f), wh.p, s * 0.085f, rcap.p);
        rt->DrawLine(pt(0.30f, -0.30f), pt(-0.30f, 0.30f), wh.p, s * 0.085f, rcap.p);
        break;
    }
    case 10: // Warning triangle
        poly({pt(0.0f, -0.78f), pt(0.80f, 0.66f), pt(-0.80f, 0.66f)}, brush(1.0f, 0.76f, 0.05f).p, dk.p, s * 0.04f);
        rt->DrawLine(pt(0, -0.32f), pt(0, 0.20f), dk.p, s * 0.075f, rcap.p);
        rt->FillEllipse(D2D1_ELLIPSE{pt(0, 0.44f), s * 0.045f, s * 0.045f}, dk.p);
        break;
    case 11: { // Speech bubble
        D2D1_ROUNDED_RECT rr{{s * 0.09f, s * 0.14f, s * 0.91f, s * 0.68f}, s * 0.16f, s * 0.16f};
        rt->FillRoundedRectangle(&rr, wh.p);
        rt->DrawRoundedRectangle(&rr, dk.p, s * 0.038f);
        poly({pt(-0.32f, 0.34f), pt(-0.56f, 0.78f), pt(-0.02f, 0.34f)}, wh.p, dk.p, s * 0.034f);
        rt->FillRoundedRectangle(D2D1_ROUNDED_RECT{{s * 0.13f, s * 0.20f, s * 0.87f, s * 0.64f}, s * 0.12f, s * 0.12f}, wh.p);
        break;
    }
    case 12: badge(L"NEW", 0.16f, 0.64f, 0.92f); break;
    case 13: badge(L"HOT", 0.96f, 0.30f, 0.16f); break;
    case 14: badge(L"LIKE", 0.94f, 0.22f, 0.46f); break;
    default: badge(L"SUB", 0.88f, 0.12f, 0.16f); break;
    }
    if (FAILED(hr = rt->EndDraw())) return fail("sticker draw", hr);
    }
    uint64_t handle = tex_add(t, v, {});
    if (!handle) return FC_BUSY;
    *out = FcFrame{handle, 0, 1, size, size, size, size};
    return FC_OK;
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

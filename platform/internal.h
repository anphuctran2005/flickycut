#pragma once
#undef _WIN32_WINNT
#define _WIN32_WINNT 0x0A00
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <d3d11_4.h>
#include <dxgi1_4.h>
#include <string>
#include <utility>
#include "fc_platform.h"

template <class T> struct Com {
    T* p = nullptr;
    Com() = default;
    Com(const Com& o) : p(o.p) { if (p) p->AddRef(); }
    Com(Com&& o) noexcept : p(o.p) { o.p = nullptr; }
    ~Com() { reset(); }
    Com& operator=(Com o) noexcept { std::swap(p, o.p); return *this; }
    void reset() { if (p) { T* q = p; p = nullptr; q->Release(); } }
    T** put() { reset(); return &p; }
    T* operator->() const { return p; }
    explicit operator bool() const { return p != nullptr; }
    template <class U> HRESULT as(Com<U>& to) const { return p->QueryInterface(__uuidof(U), (void**)to.put()); }
};

struct Lock {
    SRWLOCK& l;
    explicit Lock(SRWLOCK& s) : l(s) { AcquireSRWLockExclusive(&l); }
    ~Lock() { ReleaseSRWLockExclusive(&l); }
    Lock(const Lock&) = delete;
};

// Holds D3D's own device lock, so that a sequence of immediate-context calls is not interleaved.
struct GpuLock { GpuLock(); ~GpuLock(); GpuLock(const GpuLock&) = delete; };

int32_t fail(const char* what, HRESULT hr, int32_t code = FC_FAIL);
std::wstring widen(const char* s, size_t n);
size_t narrow(const std::wstring& s, char* out, size_t cap);
void com_thread();

HWND window_handle();
int32_t window_create(uint32_t w, uint32_t h, bool visible);
void window_destroy();

ID3D11Device* gpu();
ID3D11DeviceContext* gpu_ctx();
extern bool g_test_lost;
int32_t render_create(HWND hwnd, uint32_t adapter);
void render_destroy();

// Textures: a fixed table of slots with generations, so that a stale handle is refused.
uint64_t tex_add(Com<ID3D11Texture2D> t, Com<ID3D11ShaderResourceView> a, Com<ID3D11ShaderResourceView> b);
bool tex_remove(uint64_t h);
// The caller holds a GpuLock.
HRESULT draw_quads(ID3D11RenderTargetView* to, uint32_t w, uint32_t h, const FcQuad* q, size_t n, uint32_t clear);

struct IMFDXGIDeviceManager;
IMFDXGIDeviceManager* media_manager();
int32_t media_start();
void media_stop();
void audio_stop_all();
void audio_test(uint32_t what);

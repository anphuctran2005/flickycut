#include "internal.h"
#include <windowsx.h>
#include <shellapi.h>
#include <commdlg.h>
#include <psapi.h>
#include <deque>
#include <vector>

static HWND g_hwnd;
static HANDLE g_wake;
static std::vector<ReEvent> g_events;
static std::deque<std::wstring> g_drops;
static thread_local std::string t_error;

int32_t fail(const char* what, HRESULT hr, int32_t code) {
    char b[160];
    wsprintfA(b, "%s (0x%08lX)", what, (unsigned long)hr);
    t_error = b;
    return code;
}
std::wstring widen(const char* s, size_t n) {
    if (!n) return {};
    int k = MultiByteToWideChar(CP_UTF8, 0, s, (int)n, nullptr, 0);
    std::wstring w(k, 0);
    MultiByteToWideChar(CP_UTF8, 0, s, (int)n, w.data(), k);
    return w;
}
size_t narrow(const std::wstring& s, char* out, size_t cap) {
    if (s.empty()) return 0;
    int k = WideCharToMultiByte(CP_UTF8, 0, s.data(), (int)s.size(), out, (int)cap, nullptr, nullptr);
    return k > 0 ? (size_t)k : 0;
}
void com_thread() {
    static thread_local bool done = false;
    if (!done) { CoInitializeEx(nullptr, COINIT_MULTITHREADED); done = true; }
}
HWND window_handle() { return g_hwnd; }

static uint32_t mods() {
    return (GetKeyState(VK_CONTROL) < 0 ? 1u : 0) | (GetKeyState(VK_SHIFT) < 0 ? 2u : 0) | (GetKeyState(VK_MENU) < 0 ? 4u : 0);
}
static void push(uint32_t kind, int x = 0, int y = 0, uint32_t code = 0, float wheel = 0) {
    // Only the last position of a run of moves matters.
    if (kind == RE_EV_MOVE && !g_events.empty() && g_events.back().kind == RE_EV_MOVE) g_events.pop_back();
    if (g_events.size() < 1024) g_events.push_back({kind, x, y, code, mods(), wheel});
}

static LRESULT CALLBACK proc(HWND h, UINT m, WPARAM w, LPARAM l) {
    int x = GET_X_LPARAM(l), y = GET_Y_LPARAM(l);
    switch (m) {
    case WM_CLOSE: push(RE_EV_CLOSE); return 0;
    case WM_SIZE: push(RE_EV_RESIZE, LOWORD(l), HIWORD(l)); return 0;
    case WM_PAINT: ValidateRect(h, nullptr); push(RE_EV_PAINT); return 0;
    case WM_ERASEBKGND: return 1;
    case WM_MOUSEMOVE: push(RE_EV_MOVE, x, y); return 0;
    case WM_LBUTTONDOWN: SetCapture(h); push(RE_EV_DOWN, x, y, 0); return 0;
    case WM_LBUTTONUP: ReleaseCapture(); push(RE_EV_UP, x, y, 0); return 0;
    case WM_MOUSEWHEEL: {
        POINT p{x, y};
        ScreenToClient(h, &p);
        push(RE_EV_WHEEL, p.x, p.y, 0, (float)GET_WHEEL_DELTA_WPARAM(w) / WHEEL_DELTA);
        return 0;
    }
    case WM_KEYDOWN: push(RE_EV_KEY, 0, 0, (uint32_t)w); return 0;
    case WM_CHAR: push(RE_EV_CHAR, 0, 0, (uint32_t)w); return 0;
    case WM_DPICHANGED: {
        RECT* r = (RECT*)l;
        SetWindowPos(h, nullptr, r->left, r->top, r->right - r->left, r->bottom - r->top, SWP_NOZORDER | SWP_NOACTIVATE);
        return 0;
    }
    case WM_DROPFILES: {
        HDROP d = (HDROP)w;
        UINT n = DragQueryFileW(d, ~0u, nullptr, 0);
        for (UINT i = 0; i < n; i++) {
            std::wstring s(DragQueryFileW(d, i, nullptr, 0) + 1, 0);
            s.resize(DragQueryFileW(d, i, s.data(), (UINT)s.size()));
            g_drops.push_back(std::move(s));
        }
        DragFinish(d);
        push(RE_EV_DROP);
        return 0;
    }
    }
    return DefWindowProcW(h, m, w, l);
}

int32_t window_create(uint32_t w, uint32_t h, bool visible) {
    SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    g_wake = CreateEventW(nullptr, FALSE, FALSE, nullptr);
    WNDCLASSW c{};
    c.lpfnWndProc = proc;
    c.hInstance = GetModuleHandleW(nullptr);
    c.hCursor = LoadCursorW(nullptr, (LPCWSTR)IDC_ARROW);
    c.lpszClassName = L"RattleEdit";
    RegisterClassW(&c);
    UINT dpi = GetDpiForSystem();
    g_hwnd = CreateWindowExW(0, c.lpszClassName, L"RattleEdit", WS_OVERLAPPEDWINDOW, CW_USEDEFAULT, CW_USEDEFAULT,
        MulDiv(w, dpi, 96), MulDiv(h, dpi, 96), nullptr, nullptr, c.hInstance, nullptr);
    if (!g_hwnd) return fail("CreateWindow", HRESULT_FROM_WIN32(GetLastError()));
    DragAcceptFiles(g_hwnd, TRUE);
    if (visible) ShowWindow(g_hwnd, SW_SHOWDEFAULT);
    return RE_OK;
}
void window_destroy() {
    if (g_hwnd) DestroyWindow(g_hwnd);
    g_hwnd = nullptr;
    if (g_wake) CloseHandle(g_wake);
    g_wake = nullptr;
    g_events.clear();
    g_drops.clear();
}

RE_API uint32_t re_abi_version() { return RE_ABI; }

RE_API int32_t re_init(uint32_t w, uint32_t h, uint32_t adapter, uint32_t visible) {
    com_thread();
    int32_t r = window_create(w, h, visible != 0);
    if (!r) r = render_create(g_hwnd, adapter);
    if (!r) r = media_start();
    return r;
}
RE_API void re_shutdown() {
    audio_stop_all();
    media_stop();
    render_destroy();
    window_destroy();
}
RE_API size_t re_last_error(char* out, size_t cap) {
    size_t n = t_error.size() < cap ? t_error.size() : cap;
    memcpy(out, t_error.data(), n);
    return n;
}

RE_API int32_t re_wait_events(ReEvent* out, uint32_t cap, uint32_t timeout_ms, uint32_t* count) {
    MSG m;
    auto pump = [&] { while (PeekMessageW(&m, nullptr, 0, 0, PM_REMOVE)) { TranslateMessage(&m); DispatchMessageW(&m); } };
    pump();
    if (g_events.empty() && timeout_ms) {
        MsgWaitForMultipleObjectsEx(1, &g_wake, timeout_ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
        pump();
    }
    uint32_t n = (uint32_t)g_events.size() < cap ? (uint32_t)g_events.size() : cap;
    memcpy(out, g_events.data(), n * sizeof(ReEvent));
    g_events.erase(g_events.begin(), g_events.begin() + n);
    *count = n;
    return RE_OK;
}
RE_API void re_wake() { if (g_wake) SetEvent(g_wake); }

RE_API int32_t re_keep_awake(uint32_t on) {
    EXECUTION_STATE s = on ? ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED : ES_CONTINUOUS;
    return SetThreadExecutionState(s) ? RE_OK : fail("SetThreadExecutionState", E_FAIL);
}
RE_API size_t re_take_drop(char* out, size_t cap) {
    if (g_drops.empty()) return 0;
    size_t n = narrow(g_drops.front(), out, cap);
    g_drops.pop_front();
    return n;
}
RE_API int32_t re_open_dialog(char* out, size_t cap, size_t* len) {
    static wchar_t path[32768];
    path[0] = 0;
    *len = 0;
    OPENFILENAMEW o{};
    o.lStructSize = sizeof o;
    o.hwndOwner = g_hwnd;
    o.lpstrFilter = L"Video\0*.mp4;*.mov;*.m4v;*.mkv;*.avi;*.wmv\0T\u1ea5t c\u1ea3\0*.*\0";
    o.lpstrFile = path;
    o.nMaxFile = 32768;
    o.Flags = OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR | OFN_EXPLORER;
    if (GetOpenFileNameW(&o)) *len = narrow(path, out, cap);
    return RE_OK;
}
RE_API void re_window_size(uint32_t* w, uint32_t* h, float* scale) {
    RECT r{};
    GetClientRect(g_hwnd, &r);
    *w = r.right;
    *h = r.bottom;
    *scale = GetDpiForWindow(g_hwnd) / 96.0f;
}

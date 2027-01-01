#include "internal.h"
#include <windowsx.h>
#include <shellapi.h>
#include <commdlg.h>
#include <dwmapi.h>
#include <psapi.h>
#include <deque>
#include <vector>

static HWND g_hwnd;
static HANDLE g_wake;
static std::vector<FcEvent> g_events;
static std::deque<std::wstring> g_drops;
static thread_local std::string t_error;
static HCURSOR g_cursor;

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
    if (kind == FC_EV_MOVE && !g_events.empty() && g_events.back().kind == FC_EV_MOVE) g_events.pop_back();
    if (g_events.size() < 1024) g_events.push_back({kind, x, y, code, mods(), wheel});
}

static LRESULT CALLBACK proc(HWND h, UINT m, WPARAM w, LPARAM l) {
    int x = GET_X_LPARAM(l), y = GET_Y_LPARAM(l);
    switch (m) {
    case WM_CLOSE: push(FC_EV_CLOSE); return 0;
    case WM_SIZE: push(FC_EV_RESIZE, LOWORD(l), HIWORD(l)); return 0;
    case WM_PAINT: ValidateRect(h, nullptr); push(FC_EV_PAINT); return 0;
    case WM_ERASEBKGND: return 1;
    case WM_SETCURSOR:
        if (LOWORD(l) != HTCLIENT) break;
        SetCursor(g_cursor);
        return TRUE;
    case WM_GETMINMAXINFO: {  // room for the panel on the left over three lanes of titles and two of layers, if the display has it
        int dpi = GetDpiForWindow(h), high = MulDiv(672, dpi, 96), wide = MulDiv(760, dpi, 96);
        ((MINMAXINFO*)l)->ptMinTrackSize = {std::min(wide, GetSystemMetrics(SM_CXFULLSCREEN)), std::min(high, GetSystemMetrics(SM_CYFULLSCREEN))};
        return 0;
    }
    case WM_MOUSEMOVE: push(FC_EV_MOVE, x, y); return 0;
    case WM_LBUTTONDOWN: SetFocus(h); SetCapture(h); push(FC_EV_DOWN, x, y, 0); return 0;
    case WM_LBUTTONUP: ReleaseCapture(); push(FC_EV_UP, x, y, 0); return 0;
    case WM_RBUTTONDOWN: SetFocus(h); push(FC_EV_RDOWN, x, y, 0); return 0;
    case WM_MOUSEWHEEL: {
        POINT p{x, y};
        ScreenToClient(h, &p);
        push(FC_EV_WHEEL, p.x, p.y, 0, (float)GET_WHEEL_DELTA_WPARAM(w) / WHEEL_DELTA);
        return 0;
    }
    case WM_KEYDOWN: push(FC_EV_KEY, 0, 0, (uint32_t)w); return 0;
    case WM_CHAR: push(FC_EV_CHAR, 0, 0, (uint32_t)w); return 0;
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
        POINT at{};
        DragQueryPoint(d, &at);
        DragFinish(d);
        push(FC_EV_DROP, at.x, at.y);
        return 0;
    }
    }
    return DefWindowProcW(h, m, w, l);
}

int32_t window_create(uint32_t w, uint32_t h, bool visible) {
    SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    g_wake = CreateEventW(nullptr, FALSE, FALSE, nullptr);
    WNDCLASSEXW c{};
    c.cbSize = sizeof c;
    c.lpfnWndProc = proc;
    c.hInstance = GetModuleHandleW(nullptr);
    c.hCursor = g_cursor = LoadCursorW(nullptr, (LPCWSTR)IDC_ARROW);
    c.hIcon = (HICON)LoadImageW(c.hInstance, MAKEINTRESOURCEW(1), IMAGE_ICON, 0, 0, LR_DEFAULTSIZE | LR_SHARED);
    c.hIconSm = (HICON)LoadImageW(c.hInstance, MAKEINTRESOURCEW(1), IMAGE_ICON, GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON), LR_SHARED);
    c.lpszClassName = L"FlickyCut";
    RegisterClassExW(&c);
    UINT dpi = GetDpiForSystem();
    g_hwnd = CreateWindowExW(0, c.lpszClassName, L"FlickyCut", WS_OVERLAPPEDWINDOW, CW_USEDEFAULT, CW_USEDEFAULT,
        MulDiv(w, dpi, 96), MulDiv(h, dpi, 96), nullptr, nullptr, c.hInstance, nullptr);
    if (!g_hwnd) return fail("CreateWindow", HRESULT_FROM_WIN32(GetLastError()));
    BOOL dark = TRUE;
    DwmSetWindowAttribute(g_hwnd, 20, &dark, sizeof dark); // DWMWA_USE_IMMERSIVE_DARK_MODE on Windows 11/10
    DragAcceptFiles(g_hwnd, TRUE);
    if (visible) ShowWindow(g_hwnd, SW_SHOWDEFAULT);
    return FC_OK;
}
void window_destroy() {
    if (g_hwnd) DestroyWindow(g_hwnd);
    g_hwnd = nullptr;
    if (g_wake) CloseHandle(g_wake);
    g_wake = nullptr;
    g_events.clear();
    g_drops.clear();
}

FC_API uint32_t fc_abi_version() { return FC_ABI; }

static uint32_t g_which;  // the adapter
FC_API int32_t fc_init(uint32_t w, uint32_t h, uint32_t adapter, uint32_t visible) {
    g_which = adapter;
    com_thread();
    int32_t r = window_create(w, h, visible != 0);
    if (!r) r = render_create(g_hwnd, adapter);
    if (!r) r = media_start();
    return r;
}
FC_API int32_t fc_restore() {
    media_stop();
    render_destroy();
    int32_t r = render_create(g_hwnd, g_which);
    if (r && g_which) { render_destroy(); r = render_create(g_hwnd, 0); }  // it may be gone for good
    int32_t m = media_start();  // even without a GPU, as what is stopped next time must have been started
    if (!r) g_test_lost = false;
    return r ? r : m;
}
FC_API void fc_test_lose(uint32_t what) { if (what == 1) g_test_lost = true; else audio_test(what); }
FC_API void fc_shutdown() {
    audio_stop_all();
    media_stop();
    render_destroy();
    window_destroy();
}
FC_API size_t fc_last_error(char* out, size_t cap) {
    size_t n = t_error.size() < cap ? t_error.size() : cap;
    memcpy(out, t_error.data(), n);
    return n;
}

FC_API int32_t fc_wait_events(FcEvent* out, uint32_t cap, uint32_t timeout_ms, uint32_t* count) {
    MSG m;
    auto pump = [&] { while (PeekMessageW(&m, nullptr, 0, 0, PM_REMOVE)) { TranslateMessage(&m); DispatchMessageW(&m); } };
    pump();
    if (g_events.empty() && timeout_ms) {
        // Windows' ordinary waits end up to 16 ms late, which is a whole frame.
        static HANDLE timer = CreateWaitableTimerExW(nullptr, nullptr, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS);
        HANDLE both[2] = {g_wake, timer};
        LARGE_INTEGER due;
        due.QuadPart = -10000ll * timeout_ms;
        bool fine = timer && timeout_ms < 32 && SetWaitableTimer(timer, &due, 0, nullptr, nullptr, FALSE);
        MsgWaitForMultipleObjectsEx(fine ? 2 : 1, both, timeout_ms + (fine ? 16 : 0), QS_ALLINPUT, MWMO_INPUTAVAILABLE);
        pump();
    }
    uint32_t n = (uint32_t)g_events.size() < cap ? (uint32_t)g_events.size() : cap;
    memcpy(out, g_events.data(), n * sizeof(FcEvent));
    g_events.erase(g_events.begin(), g_events.begin() + n);
    *count = n;
    return FC_OK;
}
FC_API size_t fc_clipboard(char* out, size_t cap) {
    if (!OpenClipboard(g_hwnd)) return 0;
    size_t n = 0;
    if (HANDLE h = GetClipboardData(CF_UNICODETEXT)) {
        if (auto s = (const wchar_t*)GlobalLock(h)) {
            size_t len = wcsnlen(s, GlobalSize(h) / 2);
            int need = len && len < cap ? WideCharToMultiByte(CP_UTF8, 0, s, (int)len, nullptr, 0, nullptr, nullptr) : 0;
            if (need > 0 && (size_t)need <= cap) n = WideCharToMultiByte(CP_UTF8, 0, s, (int)len, out, need, nullptr, nullptr);
            GlobalUnlock(h);
        }
    }
    CloseClipboard();
    return n;
}
FC_API uint32_t fc_only_copy() {
    static HANDLE m = CreateMutexW(nullptr, TRUE, L"Local\\FlickyCut");  // held until the process ends
    static bool only = m && GetLastError() != ERROR_ALREADY_EXISTS;
    return only;
}
FC_API void fc_wake() { if (g_wake) SetEvent(g_wake); }

FC_API int32_t fc_keep_awake(uint32_t on) {
    EXECUTION_STATE s = on ? ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED : ES_CONTINUOUS;
    return SetThreadExecutionState(s) ? FC_OK : fail("SetThreadExecutionState", E_FAIL);
}
FC_API size_t fc_take_drop(char* out, size_t cap) {
    if (g_drops.empty()) return 0;
    size_t n = narrow(g_drops.front(), out, cap);
    g_drops.pop_front();
    return n;
}
// Many people in Vietnam use an English Windows, so the region counts too. Often even that was left as it comes, the
// United States, and only the clock is right.
FC_API uint32_t fc_speaks_vietnamese() {
    wchar_t s[LOCALE_NAME_MAX_LENGTH]{};
    if (PRIMARYLANGID(GetUserDefaultUILanguage()) == LANG_VIETNAMESE) return 1;
    if (GetUserDefaultLocaleName(s, LOCALE_NAME_MAX_LENGTH) && !wcsncmp(s, L"vi", 2)) return 1;
    if (!GetUserDefaultGeoName(s, LOCALE_NAME_MAX_LENGTH)) return 0;
    DYNAMIC_TIME_ZONE_INFORMATION z{};
    GetDynamicTimeZoneInformation(&z);
    return !wcscmp(s, L"VN") || (!wcscmp(s, L"US") && !wcscmp(z.TimeZoneKeyName, L"SE Asia Standard Time"));
}
static bool g_vietnamese = true;
FC_API void fc_set_language(uint32_t vietnamese) { g_vietnamese = vietnamese != 0; }

#define FILES L"\0*.mp4;*.mov;*.m4v;*.mkv;*.avi;*.wmv;*.mp3;*.m4a;*.aac;*.wav;*.flac;*.wma;*.jpg;*.jpeg;*.png;*.bmp;*.gif;*.tif;*.tiff;*.webp;*.heic;*.heif;*.avif\0"
static const wchar_t* videos() { return g_vietnamese ? L"Video, \u1ea3nh v\u00e0 nh\u1ea1c" FILES L"T\u1ea5t c\u1ea3\0*.*\0" : L"Videos, pictures and music" FILES L"All files\0*.*\0"; }
static const wchar_t* projects() { return g_vietnamese ? L"Project FlickyCut\0*.flicky\0" : L"FlickyCut project\0*.flicky\0"; }
static const wchar_t* mp4() { return g_vietnamese ? L"Video MP4\0*.mp4\0" : L"MP4 video\0*.mp4\0"; }
static const wchar_t* srt() { return g_vietnamese ? L"Ph\u1ee5 \u0111\u1ec1 SRT\0*.srt\0" : L"SRT subtitles\0*.srt\0"; }
static wchar_t g_path[32768];

FC_API int32_t fc_open_dialog(uint32_t kind, char* out, size_t cap, size_t* len) {
    g_path[0] = 0;
    *len = 0;
    OPENFILENAMEW o{};
    o.lStructSize = sizeof o;
    o.hwndOwner = g_hwnd;
    o.lpstrFilter = kind == 3 ? srt() : kind ? projects() : videos();
    o.lpstrFile = g_path;
    o.nMaxFile = 32768;
    o.Flags = OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR | OFN_EXPLORER | (kind ? 0 : OFN_ALLOWMULTISELECT);
    if (!GetOpenFileNameW(&o)) return FC_OK;
    // Several files come as the folder and then each name, with a null after each and two at the end.
    std::wstring first = g_path, all;
    const wchar_t* p = g_path + first.size() + 1;
    if (kind || !*p) all = first;
    else for (; *p; p += wcslen(p) + 1) {
        if (!all.empty()) all += L'\n';
        all += first + (first.back() == L'\\' ? L"" : L"\\") + p;
    }
    *len = narrow(all, out, cap);
    return FC_OK;
}
FC_API int32_t fc_save_dialog(uint32_t kind, const char* name, size_t name_len, char* out, size_t cap, size_t* len) {
    *len = 0;
    std::wstring n = widen(name, name_len);
    lstrcpynW(g_path, n.c_str(), 32768);
    OPENFILENAMEW o{};
    o.lStructSize = sizeof o;
    o.hwndOwner = g_hwnd;
    o.lpstrFilter = kind == 3 ? srt() : kind == 2 ? mp4() : projects();
    o.lpstrDefExt = kind == 3 ? L"srt" : kind == 2 ? L"mp4" : L"flicky";
    o.lpstrFile = g_path;
    o.nMaxFile = 32768;
    o.Flags = OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_EXPLORER;
    if (GetSaveFileNameW(&o)) *len = narrow(g_path, out, cap);
    return FC_OK;
}
FC_API int32_t fc_message(uint32_t kind, const char* text, size_t len) {
    UINT type = kind == 0 ? MB_OK | MB_ICONINFORMATION : kind == 1 ? MB_YESNO | MB_ICONQUESTION : MB_YESNOCANCEL | MB_ICONQUESTION;
    int r = MessageBoxW(g_hwnd, widen(text, len).c_str(), L"FlickyCut", type);
    return r == IDYES || r == IDOK ? (r == IDOK && kind ? -1 : 1) : r == IDNO ? 0 : -1;
}
FC_API void fc_set_title(const char* text, size_t len) { SetWindowTextW(g_hwnd, widen(text, len).c_str()); }
FC_API void fc_set_cursor(uint32_t kind) {
    HCURSOR c = LoadCursorW(nullptr, (LPCWSTR)(kind == 1 ? IDC_SIZEWE : kind == 2 ? IDC_HAND : IDC_ARROW));
    if (c != g_cursor) { g_cursor = c; SetCursor(c); }
}
FC_API void fc_window_size(uint32_t* w, uint32_t* h, float* scale) {
    RECT r{};
    GetClientRect(g_hwnd, &r);
    *w = r.right;
    *h = r.bottom;
    *scale = GetDpiForWindow(g_hwnd) / 96.0f;
}
FC_API int32_t fc_reveal_file(const char* path, size_t len) {
    if (!path || !len) return fail("empty path", E_INVALIDARG);
    std::wstring w = widen(path, len);
    if (w.empty()) return fail("empty path", E_INVALIDARG);
    for (wchar_t& c : w) if (c == L'/') c = L'\\';
    std::wstring args = L"/select,\"" + w + L"\"";
    std::wstring cmd = L"explorer.exe " + args;
    std::vector<wchar_t> buf(cmd.begin(), cmd.end());
    buf.push_back(0);
    STARTUPINFOW si{};
    si.cb = sizeof si;
    PROCESS_INFORMATION pi{};
    if (CreateProcessW(nullptr, buf.data(), nullptr, nullptr, FALSE, 0, nullptr, nullptr, &si, &pi)) {
        CloseHandle(pi.hThread);
        CloseHandle(pi.hProcess);
        return FC_OK;
    }
    HINSTANCE r = ShellExecuteW(g_hwnd, L"open", L"explorer.exe", args.c_str(), nullptr, SW_SHOWNORMAL);
    return (INT_PTR)r > 32 ? FC_OK : fail("explorer", HRESULT_FROM_WIN32(GetLastError()));
}

/*
 * longui_platform_win32.c - Win32 borderless window + WGL OpenGL context
 */
#ifdef _WIN32

#define LONGUI_BUILD
#define WIN32_LEAN_AND_MEAN
#define UNICODE
#define _UNICODE

#include "longui.h"
#include <windows.h>
#include <windowsx.h>
#include <GL/gl.h>
#include <dwmapi.h>
#include <stdlib.h>
#include <string.h>
#include <stdio.h>

#pragma comment(lib, "opengl32.lib")
#pragma comment(lib, "gdi32.lib")
#pragma comment(lib, "user32.lib")
#pragma comment(lib, "dwmapi.lib")

/* WGL extension function pointers */
typedef BOOL (WINAPI *PFNWGLSWAPINTERVALEXTPROC)(int interval);
typedef HGLRC (WINAPI *PFNWGLCREATECONTEXTATTRIBSARBPROC)(HDC, HGLRC, const int*);

#define WGL_CONTEXT_MAJOR_VERSION_ARB     0x2091
#define WGL_CONTEXT_MINOR_VERSION_ARB     0x2092
#define WGL_CONTEXT_PROFILE_MASK_ARB      0x9126
#define WGL_CONTEXT_CORE_PROFILE_BIT_ARB  0x00000001

static PFNWGLSWAPINTERVALEXTPROC wglSwapIntervalEXT = NULL;
static PFNWGLCREATECONTEXTATTRIBSARBPROC wglCreateContextAttribsARB = NULL;

/* Performance counter */
static LARGE_INTEGER _perf_freq;
static LARGE_INTEGER _perf_start;
static int _timer_initialized = 0;

struct LuiWindow {
    HWND          hwnd;
    HDC           hdc;
    HGLRC         hglrc;
    int           width, height;
    int           fb_width, fb_height;
    float         dpi_scale;
    int           should_close;
    int           is_maximized;
    int           flags;

    LuiEventCallback event_cb;
    void*            event_userdata;

    /* custom titlebar drag region */
    float drag_x, drag_y, drag_w, drag_h;
    int   has_drag_region;

    /* mouse state */
    float mouse_x, mouse_y;
    int   mouse_buttons[3];
};

static const wchar_t* LONGUI_CLASS_NAME = L"LongUI_Window";
static int class_registered = 0;

static void init_timer(void) {
    if (!_timer_initialized) {
        QueryPerformanceFrequency(&_perf_freq);
        QueryPerformanceCounter(&_perf_start);
        _timer_initialized = 1;
    }
}

double lui_get_time(void) {
    init_timer();
    LARGE_INTEGER now;
    QueryPerformanceCounter(&now);
    return (double)(now.QuadPart - _perf_start.QuadPart) / (double)_perf_freq.QuadPart;
}

static void dispatch_event(LuiWindow* win, LuiEvent* ev) {
    if (win->event_cb) {
        win->event_cb(win, ev, win->event_userdata);
    }
}

static LRESULT CALLBACK wnd_proc(HWND hwnd, UINT msg, WPARAM wParam, LPARAM lParam) {
    LuiWindow* win = (LuiWindow*)GetWindowLongPtrW(hwnd, GWLP_USERDATA);
    if (!win) return DefWindowProcW(hwnd, msg, wParam, lParam);

    LuiEvent ev;
    memset(&ev, 0, sizeof(ev));

    switch (msg) {
    case WM_CLOSE:
        ev.type = LUI_EVENT_CLOSE;
        dispatch_event(win, &ev);
        win->should_close = 1;
        return 0;

    case WM_SIZE: {
        win->width = LOWORD(lParam);
        win->height = HIWORD(lParam);
        win->fb_width = win->width;
        win->fb_height = win->height;
        win->is_maximized = (wParam == SIZE_MAXIMIZED);
        ev.type = LUI_EVENT_RESIZE;
        ev.resize.width = win->width;
        ev.resize.height = win->height;
        dispatch_event(win, &ev);
        return 0;
    }

    case WM_MOUSEMOVE: {
        win->mouse_x = (float)GET_X_LPARAM(lParam);
        win->mouse_y = (float)GET_Y_LPARAM(lParam);
        ev.type = LUI_EVENT_MOUSE_MOVE;
        ev.mouse.x = win->mouse_x;
        ev.mouse.y = win->mouse_y;
        dispatch_event(win, &ev);
        return 0;
    }

    case WM_LBUTTONDOWN:
    case WM_RBUTTONDOWN:
    case WM_MBUTTONDOWN: {
        int btn = (msg == WM_LBUTTONDOWN) ? 0 : (msg == WM_RBUTTONDOWN) ? 1 : 2;
        win->mouse_buttons[btn] = 1;
        SetCapture(hwnd);
        ev.type = LUI_EVENT_MOUSE_DOWN;
        ev.mouse.x = (float)GET_X_LPARAM(lParam);
        ev.mouse.y = (float)GET_Y_LPARAM(lParam);
        ev.mouse.button = btn;
        dispatch_event(win, &ev);
        return 0;
    }

    case WM_LBUTTONUP:
    case WM_RBUTTONUP:
    case WM_MBUTTONUP: {
        int btn = (msg == WM_LBUTTONUP) ? 0 : (msg == WM_RBUTTONUP) ? 1 : 2;
        win->mouse_buttons[btn] = 0;
        ReleaseCapture();
        ev.type = LUI_EVENT_MOUSE_UP;
        ev.mouse.x = (float)GET_X_LPARAM(lParam);
        ev.mouse.y = (float)GET_Y_LPARAM(lParam);
        ev.mouse.button = btn;
        dispatch_event(win, &ev);
        return 0;
    }

    case WM_MOUSEWHEEL: {
        ev.type = LUI_EVENT_MOUSE_SCROLL;
        ev.scroll.y_offset = (float)GET_WHEEL_DELTA_WPARAM(wParam) / 120.0f;
        ev.scroll.x_offset = 0;
        dispatch_event(win, &ev);
        return 0;
    }

    case WM_MOUSEHWHEEL: {
        ev.type = LUI_EVENT_MOUSE_SCROLL;
        ev.scroll.x_offset = (float)GET_WHEEL_DELTA_WPARAM(wParam) / 120.0f;
        ev.scroll.y_offset = 0;
        dispatch_event(win, &ev);
        return 0;
    }

    case WM_KEYDOWN:
    case WM_SYSKEYDOWN:
        ev.type = LUI_EVENT_KEY_DOWN;
        ev.key.key = (int)wParam;
        ev.key.mods = 0;
        if (GetKeyState(VK_SHIFT) & 0x8000) ev.key.mods |= 1;
        if (GetKeyState(VK_CONTROL) & 0x8000) ev.key.mods |= 2;
        if (GetKeyState(VK_MENU) & 0x8000) ev.key.mods |= 4;
        dispatch_event(win, &ev);
        return 0;

    case WM_KEYUP:
    case WM_SYSKEYUP:
        ev.type = LUI_EVENT_KEY_UP;
        ev.key.key = (int)wParam;
        dispatch_event(win, &ev);
        return 0;

    case WM_CHAR: {
        uint32_t cp = (uint32_t)wParam;
        if (cp >= 32 && cp != 127) {
            ev.type = LUI_EVENT_TEXT_INPUT;
            ev.text.codepoint = cp;
            dispatch_event(win, &ev);
        }
        return 0;
    }

    case WM_SETFOCUS:
        ev.type = LUI_EVENT_FOCUS;
        dispatch_event(win, &ev);
        return 0;

    case WM_KILLFOCUS:
        ev.type = LUI_EVENT_BLUR;
        dispatch_event(win, &ev);
        return 0;

    case WM_DPICHANGED: {
        UINT dpi = HIWORD(wParam);
        win->dpi_scale = dpi / 96.0f;
        ev.type = LUI_EVENT_DPI_CHANGE;
        ev.dpi.scale = win->dpi_scale;
        dispatch_event(win, &ev);
        RECT* suggested = (RECT*)lParam;
        SetWindowPos(hwnd, NULL,
            suggested->left, suggested->top,
            suggested->right - suggested->left,
            suggested->bottom - suggested->top,
            SWP_NOZORDER | SWP_NOACTIVATE);
        return 0;
    }

    case WM_NCCALCSIZE:
        if (wParam == TRUE && (win->flags & LUI_WINDOW_BORDERLESS)) {
            return 0;
        }
        break;

    case WM_NCHITTEST: {
        if (!(win->flags & LUI_WINDOW_BORDERLESS))
            break;

        POINT pt = { GET_X_LPARAM(lParam), GET_Y_LPARAM(lParam) };
        ScreenToClient(hwnd, &pt);

        int border = 6;
        RECT rc;
        GetClientRect(hwnd, &rc);

        if (pt.y < border) {
            if (pt.x < border) return HTTOPLEFT;
            if (pt.x >= rc.right - border) return HTTOPRIGHT;
            return HTTOP;
        }
        if (pt.y >= rc.bottom - border) {
            if (pt.x < border) return HTBOTTOMLEFT;
            if (pt.x >= rc.right - border) return HTBOTTOMRIGHT;
            return HTBOTTOM;
        }
        if (pt.x < border) return HTLEFT;
        if (pt.x >= rc.right - border) return HTRIGHT;

        if (win->has_drag_region) {
            float fx = (float)pt.x, fy = (float)pt.y;
            if (fx >= win->drag_x && fx <= win->drag_x + win->drag_w &&
                fy >= win->drag_y && fy <= win->drag_y + win->drag_h) {
                return HTCAPTION;
            }
        }

        return HTCLIENT;
    }

    case WM_GETMINMAXINFO: {
        MINMAXINFO* mmi = (MINMAXINFO*)lParam;
        mmi->ptMinTrackSize.x = 320;
        mmi->ptMinTrackSize.y = 240;
        if (win && win->is_maximized) {
            HMONITOR mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            MONITORINFO mi;
            mi.cbSize = sizeof(mi);
            GetMonitorInfoW(mon, &mi);
            mmi->ptMaxPosition.x = mi.rcWork.left;
            mmi->ptMaxPosition.y = mi.rcWork.top;
            mmi->ptMaxSize.x = mi.rcWork.right - mi.rcWork.left;
            mmi->ptMaxSize.y = mi.rcWork.bottom - mi.rcWork.top;
        }
        return 0;
    }

    case WM_ERASEBKGND:
        return 1;

    case WM_PAINT: {
        PAINTSTRUCT ps;
        BeginPaint(hwnd, &ps);
        EndPaint(hwnd, &ps);
        return 0;
    }
    }

    return DefWindowProcW(hwnd, msg, wParam, lParam);
}

static void register_class(void) {
    if (class_registered) return;
    WNDCLASSEXW wc;
    memset(&wc, 0, sizeof(wc));
    wc.cbSize = sizeof(wc);
    wc.style = CS_HREDRAW | CS_VREDRAW | CS_OWNDC;
    wc.lpfnWndProc = wnd_proc;
    wc.hInstance = GetModuleHandleW(NULL);
    wc.hCursor = LoadCursorW(NULL, IDC_ARROW);
    wc.lpszClassName = LONGUI_CLASS_NAME;
    RegisterClassExW(&wc);
    class_registered = 1;
}

static int init_opengl(LuiWindow* win) {
    PIXELFORMATDESCRIPTOR pfd;
    memset(&pfd, 0, sizeof(pfd));
    pfd.nSize = sizeof(pfd);
    pfd.nVersion = 1;
    pfd.dwFlags = PFD_DRAW_TO_WINDOW | PFD_SUPPORT_OPENGL | PFD_DOUBLEBUFFER;
    pfd.iPixelType = PFD_TYPE_RGBA;
    pfd.cColorBits = 32;
    pfd.cDepthBits = 24;
    pfd.cStencilBits = 8;

    int fmt = ChoosePixelFormat(win->hdc, &pfd);
    if (!fmt) return 0;
    SetPixelFormat(win->hdc, fmt, &pfd);

    HGLRC temp_ctx = wglCreateContext(win->hdc);
    if (!temp_ctx) return 0;
    wglMakeCurrent(win->hdc, temp_ctx);

    wglCreateContextAttribsARB = (PFNWGLCREATECONTEXTATTRIBSARBPROC)
        wglGetProcAddress("wglCreateContextAttribsARB");
    wglSwapIntervalEXT = (PFNWGLSWAPINTERVALEXTPROC)
        wglGetProcAddress("wglSwapIntervalEXT");

    if (wglCreateContextAttribsARB) {
        int attribs[] = {
            WGL_CONTEXT_MAJOR_VERSION_ARB, 3,
            WGL_CONTEXT_MINOR_VERSION_ARB, 3,
            WGL_CONTEXT_PROFILE_MASK_ARB, WGL_CONTEXT_CORE_PROFILE_BIT_ARB,
            0
        };
        HGLRC modern_ctx = wglCreateContextAttribsARB(win->hdc, NULL, attribs);
        if (modern_ctx) {
            wglMakeCurrent(NULL, NULL);
            wglDeleteContext(temp_ctx);
            wglMakeCurrent(win->hdc, modern_ctx);
            win->hglrc = modern_ctx;
        } else {
            win->hglrc = temp_ctx;
        }
    } else {
        win->hglrc = temp_ctx;
    }

    if (wglSwapIntervalEXT && (win->flags & LUI_WINDOW_VSYNC)) {
        wglSwapIntervalEXT(1);
    }

    return 1;
}

LuiWindow* lui_window_create(const char* title, int w, int h, int flags) {
    init_timer();
    register_class();

    LuiWindow* win = (LuiWindow*)calloc(1, sizeof(LuiWindow));
    if (!win) return NULL;
    win->flags = flags;
    win->width = w;
    win->height = h;
    win->dpi_scale = 1.0f;

    DWORD style = WS_POPUP | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_SYSMENU;
    if (!(flags & LUI_WINDOW_BORDERLESS)) {
        style = WS_OVERLAPPEDWINDOW;
    }

    /* UTF-8 title to wide */
    int wlen = MultiByteToWideChar(CP_UTF8, 0, title, -1, NULL, 0);
    wchar_t* wtitle = (wchar_t*)malloc(wlen * sizeof(wchar_t));
    MultiByteToWideChar(CP_UTF8, 0, title, -1, wtitle, wlen);

    /* center on screen */
    int sx = 0, sy = 0;
    if (flags & LUI_WINDOW_CENTERED) {
        sx = (GetSystemMetrics(SM_CXSCREEN) - w) / 2;
        sy = (GetSystemMetrics(SM_CYSCREEN) - h) / 2;
    }

    win->hwnd = CreateWindowExW(
        WS_EX_APPWINDOW,
        LONGUI_CLASS_NAME,
        wtitle,
        style,
        sx, sy, w, h,
        NULL, NULL, GetModuleHandleW(NULL), NULL
    );
    free(wtitle);

    if (!win->hwnd) { free(win); return NULL; }

    SetWindowLongPtrW(win->hwnd, GWLP_USERDATA, (LONG_PTR)win);

    /* DWM shadow for borderless window */
    if (flags & LUI_WINDOW_BORDERLESS) {
        MARGINS margins = { 1, 1, 1, 1 };
        DwmExtendFrameIntoClientArea(win->hwnd, &margins);
    }

    win->hdc = GetDC(win->hwnd);
    if (!init_opengl(win)) {
        DestroyWindow(win->hwnd);
        free(win);
        return NULL;
    }

    /* Get actual DPI */
    typedef UINT (WINAPI *PFN_GetDpiForWindow)(HWND);
    HMODULE user32 = GetModuleHandleW(L"user32.dll");
    if (user32) {
        PFN_GetDpiForWindow pGetDpi = (PFN_GetDpiForWindow)GetProcAddress(user32, "GetDpiForWindow");
        if (pGetDpi) {
            UINT dpi = pGetDpi(win->hwnd);
            win->dpi_scale = dpi / 96.0f;
        }
    }

    ShowWindow(win->hwnd, SW_SHOW);
    UpdateWindow(win->hwnd);

    RECT cr;
    GetClientRect(win->hwnd, &cr);
    win->width = cr.right - cr.left;
    win->height = cr.bottom - cr.top;
    win->fb_width = win->width;
    win->fb_height = win->height;

    return win;
}

void lui_window_destroy(LuiWindow* win) {
    if (!win) return;
    wglMakeCurrent(NULL, NULL);
    if (win->hglrc) wglDeleteContext(win->hglrc);
    if (win->hdc) ReleaseDC(win->hwnd, win->hdc);
    if (win->hwnd) DestroyWindow(win->hwnd);
    free(win);
}

void lui_window_set_title(LuiWindow* win, const char* title) {
    if (!win) return;
    int wlen = MultiByteToWideChar(CP_UTF8, 0, title, -1, NULL, 0);
    wchar_t* wt = (wchar_t*)malloc(wlen * sizeof(wchar_t));
    MultiByteToWideChar(CP_UTF8, 0, title, -1, wt, wlen);
    SetWindowTextW(win->hwnd, wt);
    free(wt);
}

void lui_window_set_size(LuiWindow* win, int w, int h) {
    if (!win) return;
    SetWindowPos(win->hwnd, NULL, 0, 0, w, h, SWP_NOMOVE | SWP_NOZORDER);
}

void lui_window_get_size(LuiWindow* win, int* w, int* h) {
    if (!win) return;
    if (w) *w = win->width;
    if (h) *h = win->height;
}

int lui_window_should_close(LuiWindow* win) {
    return win ? win->should_close : 1;
}

void lui_window_set_should_close(LuiWindow* win, int close) {
    if (win) win->should_close = close;
}

void lui_window_poll_events(LuiWindow* win) {
    MSG msg;
    while (PeekMessageW(&msg, NULL, 0, 0, PM_REMOVE)) {
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
}

void lui_window_swap_buffers(LuiWindow* win) {
    if (win && win->hdc) {
        SwapBuffers(win->hdc);
    }
}

void lui_window_set_callback(LuiWindow* win, LuiEventCallback cb, void* userdata) {
    if (!win) return;
    win->event_cb = cb;
    win->event_userdata = userdata;
}

float lui_window_get_dpi_scale(LuiWindow* win) {
    return win ? win->dpi_scale : 1.0f;
}

void lui_window_set_drag_region(LuiWindow* win, float x, float y, float w, float h) {
    if (!win) return;
    win->drag_x = x;
    win->drag_y = y;
    win->drag_w = w;
    win->drag_h = h;
    win->has_drag_region = 1;
}

void lui_window_begin_drag(LuiWindow* win) {
    if (!win) return;
    ReleaseCapture();
    SendMessageW(win->hwnd, WM_NCLBUTTONDOWN, HTCAPTION, 0);
}

void lui_window_minimize(LuiWindow* win) {
    if (win) ShowWindow(win->hwnd, SW_MINIMIZE);
}

void lui_window_maximize(LuiWindow* win) {
    if (!win) return;
    if (win->is_maximized)
        ShowWindow(win->hwnd, SW_RESTORE);
    else
        ShowWindow(win->hwnd, SW_MAXIMIZE);
}

void lui_window_close(LuiWindow* win) {
    if (win) win->should_close = 1;
}

int lui_window_is_maximized(LuiWindow* win) {
    return win ? win->is_maximized : 0;
}

#endif /* _WIN32 */

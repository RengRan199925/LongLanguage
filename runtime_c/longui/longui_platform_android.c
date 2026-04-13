/*
 * longui_platform_android.c - Android EGL platform layer (stub)
 *
 * Full Android implementation requires NDK integration.
 * This file provides the API skeleton for future development.
 */
#if defined(__ANDROID__)

#define LONGUI_BUILD
#include "longui.h"
#include <EGL/egl.h>
#include <GLES3/gl3.h>
#include <android/native_window.h>
#include <android/native_window_jni.h>
#include <android/log.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#define LOG_TAG "LongUI"
#define LOGI(...) __android_log_print(ANDROID_LOG_INFO, LOG_TAG, __VA_ARGS__)
#define LOGE(...) __android_log_print(ANDROID_LOG_ERROR, LOG_TAG, __VA_ARGS__)

struct LuiWindow {
    EGLDisplay    egl_display;
    EGLSurface    egl_surface;
    EGLContext    egl_context;
    ANativeWindow* native_window;
    int           width, height;
    float         dpi_scale;
    int           should_close;
    int           flags;

    LuiEventCallback event_cb;
    void*            event_userdata;

    float drag_x, drag_y, drag_w, drag_h;
    int   has_drag_region;
    float mouse_x, mouse_y;
};

static struct timespec _start_time;
static int _timer_init = 0;

static void init_timer(void) {
    if (!_timer_init) {
        clock_gettime(CLOCK_MONOTONIC, &_start_time);
        _timer_init = 1;
    }
}

double lui_get_time(void) {
    init_timer();
    struct timespec now;
    clock_gettime(CLOCK_MONOTONIC, &now);
    return (double)(now.tv_sec - _start_time.tv_sec) +
           (double)(now.tv_nsec - _start_time.tv_nsec) / 1e9;
}

/*
 * On Android, window creation is driven by the Activity lifecycle.
 * lui_window_create should be called from native_activity's onNativeWindowCreated.
 * The ANativeWindow* must be passed through the title parameter (cast) or
 * through a separate initialization function.
 */

LuiWindow* lui_window_create(const char* title, int w, int h, int flags) {
    init_timer();
    LOGI("LongUI: Android platform - window create requested (%dx%d)", w, h);

    LuiWindow* win = (LuiWindow*)calloc(1, sizeof(LuiWindow));
    if (!win) return NULL;

    win->width = w;
    win->height = h;
    win->dpi_scale = 2.0f;
    win->flags = flags;

    /* EGL initialization would happen here when native_window is available */
    /* For now, this is a placeholder for the Android build target */

    return win;
}

void lui_window_destroy(LuiWindow* win) {
    if (!win) return;
    if (win->egl_display != EGL_NO_DISPLAY) {
        eglMakeCurrent(win->egl_display, EGL_NO_SURFACE, EGL_NO_SURFACE, EGL_NO_CONTEXT);
        if (win->egl_context != EGL_NO_CONTEXT)
            eglDestroyContext(win->egl_display, win->egl_context);
        if (win->egl_surface != EGL_NO_SURFACE)
            eglDestroySurface(win->egl_display, win->egl_surface);
        eglTerminate(win->egl_display);
    }
    free(win);
}

void lui_window_set_title(LuiWindow* win, const char* title) { (void)win; (void)title; }
void lui_window_set_size(LuiWindow* win, int w, int h) { (void)win; (void)w; (void)h; }
void lui_window_get_size(LuiWindow* win, int* w, int* h) {
    if (w) *w = win ? win->width : 0;
    if (h) *h = win ? win->height : 0;
}
int  lui_window_should_close(LuiWindow* win) { return win ? win->should_close : 1; }
void lui_window_set_should_close(LuiWindow* win, int c) { if (win) win->should_close = c; }
void lui_window_poll_events(LuiWindow* win) { (void)win; }
void lui_window_swap_buffers(LuiWindow* win) {
    if (win && win->egl_display != EGL_NO_DISPLAY && win->egl_surface != EGL_NO_SURFACE)
        eglSwapBuffers(win->egl_display, win->egl_surface);
}
void lui_window_set_callback(LuiWindow* win, LuiEventCallback cb, void* ud) {
    if (win) { win->event_cb = cb; win->event_userdata = ud; }
}
float lui_window_get_dpi_scale(LuiWindow* win) { return win ? win->dpi_scale : 2.0f; }
void lui_window_set_drag_region(LuiWindow* win, float x, float y, float w, float h) { (void)win; }
void lui_window_begin_drag(LuiWindow* win) { (void)win; }
void lui_window_minimize(LuiWindow* win) { (void)win; }
void lui_window_maximize(LuiWindow* win) { (void)win; }
void lui_window_close(LuiWindow* win) { if (win) win->should_close = 1; }
int  lui_window_is_maximized(LuiWindow* win) { return 0; }

#endif /* __ANDROID__ */

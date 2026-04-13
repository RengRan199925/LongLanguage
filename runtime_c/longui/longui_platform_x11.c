/*
 * longui_platform_x11.c - Linux X11 + GLX borderless window + OpenGL context
 */
#if defined(__linux__) && !defined(__ANDROID__)

#define LONGUI_BUILD
#include "longui.h"
#include <X11/Xlib.h>
#include <X11/Xutil.h>
#include <X11/Xatom.h>
#include <X11/keysym.h>
#include <GL/gl.h>
#include <GL/glx.h>
#include <stdlib.h>
#include <string.h>
#include <stdio.h>
#include <time.h>
#include <dlfcn.h>

typedef GLXContext (*PFNGLXCREATECONTEXTATTRIBSARBPROC)(Display*, GLXFBConfig, GLXContext, Bool, const int*);

#define GLX_CONTEXT_MAJOR_VERSION_ARB  0x2091
#define GLX_CONTEXT_MINOR_VERSION_ARB  0x2092
#define GLX_CONTEXT_PROFILE_MASK_ARB   0x9126
#define GLX_CONTEXT_CORE_PROFILE_BIT_ARB 0x00000001

struct LuiWindow {
    Display*     dpy;
    Window       win;
    GLXContext   glctx;
    GLXFBConfig  fbconfig;
    Colormap     cmap;
    Atom         wm_delete;
    int          width, height;
    float        dpi_scale;
    int          should_close;
    int          is_maximized;
    int          flags;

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

static void dispatch_event(LuiWindow* win, LuiEvent* ev) {
    if (win->event_cb) win->event_cb(win, ev, win->event_userdata);
}

LuiWindow* lui_window_create(const char* title, int w, int h, int flags) {
    init_timer();

    Display* dpy = XOpenDisplay(NULL);
    if (!dpy) {
        fprintf(stderr, "LongUI: Cannot open X display\n");
        return NULL;
    }

    /* Choose framebuffer config */
    int visual_attribs[] = {
        GLX_X_RENDERABLE, True,
        GLX_DRAWABLE_TYPE, GLX_WINDOW_BIT,
        GLX_RENDER_TYPE, GLX_RGBA_BIT,
        GLX_X_VISUAL_TYPE, GLX_TRUE_COLOR,
        GLX_RED_SIZE, 8, GLX_GREEN_SIZE, 8, GLX_BLUE_SIZE, 8, GLX_ALPHA_SIZE, 8,
        GLX_DEPTH_SIZE, 24, GLX_STENCIL_SIZE, 8,
        GLX_DOUBLEBUFFER, True,
        None
    };

    int fb_count;
    GLXFBConfig* fbc = glXChooseFBConfig(dpy, DefaultScreen(dpy), visual_attribs, &fb_count);
    if (!fbc || fb_count == 0) {
        fprintf(stderr, "LongUI: No suitable framebuffer config\n");
        XCloseDisplay(dpy);
        return NULL;
    }
    GLXFBConfig best_fbc = fbc[0];
    XFree(fbc);

    XVisualInfo* vi = glXGetVisualFromFBConfig(dpy, best_fbc);
    if (!vi) {
        XCloseDisplay(dpy);
        return NULL;
    }

    Window root = RootWindow(dpy, vi->screen);
    Colormap cmap = XCreateColormap(dpy, root, vi->visual, AllocNone);

    XSetWindowAttributes swa;
    swa.colormap = cmap;
    swa.event_mask = ExposureMask | KeyPressMask | KeyReleaseMask |
                     ButtonPressMask | ButtonReleaseMask | PointerMotionMask |
                     StructureNotifyMask | FocusChangeMask;
    swa.override_redirect = (flags & LUI_WINDOW_BORDERLESS) ? True : False;

    int sx = (flags & LUI_WINDOW_CENTERED) ? (DisplayWidth(dpy, vi->screen) - w) / 2 : 0;
    int sy = (flags & LUI_WINDOW_CENTERED) ? (DisplayHeight(dpy, vi->screen) - h) / 2 : 0;

    Window xwin = XCreateWindow(dpy, root, sx, sy, w, h, 0,
        vi->depth, InputOutput, vi->visual,
        CWColormap | CWEventMask | CWOverrideRedirect, &swa);

    XFree(vi);

    if (!xwin) {
        XCloseDisplay(dpy);
        return NULL;
    }

    /* Remove window decorations for borderless */
    if (flags & LUI_WINDOW_BORDERLESS) {
        Atom motif_hints = XInternAtom(dpy, "_MOTIF_WM_HINTS", False);
        struct { unsigned long flags, functions, decorations; long input_mode; unsigned long status; } hints;
        memset(&hints, 0, sizeof(hints));
        hints.flags = 2; /* MWM_HINTS_DECORATIONS */
        hints.decorations = 0;
        XChangeProperty(dpy, xwin, motif_hints, motif_hints, 32, PropModeReplace,
                        (unsigned char*)&hints, 5);
    }

    XStoreName(dpy, xwin, title);

    Atom wm_delete = XInternAtom(dpy, "WM_DELETE_WINDOW", False);
    XSetWMProtocols(dpy, xwin, &wm_delete, 1);

    /* Create OpenGL context */
    PFNGLXCREATECONTEXTATTRIBSARBPROC glXCreateContextAttribsARB =
        (PFNGLXCREATECONTEXTATTRIBSARBPROC)glXGetProcAddressARB(
            (const GLubyte*)"glXCreateContextAttribsARB");

    GLXContext ctx = NULL;
    if (glXCreateContextAttribsARB) {
        int ctx_attribs[] = {
            GLX_CONTEXT_MAJOR_VERSION_ARB, 3,
            GLX_CONTEXT_MINOR_VERSION_ARB, 3,
            GLX_CONTEXT_PROFILE_MASK_ARB, GLX_CONTEXT_CORE_PROFILE_BIT_ARB,
            None
        };
        ctx = glXCreateContextAttribsARB(dpy, best_fbc, NULL, True, ctx_attribs);
    }
    if (!ctx) {
        ctx = glXCreateNewContext(dpy, best_fbc, GLX_RGBA_TYPE, NULL, True);
    }
    if (!ctx) {
        XDestroyWindow(dpy, xwin);
        XCloseDisplay(dpy);
        return NULL;
    }

    glXMakeCurrent(dpy, xwin, ctx);

    /* VSync */
    typedef void (*PFNGLXSWAPINTERVALEXTPROC)(Display*, GLXDrawable, int);
    PFNGLXSWAPINTERVALEXTPROC glXSwapIntervalEXT =
        (PFNGLXSWAPINTERVALEXTPROC)glXGetProcAddressARB(
            (const GLubyte*)"glXSwapIntervalEXT");
    if (glXSwapIntervalEXT && (flags & LUI_WINDOW_VSYNC)) {
        glXSwapIntervalEXT(dpy, xwin, 1);
    }

    XMapWindow(dpy, xwin);
    XFlush(dpy);

    LuiWindow* win = (LuiWindow*)calloc(1, sizeof(LuiWindow));
    win->dpy = dpy;
    win->win = xwin;
    win->glctx = ctx;
    win->fbconfig = best_fbc;
    win->cmap = cmap;
    win->wm_delete = wm_delete;
    win->width = w;
    win->height = h;
    win->dpi_scale = 1.0f;
    win->flags = flags;

    return win;
}

void lui_window_destroy(LuiWindow* win) {
    if (!win) return;
    glXMakeCurrent(win->dpy, None, NULL);
    glXDestroyContext(win->dpy, win->glctx);
    XDestroyWindow(win->dpy, win->win);
    XFreeColormap(win->dpy, win->cmap);
    XCloseDisplay(win->dpy);
    free(win);
}

void lui_window_set_title(LuiWindow* win, const char* title) {
    if (win) XStoreName(win->dpy, win->win, title);
}

void lui_window_set_size(LuiWindow* win, int w, int h) {
    if (win) XResizeWindow(win->dpy, win->win, w, h);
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
    if (!win) return;
    LuiEvent ev;

    while (XPending(win->dpy)) {
        XEvent xev;
        XNextEvent(win->dpy, &xev);
        memset(&ev, 0, sizeof(ev));

        switch (xev.type) {
        case ConfigureNotify:
            if (xev.xconfigure.width != win->width || xev.xconfigure.height != win->height) {
                win->width = xev.xconfigure.width;
                win->height = xev.xconfigure.height;
                ev.type = LUI_EVENT_RESIZE;
                ev.resize.width = win->width;
                ev.resize.height = win->height;
                dispatch_event(win, &ev);
            }
            break;

        case MotionNotify:
            win->mouse_x = (float)xev.xmotion.x;
            win->mouse_y = (float)xev.xmotion.y;
            ev.type = LUI_EVENT_MOUSE_MOVE;
            ev.mouse.x = win->mouse_x;
            ev.mouse.y = win->mouse_y;
            dispatch_event(win, &ev);
            break;

        case ButtonPress:
            if (xev.xbutton.button <= 3) {
                ev.type = LUI_EVENT_MOUSE_DOWN;
                ev.mouse.x = (float)xev.xbutton.x;
                ev.mouse.y = (float)xev.xbutton.y;
                ev.mouse.button = xev.xbutton.button - 1;
                dispatch_event(win, &ev);
            } else if (xev.xbutton.button == 4 || xev.xbutton.button == 5) {
                ev.type = LUI_EVENT_MOUSE_SCROLL;
                ev.scroll.y_offset = (xev.xbutton.button == 4) ? 1.0f : -1.0f;
                dispatch_event(win, &ev);
            }
            break;

        case ButtonRelease:
            if (xev.xbutton.button <= 3) {
                ev.type = LUI_EVENT_MOUSE_UP;
                ev.mouse.x = (float)xev.xbutton.x;
                ev.mouse.y = (float)xev.xbutton.y;
                ev.mouse.button = xev.xbutton.button - 1;
                dispatch_event(win, &ev);
            }
            break;

        case KeyPress: {
            KeySym ksym = XLookupKeysym(&xev.xkey, 0);
            ev.type = LUI_EVENT_KEY_DOWN;
            ev.key.key = (int)ksym;
            ev.key.mods = 0;
            if (xev.xkey.state & ShiftMask) ev.key.mods |= 1;
            if (xev.xkey.state & ControlMask) ev.key.mods |= 2;
            if (xev.xkey.state & Mod1Mask) ev.key.mods |= 4;
            dispatch_event(win, &ev);

            char buf[8];
            int len = XLookupString(&xev.xkey, buf, sizeof(buf), NULL, NULL);
            if (len > 0 && (unsigned char)buf[0] >= 32) {
                ev.type = LUI_EVENT_TEXT_INPUT;
                ev.text.codepoint = (uint32_t)(unsigned char)buf[0];
                dispatch_event(win, &ev);
            }
            break;
        }

        case KeyRelease: {
            KeySym ksym = XLookupKeysym(&xev.xkey, 0);
            ev.type = LUI_EVENT_KEY_UP;
            ev.key.key = (int)ksym;
            dispatch_event(win, &ev);
            break;
        }

        case FocusIn:
            ev.type = LUI_EVENT_FOCUS;
            dispatch_event(win, &ev);
            break;

        case FocusOut:
            ev.type = LUI_EVENT_BLUR;
            dispatch_event(win, &ev);
            break;

        case ClientMessage:
            if ((Atom)xev.xclient.data.l[0] == win->wm_delete) {
                ev.type = LUI_EVENT_CLOSE;
                dispatch_event(win, &ev);
                win->should_close = 1;
            }
            break;
        }
    }
}

void lui_window_swap_buffers(LuiWindow* win) {
    if (win) glXSwapBuffers(win->dpy, win->win);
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
    win->drag_x = x; win->drag_y = y;
    win->drag_w = w; win->drag_h = h;
    win->has_drag_region = 1;
}

void lui_window_begin_drag(LuiWindow* win) { (void)win; }
void lui_window_minimize(LuiWindow* win) {
    if (win) XIconifyWindow(win->dpy, win->win, DefaultScreen(win->dpy));
}
void lui_window_maximize(LuiWindow* win) { (void)win; }
void lui_window_close(LuiWindow* win) { if (win) win->should_close = 1; }
int lui_window_is_maximized(LuiWindow* win) { return win ? win->is_maximized : 0; }

#endif /* __linux__ && !__ANDROID__ */

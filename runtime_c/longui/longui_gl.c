/*
 * longui_gl.c - Minimal OpenGL function loader
 */
#include "longui_gl.h"

#ifdef _WIN32
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
typedef PROC (*PFNWGLGETPROCADDRESS)(LPCSTR);
static HMODULE gl_lib = NULL;
#else
#include <dlfcn.h>
static void* gl_lib = NULL;
#endif

/* Define function pointers */
#define X(ret, name, params) ret (APIENTRY *name##_) params = NULL;
LUI_GL_FUNCS
#undef X

static void* gl_get_proc(const char* name) {
#ifdef _WIN32
    void* p = (void*)wglGetProcAddress(name);
    if (!p || p == (void*)0x1 || p == (void*)0x2 || p == (void*)0x3 || p == (void*)-1) {
        if (!gl_lib) gl_lib = LoadLibraryW(L"opengl32.dll");
        p = (void*)GetProcAddress(gl_lib, name);
    }
    return p;
#else
    if (!gl_lib) gl_lib = dlopen("libGL.so.1", RTLD_LAZY | RTLD_GLOBAL);
    if (!gl_lib) gl_lib = dlopen("libGL.so", RTLD_LAZY | RTLD_GLOBAL);
    return gl_lib ? dlsym(gl_lib, name) : NULL;
#endif
}

int lui_gl_load(void) {
    int ok = 1;
#define X(ret, name, params) \
    name##_ = (ret (APIENTRY *) params) gl_get_proc(#name); \
    if (!name##_) ok = 0;
    LUI_GL_FUNCS
#undef X
    return ok;
}

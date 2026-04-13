/*
 * longui_internal.h - Shared internal definitions between longui modules
 */
#ifndef LONGUI_INTERNAL_H
#define LONGUI_INTERNAL_H

#include "longui.h"
#include "longui_gl.h"

#define MAX_QUADS       8192
#define MAX_VERTICES    (MAX_QUADS * 4)
#define MAX_INDICES     (MAX_QUADS * 6)
#define MAX_TEXTURES    256
#define MAX_STATE_STACK 64

/* Vertex layout */
typedef struct {
    float x, y;
    float u, v;
    float r, g, b, a;
    float params[4];
    float rect[4];
    float color2[4];
} LuiVertex;

/* Shape type constants for shader */
#define SHAPE_RECT        0.0f
#define SHAPE_CIRCLE      1.0f
#define SHAPE_SHADOW      2.0f
#define SHAPE_TEXT         3.0f
#define SHAPE_IMAGE        4.0f
#define SHAPE_GRADIENT_V  5.0f
#define SHAPE_GRADIENT_H  6.0f
#define SHAPE_OUTLINE     7.0f

typedef struct {
    float translate_x, translate_y;
    float clip_x, clip_y, clip_w, clip_h;
    int   has_clip;
    float alpha;
} LuiDrawState;

typedef struct {
    GLuint tex_id;
    int    w, h;
    int    used;
} LuiTextureSlot;

struct LuiDrawContext {
    GLuint         shader;
    GLuint         vao, vbo, ebo;
    GLint          u_projection;
    GLint          u_texture;

    LuiVertex      vertices[MAX_VERTICES];
    uint32_t       indices[MAX_INDICES];
    int            quad_count;
    GLuint         current_texture;

    LuiDrawState   state_stack[MAX_STATE_STACK];
    int            state_top;
    LuiDrawState   state;

    int            screen_w, screen_h;
    float          dpi_scale;

    /* white pixel texture */
    GLuint         white_tex;

    /* textures for images */
    LuiTextureSlot textures[MAX_TEXTURES];
};

/* Internal functions shared between modules */
void lui_internal_flush(LuiDrawContext* ctx);
void lui_internal_ensure_texture(LuiDrawContext* ctx, GLuint tex);
void lui_internal_ensure_capacity(LuiDrawContext* ctx);
void lui_internal_emit_quad(LuiDrawContext* ctx,
                            float x, float y, float w, float h,
                            float u0, float v0, float u1, float v1,
                            LuiColor color, float shape_type,
                            float radius, float border_w, float softness,
                            LuiColor color2);

#endif /* LONGUI_INTERNAL_H */

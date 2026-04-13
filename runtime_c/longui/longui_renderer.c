/*
 * longui_renderer.c - OpenGL 3.3 Core 2D rendering engine
 *
 * All shapes rendered via SDF (Signed Distance Field) in fragment shader.
 * Rounded rects, circles, shadows, gradients all computed per-pixel on GPU.
 */
#define LONGUI_BUILD
#include "longui_internal.h"
#include <stdlib.h>
#include <string.h>
#include <math.h>
#include <stdio.h>

/* ========== Shaders ========== */

static const char* vertex_shader_src =
    "#version 330 core\n"
    "layout(location=0) in vec2 a_pos;\n"
    "layout(location=1) in vec2 a_uv;\n"
    "layout(location=2) in vec4 a_color;\n"
    "layout(location=3) in vec4 a_params;\n"
    "layout(location=4) in vec4 a_rect;\n"
    "layout(location=5) in vec4 a_color2;\n"
    "uniform mat4 u_projection;\n"
    "out vec2 v_uv;\n"
    "out vec4 v_color;\n"
    "out vec4 v_params;\n"
    "out vec4 v_rect;\n"
    "out vec4 v_color2;\n"
    "void main() {\n"
    "    gl_Position = u_projection * vec4(a_pos, 0.0, 1.0);\n"
    "    v_uv = a_uv;\n"
    "    v_color = a_color;\n"
    "    v_params = a_params;\n"
    "    v_rect = a_rect;\n"
    "    v_color2 = a_color2;\n"
    "}\n";

static const char* fragment_shader_src =
    "#version 330 core\n"
    "in vec2 v_uv;\n"
    "in vec4 v_color;\n"
    "in vec4 v_params;\n"
    "in vec4 v_rect;\n"
    "in vec4 v_color2;\n"
    "uniform sampler2D u_texture;\n"
    "out vec4 frag_color;\n"
    "\n"
    "float roundedBoxSDF(vec2 p, vec2 b, float r) {\n"
    "    vec2 q = abs(p) - b + vec2(r);\n"
    "    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;\n"
    "}\n"
    "\n"
    "void main() {\n"
    "    float shape = v_params.x;\n"
    "    float radius = v_params.y;\n"
    "    float border_w = v_params.z;\n"
    "    float softness = v_params.w;\n"
    "    vec2 rect_size = v_rect.xy;\n"
    "\n"
    "    if (shape == 3.0) {\n"
    "        float a = texture(u_texture, v_uv).r;\n"
    "        frag_color = vec4(v_color.rgb, v_color.a * a);\n"
    "        return;\n"
    "    }\n"
    "\n"
    "    if (shape == 4.0) {\n"
    "        vec4 tex = texture(u_texture, v_uv);\n"
    "        if (radius > 0.0 && rect_size.x > 0.0) {\n"
    "            vec2 p = v_uv * rect_size - rect_size * 0.5;\n"
    "            float d = roundedBoxSDF(p, rect_size * 0.5, radius);\n"
    "            float aa = 1.0 - smoothstep(-1.0, 1.0, d);\n"
    "            tex.a *= aa;\n"
    "        }\n"
    "        frag_color = tex * v_color;\n"
    "        return;\n"
    "    }\n"
    "\n"
    "    vec2 half_size = rect_size * 0.5;\n"
    "    vec2 p = v_uv * rect_size - half_size;\n"
    "\n"
    "    if (shape == 1.0) {\n"
    "        float d = length(p) - half_size.x;\n"
    "        float aa = 1.0 - smoothstep(-1.0, 1.0, d);\n"
    "        frag_color = vec4(v_color.rgb, v_color.a * aa);\n"
    "        return;\n"
    "    }\n"
    "\n"
    "    float d = roundedBoxSDF(p, half_size, radius);\n"
    "\n"
    "    if (shape == 2.0) {\n"
    "        float sigma = max(softness, 1.0);\n"
    "        float outer_d = max(d, 0.0);\n"
    "        float a = exp(-0.5 * (outer_d * outer_d) / (sigma * sigma));\n"
    "        frag_color = vec4(v_color.rgb, v_color.a * a);\n"
    "        return;\n"
    "    }\n"
    "\n"
    "    if (shape == 7.0) {\n"
    "        float outer = 1.0 - smoothstep(-1.0, 1.0, d);\n"
    "        float inner = 1.0 - smoothstep(-1.0, 1.0, d + border_w);\n"
    "        float a = outer - inner;\n"
    "        frag_color = vec4(v_color.rgb, v_color.a * a);\n"
    "        return;\n"
    "    }\n"
    "\n"
    "    float aa = 1.0 - smoothstep(-1.0, 1.0, d);\n"
    "\n"
    "    if (shape == 5.0) {\n"
    "        float t = v_uv.y;\n"
    "        vec4 c = mix(v_color, v_color2, t);\n"
    "        frag_color = vec4(c.rgb, c.a * aa);\n"
    "        return;\n"
    "    }\n"
    "\n"
    "    if (shape == 6.0) {\n"
    "        float t = v_uv.x;\n"
    "        vec4 c = mix(v_color, v_color2, t);\n"
    "        frag_color = vec4(c.rgb, c.a * aa);\n"
    "        return;\n"
    "    }\n"
    "\n"
    "    frag_color = vec4(v_color.rgb, v_color.a * aa);\n"
    "}\n";

/* ========== Shader Compilation ========== */

static GLuint compile_shader(GLenum type, const char* src) {
    GLuint s = glCreateShader_(type);
    glShaderSource_(s, 1, &src, NULL);
    glCompileShader_(s);
    GLint ok;
    glGetShaderiv_(s, GL_COMPILE_STATUS, &ok);
    if (!ok) {
        char log[1024];
        glGetShaderInfoLog_(s, sizeof(log), NULL, log);
        fprintf(stderr, "LongUI shader error: %s\n", log);
        glDeleteShader_(s);
        return 0;
    }
    return s;
}

static GLuint create_program(const char* vs_src, const char* fs_src) {
    GLuint vs = compile_shader(GL_VERTEX_SHADER, vs_src);
    GLuint fs = compile_shader(GL_FRAGMENT_SHADER, fs_src);
    if (!vs || !fs) return 0;
    GLuint prog = glCreateProgram_();
    glAttachShader_(prog, vs);
    glAttachShader_(prog, fs);
    glLinkProgram_(prog);
    GLint ok;
    glGetProgramiv_(prog, GL_LINK_STATUS, &ok);
    if (!ok) {
        char log[1024];
        glGetProgramInfoLog_(prog, sizeof(log), NULL, log);
        fprintf(stderr, "LongUI link error: %s\n", log);
    }
    glDeleteShader_(vs);
    glDeleteShader_(fs);
    return prog;
}

/* ========== Internal Functions ========== */

void lui_internal_flush(LuiDrawContext* ctx) {
    if (ctx->quad_count == 0) return;
    glBindVertexArray_(ctx->vao);
    glBindBuffer_(GL_ARRAY_BUFFER, ctx->vbo);
    glBufferSubData_(GL_ARRAY_BUFFER, 0,
                     sizeof(LuiVertex) * ctx->quad_count * 4, ctx->vertices);
    glBindTexture_(GL_TEXTURE_2D, ctx->current_texture);
    glDrawElements_(GL_TRIANGLES, ctx->quad_count * 6, 0x1405, NULL);
    ctx->quad_count = 0;
}

void lui_internal_ensure_texture(LuiDrawContext* ctx, GLuint tex) {
    if (ctx->current_texture != tex) {
        lui_internal_flush(ctx);
        ctx->current_texture = tex;
    }
}

void lui_internal_ensure_capacity(LuiDrawContext* ctx) {
    if (ctx->quad_count >= MAX_QUADS)
        lui_internal_flush(ctx);
}

void lui_internal_emit_quad(LuiDrawContext* ctx,
                            float x, float y, float w, float h,
                            float u0, float v0, float u1, float v1,
                            LuiColor color, float shape_type,
                            float radius, float border_w, float softness,
                            LuiColor color2) {
    lui_internal_ensure_capacity(ctx);

    float tx = ctx->state.translate_x;
    float ty = ctx->state.translate_y;
    float alpha = ctx->state.alpha;

    float cr = color.r / 255.0f, cg = color.g / 255.0f;
    float cb = color.b / 255.0f, ca = (color.a / 255.0f) * alpha;
    float c2r = color2.r / 255.0f, c2g = color2.g / 255.0f;
    float c2b = color2.b / 255.0f, c2a = (color2.a / 255.0f) * alpha;

    int base = ctx->quad_count * 4;
    LuiVertex* v = &ctx->vertices[base];

    float px = x + tx, py = y + ty;

    for (int i = 0; i < 4; i++) {
        v[i].r = cr; v[i].g = cg; v[i].b = cb; v[i].a = ca;
        v[i].params[0] = shape_type; v[i].params[1] = radius;
        v[i].params[2] = border_w;   v[i].params[3] = softness;
        v[i].rect[0] = w; v[i].rect[1] = h;
        v[i].rect[2] = 0; v[i].rect[3] = 0;
        v[i].color2[0] = c2r; v[i].color2[1] = c2g;
        v[i].color2[2] = c2b; v[i].color2[3] = c2a;
    }

    v[0].x = px;     v[0].y = py;     v[0].u = u0; v[0].v = v0;
    v[1].x = px + w; v[1].y = py;     v[1].u = u1; v[1].v = v0;
    v[2].x = px + w; v[2].y = py + h; v[2].u = u1; v[2].v = v1;
    v[3].x = px;     v[3].y = py + h; v[3].u = u0; v[3].v = v1;

    ctx->quad_count++;
}

/* ========== Public API Implementation ========== */

LuiDrawContext* lui_draw_create(void) {
    if (!lui_gl_load()) {
        fprintf(stderr, "LongUI: Failed to load OpenGL functions\n");
        return NULL;
    }

    LuiDrawContext* ctx = (LuiDrawContext*)calloc(1, sizeof(LuiDrawContext));
    if (!ctx) return NULL;

    ctx->shader = create_program(vertex_shader_src, fragment_shader_src);
    if (!ctx->shader) { free(ctx); return NULL; }

    ctx->u_projection = glGetUniformLocation_(ctx->shader, "u_projection");
    ctx->u_texture = glGetUniformLocation_(ctx->shader, "u_texture");

    glGenVertexArrays_(1, &ctx->vao);
    glGenBuffers_(1, &ctx->vbo);
    glGenBuffers_(1, &ctx->ebo);

    glBindVertexArray_(ctx->vao);
    glBindBuffer_(GL_ARRAY_BUFFER, ctx->vbo);
    glBufferData_(GL_ARRAY_BUFFER, sizeof(LuiVertex) * MAX_VERTICES, NULL, GL_DYNAMIC_DRAW);

    {
        uint32_t* idx = ctx->indices;
        for (int i = 0; i < MAX_QUADS; i++) {
            uint32_t base = i * 4;
            *idx++ = base; *idx++ = base + 1; *idx++ = base + 2;
            *idx++ = base + 2; *idx++ = base + 3; *idx++ = base;
        }
    }
    glBindBuffer_(GL_ELEMENT_ARRAY_BUFFER, ctx->ebo);
    glBufferData_(GL_ELEMENT_ARRAY_BUFFER, sizeof(ctx->indices), ctx->indices, GL_STATIC_DRAW);

    GLsizei stride = sizeof(LuiVertex);
    glEnableVertexAttribArray_(0);
    glVertexAttribPointer_(0, 2, GL_FLOAT, GL_FALSE, stride, (void*)offsetof(LuiVertex, x));
    glEnableVertexAttribArray_(1);
    glVertexAttribPointer_(1, 2, GL_FLOAT, GL_FALSE, stride, (void*)offsetof(LuiVertex, u));
    glEnableVertexAttribArray_(2);
    glVertexAttribPointer_(2, 4, GL_FLOAT, GL_FALSE, stride, (void*)offsetof(LuiVertex, r));
    glEnableVertexAttribArray_(3);
    glVertexAttribPointer_(3, 4, GL_FLOAT, GL_FALSE, stride, (void*)offsetof(LuiVertex, params));
    glEnableVertexAttribArray_(4);
    glVertexAttribPointer_(4, 4, GL_FLOAT, GL_FALSE, stride, (void*)offsetof(LuiVertex, rect));
    glEnableVertexAttribArray_(5);
    glVertexAttribPointer_(5, 4, GL_FLOAT, GL_FALSE, stride, (void*)offsetof(LuiVertex, color2));

    glBindVertexArray_(0);

    /* White pixel texture */
    {
        uint32_t white = 0xFFFFFFFF;
        glGenTextures_(1, &ctx->white_tex);
        glBindTexture_(GL_TEXTURE_2D, ctx->white_tex);
        glTexImage2D_(GL_TEXTURE_2D, 0, GL_RGBA8, 1, 1, 0, GL_RGBA, GL_UNSIGNED_BYTE, &white);
        glTexParameteri_(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
        glTexParameteri_(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
    }

    ctx->state.alpha = 1.0f;
    ctx->current_texture = ctx->white_tex;

    return ctx;
}

void lui_draw_destroy(LuiDrawContext* ctx) {
    if (!ctx) return;
    if (ctx->shader) glDeleteProgram_(ctx->shader);
    if (ctx->vao) glDeleteVertexArrays_(1, &ctx->vao);
    if (ctx->vbo) glDeleteBuffers_(1, &ctx->vbo);
    if (ctx->ebo) glDeleteBuffers_(1, &ctx->ebo);
    if (ctx->white_tex) glDeleteTextures_(1, &ctx->white_tex);
    for (int i = 0; i < MAX_TEXTURES; i++) {
        if (ctx->textures[i].used && ctx->textures[i].tex_id)
            glDeleteTextures_(1, &ctx->textures[i].tex_id);
    }
    free(ctx);
}

void lui_draw_begin(LuiDrawContext* ctx, int width, int height, float dpi_scale) {
    ctx->screen_w = width;
    ctx->screen_h = height;
    ctx->dpi_scale = dpi_scale;
    ctx->quad_count = 0;
    ctx->state_top = 0;
    ctx->state.translate_x = 0;
    ctx->state.translate_y = 0;
    ctx->state.has_clip = 0;
    ctx->state.alpha = 1.0f;
    ctx->current_texture = ctx->white_tex;

    glViewport_(0, 0, width, height);
    glDisable_(GL_SCISSOR_TEST);
    glEnable_(GL_BLEND);
    glBlendFunc_(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
    glUseProgram_(ctx->shader);

    float proj[16] = {0};
    proj[0] = 2.0f / width;
    proj[5] = -2.0f / height;
    proj[10] = -1.0f;
    proj[12] = -1.0f;
    proj[13] = 1.0f;
    proj[15] = 1.0f;
    glUniformMatrix4fv_(ctx->u_projection, 1, GL_FALSE, proj);

    glActiveTexture_(GL_TEXTURE0);
    glUniform1i_(ctx->u_texture, 0);
}

void lui_draw_end(LuiDrawContext* ctx) {
    lui_internal_flush(ctx);
    glDisable_(GL_SCISSOR_TEST);
    glBindVertexArray_(0);
    glUseProgram_(0);
}

void lui_draw_save(LuiDrawContext* ctx) {
    if (ctx->state_top < MAX_STATE_STACK - 1)
        ctx->state_stack[ctx->state_top++] = ctx->state;
}

void lui_draw_restore(LuiDrawContext* ctx) {
    if (ctx->state_top > 0) {
        lui_internal_flush(ctx);
        ctx->state = ctx->state_stack[--ctx->state_top];
        if (ctx->state.has_clip) {
            glEnable_(GL_SCISSOR_TEST);
            glScissor_((GLint)ctx->state.clip_x,
                       ctx->screen_h - (GLint)(ctx->state.clip_y + ctx->state.clip_h),
                       (GLsizei)ctx->state.clip_w, (GLsizei)ctx->state.clip_h);
        } else {
            glDisable_(GL_SCISSOR_TEST);
        }
    }
}

void lui_draw_translate(LuiDrawContext* ctx, float x, float y) {
    ctx->state.translate_x += x;
    ctx->state.translate_y += y;
}

void lui_draw_set_clip(LuiDrawContext* ctx, float x, float y, float w, float h) {
    lui_internal_flush(ctx);
    x += ctx->state.translate_x;
    y += ctx->state.translate_y;
    ctx->state.clip_x = x; ctx->state.clip_y = y;
    ctx->state.clip_w = w; ctx->state.clip_h = h;
    ctx->state.has_clip = 1;
    glEnable_(GL_SCISSOR_TEST);
    glScissor_((GLint)x, ctx->screen_h - (GLint)(y + h), (GLsizei)w, (GLsizei)h);
}

void lui_draw_reset_clip(LuiDrawContext* ctx) {
    lui_internal_flush(ctx);
    ctx->state.has_clip = 0;
    glDisable_(GL_SCISSOR_TEST);
}

void lui_draw_set_alpha(LuiDrawContext* ctx, float alpha) {
    ctx->state.alpha = alpha;
}

/* ========== Shape Drawing ========== */

void lui_draw_rect(LuiDrawContext* ctx, float x, float y, float w, float h,
                   float radius, LuiColor color) {
    lui_internal_ensure_texture(ctx, ctx->white_tex);
    LuiColor z = {0,0,0,0};
    lui_internal_emit_quad(ctx, x, y, w, h, 0, 0, 1, 1, color, SHAPE_RECT, radius, 0, 0, z);
}

void lui_draw_rect_outline(LuiDrawContext* ctx, float x, float y, float w, float h,
                           float radius, float thickness, LuiColor color) {
    lui_internal_ensure_texture(ctx, ctx->white_tex);
    LuiColor z = {0,0,0,0};
    lui_internal_emit_quad(ctx, x, y, w, h, 0, 0, 1, 1, color, SHAPE_OUTLINE, radius, thickness, 0, z);
}

void lui_draw_rect_gradient_v(LuiDrawContext* ctx, float x, float y, float w, float h,
                              float radius, LuiColor top, LuiColor bottom) {
    lui_internal_ensure_texture(ctx, ctx->white_tex);
    lui_internal_emit_quad(ctx, x, y, w, h, 0, 0, 1, 1, top, SHAPE_GRADIENT_V, radius, 0, 0, bottom);
}

void lui_draw_rect_gradient_h(LuiDrawContext* ctx, float x, float y, float w, float h,
                              float radius, LuiColor left, LuiColor right) {
    lui_internal_ensure_texture(ctx, ctx->white_tex);
    lui_internal_emit_quad(ctx, x, y, w, h, 0, 0, 1, 1, left, SHAPE_GRADIENT_H, radius, 0, 0, right);
}

void lui_draw_circle(LuiDrawContext* ctx, float cx, float cy, float r, LuiColor color) {
    float s = r * 2;
    lui_internal_ensure_texture(ctx, ctx->white_tex);
    LuiColor z = {0,0,0,0};
    lui_internal_emit_quad(ctx, cx - r, cy - r, s, s, 0, 0, 1, 1, color, SHAPE_CIRCLE, r, 0, 0, z);
}

void lui_draw_circle_outline(LuiDrawContext* ctx, float cx, float cy, float r,
                             float thickness, LuiColor color) {
    float s = r * 2;
    lui_internal_ensure_texture(ctx, ctx->white_tex);
    LuiColor z = {0,0,0,0};
    lui_internal_emit_quad(ctx, cx - r, cy - r, s, s, 0, 0, 1, 1, color, SHAPE_OUTLINE, r, thickness, 0, z);
}

void lui_draw_line(LuiDrawContext* ctx, float x1, float y1, float x2, float y2,
                   float thickness, LuiColor color) {
    float dx = x2 - x1, dy = y2 - y1;
    float len = sqrtf(dx * dx + dy * dy);
    if (len < 0.001f) return;

    float nx = -dy / len * thickness * 0.5f;
    float ny = dx / len * thickness * 0.5f;

    lui_internal_ensure_texture(ctx, ctx->white_tex);
    lui_internal_ensure_capacity(ctx);

    float tx = ctx->state.translate_x;
    float ty = ctx->state.translate_y;
    float alpha = ctx->state.alpha;
    float cr = color.r / 255.0f, cg = color.g / 255.0f;
    float cb = color.b / 255.0f, ca = (color.a / 255.0f) * alpha;

    int base = ctx->quad_count * 4;
    LuiVertex* v = &ctx->vertices[base];
    memset(v, 0, sizeof(LuiVertex) * 4);

    v[0].x = x1 + nx + tx; v[0].y = y1 + ny + ty;
    v[1].x = x2 + nx + tx; v[1].y = y2 + ny + ty;
    v[2].x = x2 - nx + tx; v[2].y = y2 - ny + ty;
    v[3].x = x1 - nx + tx; v[3].y = y1 - ny + ty;

    for (int i = 0; i < 4; i++) {
        v[i].r = cr; v[i].g = cg; v[i].b = cb; v[i].a = ca;
    }

    ctx->quad_count++;
}

void lui_draw_shadow(LuiDrawContext* ctx, float x, float y, float w, float h,
                     float radius, float blur, float spread, LuiColor color) {
    float expand = blur + spread;
    lui_internal_ensure_texture(ctx, ctx->white_tex);
    LuiColor z = {0,0,0,0};
    lui_internal_emit_quad(ctx,
        x - expand, y - expand,
        w + expand * 2, h + expand * 2,
        0, 0, 1, 1,
        color, SHAPE_SHADOW, radius, 0, blur, z);
}

void lui_draw_image(LuiDrawContext* ctx, int img, float x, float y, float w, float h, float radius) {
    if (img < 0 || img >= MAX_TEXTURES || !ctx->textures[img].used) return;
    lui_internal_ensure_texture(ctx, ctx->textures[img].tex_id);
    LuiColor white = {255, 255, 255, 255};
    LuiColor z = {0,0,0,0};
    lui_internal_emit_quad(ctx, x, y, w, h, 0, 0, 1, 1, white, SHAPE_IMAGE, radius, 0, 0, z);
}

void lui_image_get_size(LuiDrawContext* ctx, int img, int* w, int* h) {
    if (img < 0 || img >= MAX_TEXTURES || !ctx->textures[img].used) {
        if (w) *w = 0; if (h) *h = 0; return;
    }
    if (w) *w = ctx->textures[img].w;
    if (h) *h = ctx->textures[img].h;
}

void lui_image_free(LuiDrawContext* ctx, int img) {
    if (img < 0 || img >= MAX_TEXTURES) return;
    if (ctx->textures[img].used) {
        glDeleteTextures_(1, &ctx->textures[img].tex_id);
        ctx->textures[img].used = 0;
    }
}

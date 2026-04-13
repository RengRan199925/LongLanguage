/*
 * longui_text.c - Text rendering with stb_truetype
 *
 * Glyph caching in a texture atlas, on-demand rasterization, full Unicode/CJK.
 */
#define LONGUI_BUILD
#define STB_TRUETYPE_IMPLEMENTATION
#define STBTT_STATIC
#include "stb_truetype.h"
#include "longui_internal.h"
#include <stdlib.h>
#include <string.h>
#include <stdio.h>
#include <math.h>

#define ATLAS_W  2048
#define ATLAS_H  2048
#define MAX_FONTS_T  16
#define MAX_GLYPHS_T 8192

typedef struct {
    stbtt_fontinfo info;
    float          default_size;
    float          ascent, descent, line_gap;
    unsigned char* data;
    int            valid;
} TFont;

typedef struct {
    uint32_t codepoint;
    int      font_id;
    float    size;
    float    u0, v0, u1, v1;
    float    xoff, yoff;
    float    advance;
    int      pw, ph;
    int      valid;
} TGlyph;

static TFont  s_fonts[MAX_FONTS_T];
static int    s_font_count = 0;
static TGlyph s_glyphs[MAX_GLYPHS_T];
static int    s_glyph_count = 0;

static unsigned char* s_atlas = NULL;
static GLuint s_atlas_tex = 0;
static int s_ax = 1, s_ay = 1, s_row_h = 2;
static int s_dirty = 0;

static void init_atlas(void) {
    if (s_atlas) return;
    s_atlas = (unsigned char*)calloc(1, ATLAS_W * ATLAS_H);
    s_atlas[0] = 255;

    glGenTextures_(1, &s_atlas_tex);
    glBindTexture_(GL_TEXTURE_2D, s_atlas_tex);
    glPixelStorei_(GL_UNPACK_ALIGNMENT, 1);
    glTexImage2D_(GL_TEXTURE_2D, 0, GL_R8, ATLAS_W, ATLAS_H, 0,
                  GL_RED, GL_UNSIGNED_BYTE, s_atlas);
    glTexParameteri_(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
    glTexParameteri_(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
    glTexParameteri_(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
    glTexParameteri_(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
}

static void upload_atlas(void) {
    if (!s_dirty || !s_atlas_tex) return;
    glBindTexture_(GL_TEXTURE_2D, s_atlas_tex);
    glPixelStorei_(GL_UNPACK_ALIGNMENT, 1);
    glTexSubImage2D_(GL_TEXTURE_2D, 0, 0, 0, ATLAS_W, ATLAS_H,
                     GL_RED, GL_UNSIGNED_BYTE, s_atlas);
    s_dirty = 0;
}

int lui_font_load(LuiDrawContext* ctx, const char* path, float default_size) {
    (void)ctx;
    if (s_font_count >= MAX_FONTS_T) return -1;
    init_atlas();

    FILE* f = fopen(path, "rb");
    if (!f) { fprintf(stderr, "LongUI: Cannot open font: %s\n", path); return -1; }
    fseek(f, 0, SEEK_END);
    long sz = ftell(f);
    fseek(f, 0, SEEK_SET);
    unsigned char* data = (unsigned char*)malloc(sz);
    if (!data) { fclose(f); return -1; }
    fread(data, 1, sz, f);
    fclose(f);

    int id = s_font_count;
    TFont* font = &s_fonts[id];
    font->data = data;
    font->default_size = default_size;

    if (!stbtt_InitFont(&font->info, data, stbtt_GetFontOffsetForIndex(data, 0))) {
        fprintf(stderr, "LongUI: Invalid font: %s\n", path);
        free(data);
        return -1;
    }

    int asc, desc, gap;
    stbtt_GetFontVMetrics(&font->info, &asc, &desc, &gap);
    float scale = stbtt_ScaleForPixelHeight(&font->info, default_size);
    font->ascent = asc * scale;
    font->descent = desc * scale;
    font->line_gap = gap * scale;
    font->valid = 1;
    s_font_count++;
    return id;
}

int lui_font_load_memory(LuiDrawContext* ctx, const unsigned char* data, int size, float default_size) {
    (void)ctx;
    if (s_font_count >= MAX_FONTS_T) return -1;
    init_atlas();

    unsigned char* copy = (unsigned char*)malloc(size);
    if (!copy) return -1;
    memcpy(copy, data, size);

    int id = s_font_count;
    TFont* font = &s_fonts[id];
    font->data = copy;
    font->default_size = default_size;

    if (!stbtt_InitFont(&font->info, copy, stbtt_GetFontOffsetForIndex(copy, 0))) {
        free(copy);
        return -1;
    }

    int asc, desc, gap;
    stbtt_GetFontVMetrics(&font->info, &asc, &desc, &gap);
    float scale = stbtt_ScaleForPixelHeight(&font->info, default_size);
    font->ascent = asc * scale;
    font->descent = desc * scale;
    font->line_gap = gap * scale;
    font->valid = 1;
    s_font_count++;
    return id;
}

static TGlyph* find_glyph(int fid, uint32_t cp, float qs) {
    for (int i = 0; i < s_glyph_count; i++) {
        TGlyph* g = &s_glyphs[i];
        if (g->valid && g->font_id == fid && g->codepoint == cp && g->size == qs)
            return g;
    }
    return NULL;
}

static TGlyph* cache_glyph(int fid, uint32_t cp, float size) {
    if (fid < 0 || fid >= s_font_count || !s_fonts[fid].valid)
        return NULL;

    float qs = floorf(size * 2.0f + 0.5f) / 2.0f;
    TFont* font = &s_fonts[fid];
    float scale = stbtt_ScaleForPixelHeight(&font->info, qs);
    int gi = stbtt_FindGlyphIndex(&font->info, cp);

    int x0, y0, x1, y1;
    stbtt_GetGlyphBitmapBox(&font->info, gi, scale, scale, &x0, &y0, &x1, &y1);
    int pw = x1 - x0, ph = y1 - y0;

    int adv, lsb;
    stbtt_GetGlyphHMetrics(&font->info, gi, &adv, &lsb);

    int slot = s_glyph_count < MAX_GLYPHS_T ? s_glyph_count++ : 0;
    TGlyph* g = &s_glyphs[slot];
    g->codepoint = cp;
    g->font_id = fid;
    g->size = qs;
    g->advance = adv * scale;
    g->valid = 1;

    if (pw <= 0 || ph <= 0) {
        g->u0 = g->v0 = g->u1 = g->v1 = 0;
        g->xoff = 0; g->yoff = 0;
        g->pw = 0; g->ph = 0;
        return g;
    }

    int pad = 1;
    if (s_ax + pw + pad > ATLAS_W) {
        s_ax = 1;
        s_ay += s_row_h + pad;
        s_row_h = 0;
    }
    if (s_ay + ph + pad > ATLAS_H) {
        /* Atlas full - reset */
        memset(s_atlas, 0, ATLAS_W * ATLAS_H);
        s_atlas[0] = 255;
        s_ax = 2; s_ay = 0; s_row_h = 2;
        s_glyph_count = 0;
        s_dirty = 1;
        slot = s_glyph_count++;
        g = &s_glyphs[slot];
        g->codepoint = cp; g->font_id = fid; g->size = qs;
        g->advance = adv * scale; g->valid = 1;
    }

    unsigned char* dst = s_atlas + s_ay * ATLAS_W + s_ax;
    stbtt_MakeGlyphBitmap(&font->info, dst, pw, ph, ATLAS_W, scale, scale, gi);
    s_dirty = 1;

    g->u0 = (float)s_ax / ATLAS_W;
    g->v0 = (float)s_ay / ATLAS_H;
    g->u1 = (float)(s_ax + pw) / ATLAS_W;
    g->v1 = (float)(s_ay + ph) / ATLAS_H;
    g->xoff = (float)x0;
    g->yoff = (float)y0;
    g->pw = pw; g->ph = ph;

    s_ax += pw + pad;
    if (ph + pad > s_row_h) s_row_h = ph + pad;

    return g;
}

/* UTF-8 decode */
static uint32_t utf8_next(const char** p) {
    const unsigned char* s = (const unsigned char*)*p;
    uint32_t cp; int n;
    if (s[0] < 0x80) { cp = s[0]; n = 1; }
    else if ((s[0] & 0xE0) == 0xC0) { cp = s[0] & 0x1F; n = 2; }
    else if ((s[0] & 0xF0) == 0xE0) { cp = s[0] & 0x0F; n = 3; }
    else if ((s[0] & 0xF8) == 0xF0) { cp = s[0] & 0x07; n = 4; }
    else { *p += 1; return 0xFFFD; }
    for (int i = 1; i < n; i++) {
        if ((s[i] & 0xC0) != 0x80) { *p += 1; return 0xFFFD; }
        cp = (cp << 6) | (s[i] & 0x3F);
    }
    *p += n;
    return cp;
}

void lui_draw_text(LuiDrawContext* ctx, const char* text, float x, float y,
                   float size, LuiColor color, int font_id) {
    if (!text || !*text || font_id < 0 || font_id >= s_font_count) return;
    if (!s_fonts[font_id].valid) return;

    float qs = floorf(size * 2.0f + 0.5f) / 2.0f;
    float scale_ratio = qs / s_fonts[font_id].default_size;
    float baseline = y + s_fonts[font_id].ascent * scale_ratio;
    float cursor = x;

    upload_atlas();
    lui_internal_ensure_texture(ctx, s_atlas_tex);

    const char* p = text;
    while (*p) {
        uint32_t cp = utf8_next(&p);
        if (cp == '\n') {
            cursor = x;
            baseline += qs * 1.3f;
            continue;
        }
        if (cp == '\r') continue;

        TGlyph* g = find_glyph(font_id, cp, qs);
        if (!g) g = cache_glyph(font_id, cp, qs);
        if (!g) { cursor += qs * 0.5f; continue; }

        if (g->pw > 0 && g->ph > 0) {
            upload_atlas();
            lui_internal_ensure_texture(ctx, s_atlas_tex);

            float gx = cursor + g->xoff;
            float gy = baseline + g->yoff;
            LuiColor z = {0,0,0,0};
            lui_internal_emit_quad(ctx, gx, gy, (float)g->pw, (float)g->ph,
                                   g->u0, g->v0, g->u1, g->v1,
                                   color, SHAPE_TEXT, 0, 0, 0, z);
        }
        cursor += g->advance;
    }
}

float lui_text_width(LuiDrawContext* ctx, const char* text, float size, int font_id) {
    (void)ctx;
    if (!text || !*text || font_id < 0 || font_id >= s_font_count) return 0;
    if (!s_fonts[font_id].valid) return 0;

    float qs = floorf(size * 2.0f + 0.5f) / 2.0f;
    float cursor = 0, maxw = 0;
    const char* p = text;
    while (*p) {
        uint32_t cp = utf8_next(&p);
        if (cp == '\n') {
            if (cursor > maxw) maxw = cursor;
            cursor = 0;
            continue;
        }
        if (cp == '\r') continue;
        TGlyph* g = find_glyph(font_id, cp, qs);
        if (!g) g = cache_glyph(font_id, cp, qs);
        if (!g) { cursor += qs * 0.5f; continue; }
        cursor += g->advance;
    }
    return cursor > maxw ? cursor : maxw;
}

float lui_text_height(LuiDrawContext* ctx, float size, int font_id) {
    (void)ctx;
    if (font_id < 0 || font_id >= s_font_count) return size;
    if (!s_fonts[font_id].valid) return size;
    float s = size / s_fonts[font_id].default_size;
    return (s_fonts[font_id].ascent - s_fonts[font_id].descent) * s;
}

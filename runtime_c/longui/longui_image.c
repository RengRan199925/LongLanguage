/*
 * longui_image.c - Image loading via stb_image + OpenGL texture upload
 */
#define LONGUI_BUILD
#define STB_IMAGE_IMPLEMENTATION
#define STBI_ONLY_PNG
#define STBI_ONLY_JPEG
#define STBI_ONLY_BMP
#define STBI_ONLY_GIF
#include "stb_image.h"
#include "longui_internal.h"
#include <stdlib.h>
#include <string.h>
#include <stdio.h>

int lui_image_load(LuiDrawContext* ctx, const char* path) {
    if (!ctx || !path) return -1;

    int w, h, channels;
    unsigned char* data = stbi_load(path, &w, &h, &channels, 4);
    if (!data) {
        fprintf(stderr, "LongUI: Cannot load image: %s\n", path);
        return -1;
    }

    int slot = -1;
    for (int i = 0; i < MAX_TEXTURES; i++) {
        if (!ctx->textures[i].used) { slot = i; break; }
    }
    if (slot < 0) { stbi_image_free(data); return -1; }

    GLuint tex;
    glGenTextures_(1, &tex);
    glBindTexture_(GL_TEXTURE_2D, tex);
    glTexImage2D_(GL_TEXTURE_2D, 0, GL_RGBA8, w, h, 0, GL_RGBA, GL_UNSIGNED_BYTE, data);
    glTexParameteri_(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
    glTexParameteri_(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
    glTexParameteri_(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
    glTexParameteri_(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);

    stbi_image_free(data);

    ctx->textures[slot].tex_id = tex;
    ctx->textures[slot].w = w;
    ctx->textures[slot].h = h;
    ctx->textures[slot].used = 1;

    return slot;
}

int lui_image_load_memory(LuiDrawContext* ctx, const unsigned char* data, int size) {
    if (!ctx || !data || size <= 0) return -1;

    int w, h, channels;
    unsigned char* pixels = stbi_load_from_memory(data, size, &w, &h, &channels, 4);
    if (!pixels) return -1;

    int slot = -1;
    for (int i = 0; i < MAX_TEXTURES; i++) {
        if (!ctx->textures[i].used) { slot = i; break; }
    }
    if (slot < 0) { stbi_image_free(pixels); return -1; }

    GLuint tex;
    glGenTextures_(1, &tex);
    glBindTexture_(GL_TEXTURE_2D, tex);
    glTexImage2D_(GL_TEXTURE_2D, 0, GL_RGBA8, w, h, 0, GL_RGBA, GL_UNSIGNED_BYTE, pixels);
    glTexParameteri_(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
    glTexParameteri_(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
    glTexParameteri_(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
    glTexParameteri_(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);

    stbi_image_free(pixels);

    ctx->textures[slot].tex_id = tex;
    ctx->textures[slot].w = w;
    ctx->textures[slot].h = h;
    ctx->textures[slot].used = 1;

    return slot;
}

/*
 * longui_anim.c - Animation engine with easing functions
 */
#define LONGUI_BUILD
#include "longui.h"
#include <math.h>

#ifndef M_PI
#define M_PI 3.14159265358979323846
#endif

static float clampf(float v, float lo, float hi) {
    return v < lo ? lo : (v > hi ? hi : v);
}

float lui_ease(float t, LuiEasing easing) {
    t = clampf(t, 0.0f, 1.0f);

    switch (easing) {
    case LUI_EASE_LINEAR:
        return t;

    case LUI_EASE_IN_QUAD:
        return t * t;

    case LUI_EASE_OUT_QUAD:
        return t * (2.0f - t);

    case LUI_EASE_IN_OUT_QUAD:
        return t < 0.5f ? 2.0f * t * t : -1.0f + (4.0f - 2.0f * t) * t;

    case LUI_EASE_IN_CUBIC:
        return t * t * t;

    case LUI_EASE_OUT_CUBIC: {
        float f = t - 1.0f;
        return f * f * f + 1.0f;
    }

    case LUI_EASE_IN_OUT_CUBIC:
        return t < 0.5f
            ? 4.0f * t * t * t
            : (t - 1.0f) * (2.0f * t - 2.0f) * (2.0f * t - 2.0f) + 1.0f;

    case LUI_EASE_OUT_BACK: {
        float c1 = 1.70158f;
        float c3 = c1 + 1.0f;
        float f = t - 1.0f;
        return 1.0f + c3 * f * f * f + c1 * f * f;
    }

    case LUI_EASE_OUT_BOUNCE: {
        float n1 = 7.5625f, d1 = 2.75f;
        if (t < 1.0f / d1)
            return n1 * t * t;
        else if (t < 2.0f / d1) {
            t -= 1.5f / d1;
            return n1 * t * t + 0.75f;
        } else if (t < 2.5f / d1) {
            t -= 2.25f / d1;
            return n1 * t * t + 0.9375f;
        } else {
            t -= 2.625f / d1;
            return n1 * t * t + 0.984375f;
        }
    }

    case LUI_EASE_OUT_ELASTIC: {
        if (t <= 0.0f) return 0.0f;
        if (t >= 1.0f) return 1.0f;
        float p = 0.3f;
        return powf(2.0f, -10.0f * t) * sinf((t - p / 4.0f) * (2.0f * (float)M_PI) / p) + 1.0f;
    }

    case LUI_EASE_SPRING: {
        float freq = 4.71238898f; /* 1.5 * PI */
        float decay = 5.0f;
        return 1.0f - expf(-decay * t) * cosf(freq * t);
    }

    default:
        return t;
    }
}

void lui_anim_init(LuiAnim* anim, float from, float to, float duration_ms, LuiEasing easing) {
    if (!anim) return;
    anim->from = from;
    anim->to = to;
    anim->current = from;
    anim->duration_ms = duration_ms;
    anim->elapsed_ms = 0;
    anim->easing = easing;
    anim->done = 0;
}

void lui_anim_update(LuiAnim* anim, float dt_ms) {
    if (!anim || anim->done) return;
    anim->elapsed_ms += dt_ms;
    if (anim->elapsed_ms >= anim->duration_ms) {
        anim->elapsed_ms = anim->duration_ms;
        anim->current = anim->to;
        anim->done = 1;
    } else {
        float t = anim->elapsed_ms / anim->duration_ms;
        float eased = lui_ease(t, anim->easing);
        anim->current = anim->from + (anim->to - anim->from) * eased;
    }
}

void lui_anim_reset(LuiAnim* anim, float from, float to) {
    if (!anim) return;
    anim->from = from;
    anim->to = to;
    anim->current = from;
    anim->elapsed_ms = 0;
    anim->done = 0;
}

float lui_anim_value(const LuiAnim* anim) {
    return anim ? anim->current : 0;
}

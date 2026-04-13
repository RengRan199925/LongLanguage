#include "gc.h"
#include <stdlib.h>
#include <string.h>
#include <stdio.h>

static GcState gc_state;

void gc_init(void) {
    gc_state.heap_head = NULL;
    gc_state.heap_size = 0;
    gc_state.threshold = 8 * 1024 * 1024;
    gc_state.alloc_count = 0;
}

void gc_shutdown(void) {
    GcHeader *obj = gc_state.heap_head;
    while (obj) {
        GcHeader *next = obj->next;
        if ((obj->flags & 0xF0) == GC_ARRAY_TAG) {
            LongArray *arr = (LongArray *)obj;
            if (arr->items) free(arr->items);
        }
        free(obj);
        obj = next;
    }
    gc_state.heap_head = NULL;
    gc_state.heap_size = 0;
}

void *gc_alloc(size_t size, uint32_t tag) {
    if (gc_state.heap_size > gc_state.threshold) {
        gc_collect();
    }

    GcHeader *obj = (GcHeader *)calloc(1, size);
    if (!obj) {
        gc_collect();
        obj = (GcHeader *)calloc(1, size);
        if (!obj) {
            fprintf(stderr, "致命错误：内存分配失败\n");
            exit(1);
        }
    }

    obj->flags = tag;
    obj->size = (uint32_t)size;
    obj->next = gc_state.heap_head;
    gc_state.heap_head = obj;
    gc_state.heap_size += size;
    gc_state.alloc_count++;

    return obj;
}

void gc_collect(void) {
    /* Mark-and-Sweep: simplified version
       Full implementation would walk the stack for roots.
       For now, sweep all unmarked objects. */
    GcHeader **ptr = &gc_state.heap_head;
    while (*ptr) {
        if (!((*ptr)->flags & GC_MARK_BIT)) {
            GcHeader *unreached = *ptr;
            *ptr = unreached->next;
            gc_state.heap_size -= unreached->size;
            if ((unreached->flags & 0xF0) == GC_ARRAY_TAG) {
                LongArray *arr = (LongArray *)unreached;
                if (arr->items) free(arr->items);
            }
            free(unreached);
        } else {
            (*ptr)->flags &= ~GC_MARK_BIT;
            ptr = &(*ptr)->next;
        }
    }
}

/* String operations */

LongString *long_string_new(const char *data, uint32_t len) {
    size_t total = sizeof(LongString) + len + 1;
    LongString *s = (LongString *)gc_alloc(total, GC_STRING_TAG);
    s->length = len;
    if (data && len > 0) {
        memcpy(s->data, data, len);
    }
    s->data[len] = '\0';
    return s;
}

LongString *long_string_concat(LongString *a, LongString *b) {
    uint32_t new_len = a->length + b->length;
    LongString *result = long_string_new(NULL, new_len);
    memcpy(result->data, a->data, a->length);
    memcpy(result->data + a->length, b->data, b->length);
    result->data[new_len] = '\0';
    return result;
}

int32_t long_string_length(LongString *s) {
    return s ? (int32_t)s->length : 0;
}

/* Array operations */

LongArray *long_array_new(uint32_t capacity) {
    LongArray *arr = (LongArray *)gc_alloc(sizeof(LongArray), GC_ARRAY_TAG);
    arr->length = 0;
    arr->capacity = capacity > 0 ? capacity : 8;
    arr->items = (void **)calloc(arr->capacity, sizeof(void *));
    return arr;
}

void long_array_push(LongArray *arr, void *item) {
    if (arr->length >= arr->capacity) {
        arr->capacity *= 2;
        arr->items = (void **)realloc(arr->items, arr->capacity * sizeof(void *));
    }
    arr->items[arr->length++] = item;
}

void *long_array_get(LongArray *arr, uint32_t index) {
    if (index >= arr->length) {
        fprintf(stderr, "致命错误：数组越界 (索引 %u, 长度 %u)\n", index, arr->length);
        exit(1);
    }
    return arr->items[index];
}

void long_array_set(LongArray *arr, uint32_t index, void *value) {
    if (index >= arr->length) {
        fprintf(stderr, "致命错误：数组越界 (索引 %u, 长度 %u)\n", index, arr->length);
        exit(1);
    }
    arr->items[index] = value;
}

/* Built-in functions */

void long_print(const char *s) {
    if (s) fputs(s, stdout);
}

void long_println(const char *s) {
    if (s) puts(s);
    else puts("");
}

LongString *long_int_to_string(int64_t value) {
    char buf[32];
    int len = snprintf(buf, sizeof(buf), "%lld", (long long)value);
    return long_string_new(buf, (uint32_t)len);
}

LongString *long_float_to_string(double value) {
    char buf[64];
    int len = snprintf(buf, sizeof(buf), "%g", value);
    return long_string_new(buf, (uint32_t)len);
}

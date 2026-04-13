#ifndef LONG_GC_H
#define LONG_GC_H

#include <stdint.h>
#include <stddef.h>

#define GC_MARK_BIT    0x01
#define GC_STRING_TAG  0x10
#define GC_ARRAY_TAG   0x20
#define GC_STRUCT_TAG  0x30
#define GC_DICT_TAG    0x40

typedef struct GcHeader {
    uint32_t flags;
    uint32_t size;
    struct GcHeader *next;
} GcHeader;

typedef struct {
    GcHeader header;
    uint32_t length;
    char data[];
} LongString;

typedef struct {
    GcHeader header;
    uint32_t length;
    uint32_t capacity;
    void **items;
} LongArray;

typedef struct {
    GcHeader *heap_head;
    size_t heap_size;
    size_t threshold;
    size_t alloc_count;
} GcState;

void gc_init(void);
void gc_shutdown(void);
void *gc_alloc(size_t size, uint32_t tag);
void gc_collect(void);

LongString *long_string_new(const char *data, uint32_t len);
LongString *long_string_concat(LongString *a, LongString *b);
int32_t long_string_length(LongString *s);

LongArray *long_array_new(uint32_t capacity);
void long_array_push(LongArray *arr, void *item);
void *long_array_get(LongArray *arr, uint32_t index);
void long_array_set(LongArray *arr, uint32_t index, void *value);

void long_print(const char *s);
void long_println(const char *s);
LongString *long_int_to_string(int64_t value);
LongString *long_float_to_string(double value);

#endif

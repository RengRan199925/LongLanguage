#ifndef LONG_COROUTINE_H
#define LONG_COROUTINE_H

#include <stdint.h>
#include <stddef.h>

#define CORO_STATUS_CREATED   0
#define CORO_STATUS_RUNNING   1
#define CORO_STATUS_SUSPENDED 2
#define CORO_STATUS_FINISHED  3

#define CORO_STACK_SIZE (64 * 1024)
#define CORO_MAX_COROUTINES 4096

typedef struct Coroutine Coroutine;
typedef void (*CoroutineFunc)(Coroutine *self, void *arg);

struct Coroutine {
    uint32_t id;
    uint8_t status;
    void *stack_base;
    void *stack_ptr;
    void *context[8];
    CoroutineFunc func;
    void *arg;
    void *result;
    Coroutine *next;
};

typedef struct {
    void **buffer;
    uint32_t capacity;
    uint32_t count;
    uint32_t read_pos;
    uint32_t write_pos;
    uint8_t closed;
    Coroutine *send_waiters;
    Coroutine *recv_waiters;
} Channel;

typedef struct {
    Coroutine *current;
    Coroutine *ready_head;
    Coroutine *ready_tail;
    uint32_t count;
    uint32_t next_id;
} Scheduler;

/* Scheduler API */
void coro_scheduler_init(void);
void coro_scheduler_run(void);
void coro_scheduler_shutdown(void);

/* Coroutine API */
Coroutine *coro_spawn(CoroutineFunc func, void *arg);
void coro_yield(void);
void coro_yield_value(void *value);
void *coro_await(Coroutine *target);
void coro_resume(Coroutine *co);

/* Channel API */
Channel *chan_create(uint32_t capacity);
void chan_send(Channel *ch, void *value);
void *chan_recv(Channel *ch);
void chan_close(Channel *ch);
int chan_is_closed(Channel *ch);

#endif

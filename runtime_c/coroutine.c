#include "coroutine.h"
#include <stdlib.h>
#include <string.h>
#include <stdio.h>

static Scheduler scheduler;

/* Platform-specific context switching (simplified for illustration).
   Production builds would use assembly (setjmp/longjmp or raw ucontext). */

#ifdef _WIN32
#include <windows.h>

static void context_save(void **ctx) {
    /* On x86_64 Windows, save RBX, RSP, RBP, R12-R15, RIP via fiber API or setjmp */
    ctx[0] = (void*)(uintptr_t)0;
}

static void context_restore(void **ctx) {
    (void)ctx;
}

#else
#include <ucontext.h>
#endif

/* ---- Scheduler ---- */

void coro_scheduler_init(void) {
    memset(&scheduler, 0, sizeof(Scheduler));
    scheduler.next_id = 1;
}

static void enqueue_ready(Coroutine *co) {
    co->next = NULL;
    if (scheduler.ready_tail) {
        scheduler.ready_tail->next = co;
    } else {
        scheduler.ready_head = co;
    }
    scheduler.ready_tail = co;
}

static Coroutine *dequeue_ready(void) {
    Coroutine *co = scheduler.ready_head;
    if (co) {
        scheduler.ready_head = co->next;
        if (!scheduler.ready_head) {
            scheduler.ready_tail = NULL;
        }
        co->next = NULL;
    }
    return co;
}

void coro_scheduler_run(void) {
    while (scheduler.ready_head) {
        Coroutine *co = dequeue_ready();
        if (!co) break;

        scheduler.current = co;
        co->status = CORO_STATUS_RUNNING;

        if (co->func) {
            co->func(co, co->arg);
            co->status = CORO_STATUS_FINISHED;
        }

        scheduler.current = NULL;
        scheduler.count--;
    }
}

void coro_scheduler_shutdown(void) {
    Coroutine *co = scheduler.ready_head;
    while (co) {
        Coroutine *next = co->next;
        if (co->stack_base) free(co->stack_base);
        free(co);
        co = next;
    }
    memset(&scheduler, 0, sizeof(Scheduler));
}

/* ---- Coroutine ---- */

Coroutine *coro_spawn(CoroutineFunc func, void *arg) {
    Coroutine *co = (Coroutine *)calloc(1, sizeof(Coroutine));
    if (!co) {
        fprintf(stderr, "致命错误：协程创建失败\n");
        exit(1);
    }

    co->id = scheduler.next_id++;
    co->status = CORO_STATUS_CREATED;
    co->func = func;
    co->arg = arg;
    co->result = NULL;

    co->stack_base = malloc(CORO_STACK_SIZE);
    if (!co->stack_base) {
        fprintf(stderr, "致命错误：协程栈分配失败\n");
        free(co);
        exit(1);
    }
    co->stack_ptr = (char *)co->stack_base + CORO_STACK_SIZE;

    enqueue_ready(co);
    scheduler.count++;

    return co;
}

void coro_yield(void) {
    if (!scheduler.current) return;
    Coroutine *co = scheduler.current;
    co->status = CORO_STATUS_SUSPENDED;
    enqueue_ready(co);
}

void coro_yield_value(void *value) {
    if (!scheduler.current) return;
    scheduler.current->result = value;
    coro_yield();
}

void *coro_await(Coroutine *target) {
    while (target->status != CORO_STATUS_FINISHED) {
        coro_yield();
    }
    return target->result;
}

void coro_resume(Coroutine *co) {
    if (co->status == CORO_STATUS_SUSPENDED) {
        co->status = CORO_STATUS_CREATED;
        enqueue_ready(co);
    }
}

/* ---- Channel ---- */

Channel *chan_create(uint32_t capacity) {
    Channel *ch = (Channel *)calloc(1, sizeof(Channel));
    if (!ch) {
        fprintf(stderr, "致命错误：通道创建失败\n");
        exit(1);
    }
    ch->capacity = capacity > 0 ? capacity : 1;
    ch->buffer = (void **)calloc(ch->capacity, sizeof(void *));
    ch->count = 0;
    ch->read_pos = 0;
    ch->write_pos = 0;
    ch->closed = 0;
    ch->send_waiters = NULL;
    ch->recv_waiters = NULL;
    return ch;
}

void chan_send(Channel *ch, void *value) {
    if (ch->closed) {
        fprintf(stderr, "致命错误：向已关闭的通道发送数据\n");
        exit(1);
    }

    while (ch->count >= ch->capacity) {
        /* Buffer full — yield and retry */
        Coroutine *co = scheduler.current;
        if (co) {
            co->next = ch->send_waiters;
            ch->send_waiters = co;
            coro_yield();
        } else {
            break;
        }
    }

    ch->buffer[ch->write_pos] = value;
    ch->write_pos = (ch->write_pos + 1) % ch->capacity;
    ch->count++;

    /* Wake a waiting receiver */
    if (ch->recv_waiters) {
        Coroutine *waiter = ch->recv_waiters;
        ch->recv_waiters = waiter->next;
        waiter->next = NULL;
        coro_resume(waiter);
    }
}

void *chan_recv(Channel *ch) {
    while (ch->count == 0) {
        if (ch->closed) return NULL;

        Coroutine *co = scheduler.current;
        if (co) {
            co->next = ch->recv_waiters;
            ch->recv_waiters = co;
            coro_yield();
        } else {
            return NULL;
        }
    }

    void *value = ch->buffer[ch->read_pos];
    ch->read_pos = (ch->read_pos + 1) % ch->capacity;
    ch->count--;

    /* Wake a waiting sender */
    if (ch->send_waiters) {
        Coroutine *waiter = ch->send_waiters;
        ch->send_waiters = waiter->next;
        waiter->next = NULL;
        coro_resume(waiter);
    }

    return value;
}

void chan_close(Channel *ch) {
    ch->closed = 1;
    /* Wake all waiters */
    while (ch->recv_waiters) {
        Coroutine *w = ch->recv_waiters;
        ch->recv_waiters = w->next;
        coro_resume(w);
    }
    while (ch->send_waiters) {
        Coroutine *w = ch->send_waiters;
        ch->send_waiters = w->next;
        coro_resume(w);
    }
}

int chan_is_closed(Channel *ch) {
    return ch->closed;
}

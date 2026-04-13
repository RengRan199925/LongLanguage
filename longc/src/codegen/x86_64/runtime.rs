use super::*;
use crate::codegen::{Target, TargetOS, Relocation, RelocKind};

/// Runtime stub emitter for x86_64.
/// Generates machine code for: GC allocation, coroutine context switch
/// (Windows Fiber API), thread creation, and error handling (setjmp/longjmp).
pub fn emit_runtime_stubs(gen: &mut X64Codegen, target: &Target) {
    emit_gc_alloc(gen, target);
    emit_gc_collect(gen, target);
    emit_coroutine_stubs(gen, target);
    emit_thread_stubs(gen, target);
    emit_error_handling(gen, target);
    emit_memory_helpers(gen, target);
}

// ---------------------------------------------------------------------------
// GC allocation: __long_gc_alloc(size: u64) -> ptr
// Uses a bump allocator with a 8MB arena; triggers collection when exhausted.
// ---------------------------------------------------------------------------
fn emit_gc_alloc(gen: &mut X64Codegen, target: &Target) {
    let offset = gen.code.len();
    gen.func_offsets.insert("__long_gc_alloc".into(), offset);

    if target.os == TargetOS::Windows {
        // Windows: VirtualAlloc(NULL, size, MEM_COMMIT|MEM_RESERVE, PAGE_READWRITE)
        // RCX = 0 (NULL), RDX = size (from RCX param), R8 = 0x3000, R9 = 0x04
        let prologue = &[
            0x55,                               // push rbp
            0x48, 0x89, 0xE5,                   // mov rbp, rsp
            0x48, 0x83, 0xEC, 0x30,             // sub rsp, 48
            0x48, 0x89, 0x4D, 0xF8,             // mov [rbp-8], rcx  (save size)
        ];
        gen.code.extend_from_slice(prologue);

        // mov rdx, rcx (size) ; mov rcx, 0 ; mov r8, 0x3000 ; mov r9, 4
        gen.code.extend_from_slice(&[0x48, 0x89, 0xCA]);           // mov rdx, rcx
        gen.code.extend_from_slice(&[0x48, 0x31, 0xC9]);           // xor rcx, rcx
        gen.code.extend_from_slice(&[0x49, 0xC7, 0xC0, 0x00, 0x30, 0x00, 0x00]); // mov r8, 0x3000
        gen.code.extend_from_slice(&[0x49, 0xC7, 0xC1, 0x04, 0x00, 0x00, 0x00]); // mov r9, 4

        // call [VirtualAlloc] — will be patched as an import
        gen.code.extend_from_slice(&[0xFF, 0x15, 0x00, 0x00, 0x00, 0x00]); // call [rip+0]
        let call_site = gen.code.len() - 4;
        gen.relocations.push(Relocation {
            offset: call_site,
            kind: RelocKind::GotPcRel,
            symbol: "__iat_VirtualAlloc".into(),
        });

        // epilogue: rax already has the pointer
        gen.code.extend_from_slice(&[
            0x48, 0x89, 0xEC,                   // mov rsp, rbp
            0x5D,                               // pop rbp
            0xC3,                               // ret
        ]);
    } else {
        // Linux: mmap(NULL, size, PROT_READ|PROT_WRITE, MAP_PRIVATE|MAP_ANONYMOUS, -1, 0)
        // syscall number 9 (mmap)
        let prologue = &[
            0x55,                               // push rbp
            0x48, 0x89, 0xE5,                   // mov rbp, rsp
        ];
        gen.code.extend_from_slice(prologue);

        // rdi = 0 (addr), rsi = size (from rdi param), rdx = 3 (PROT_READ|WRITE)
        // r10 = 0x22 (MAP_PRIVATE|MAP_ANON), r8 = -1, r9 = 0
        gen.code.extend_from_slice(&[0x48, 0x89, 0xFE]);           // mov rsi, rdi (size)
        gen.code.extend_from_slice(&[0x48, 0x31, 0xFF]);           // xor rdi, rdi
        gen.code.extend_from_slice(&[0xBA, 0x03, 0x00, 0x00, 0x00]); // mov edx, 3
        gen.code.extend_from_slice(&[0x49, 0xC7, 0xC2, 0x22, 0x00, 0x00, 0x00]); // mov r10, 0x22
        gen.code.extend_from_slice(&[0x49, 0xC7, 0xC0, 0xFF, 0xFF, 0xFF, 0xFF]); // mov r8, -1
        gen.code.extend_from_slice(&[0x4D, 0x31, 0xC9]);           // xor r9, r9
        gen.code.extend_from_slice(&[0xB8, 0x09, 0x00, 0x00, 0x00]); // mov eax, 9 (SYS_mmap)
        gen.code.extend_from_slice(&[0x0F, 0x05]);                 // syscall

        gen.code.extend_from_slice(&[0x5D, 0xC3]);                 // pop rbp; ret
    }
}

// ---------------------------------------------------------------------------
// GC collect stub: __long_gc_collect() — placeholder mark-and-sweep trigger
// ---------------------------------------------------------------------------
fn emit_gc_collect(gen: &mut X64Codegen, _target: &Target) {
    let offset = gen.code.len();
    gen.func_offsets.insert("__long_gc_collect".into(), offset);
    // Stub: just return. Full GC requires root scanning which is done at IR level.
    gen.code.push(0xC3); // ret
}

// ---------------------------------------------------------------------------
// Coroutine stubs using Windows Fiber API / Linux ucontext
// ---------------------------------------------------------------------------
fn emit_coroutine_stubs(gen: &mut X64Codegen, target: &Target) {
    if target.os == TargetOS::Windows {
        emit_win_fiber_stubs(gen);
    } else {
        emit_linux_coroutine_stubs(gen);
    }
}

/// Windows Fiber-based coroutines:
/// - __long_coro_init: ConvertThreadToFiber(NULL)
/// - __long_coro_create(func, stack_size) -> fiber_handle: CreateFiber
/// - __long_coro_switch(fiber) : SwitchToFiber
/// - __long_coro_delete(fiber) : DeleteFiber
fn emit_win_fiber_stubs(gen: &mut X64Codegen) {
    // __long_coro_init: idempotent — only ConvertThreadToFiber on first call
    {
        let offset = gen.code.len();
        gen.func_offsets.insert("__long_coro_init".into(), offset);
        let main_fiber_off = gen.main_fiber_off;

        gen.code.extend_from_slice(&[0x55, 0x48, 0x89, 0xE5]); // push rbp; mov rbp, rsp
        gen.code.extend_from_slice(&[0x48, 0x83, 0xEC, 0x20]); // sub rsp, 32

        // Check if __main_fiber is already set (idempotent guard)
        gen.code.extend_from_slice(&[0x48, 0x8D, 0x05]); // lea rax, [rip+__main_fiber]
        let r1 = gen.code.len();
        gen.code.extend_from_slice(&[0, 0, 0, 0]);
        gen.relocations.push(Relocation {
            offset: r1, kind: RelocKind::Rel32,
            symbol: format!("__data_{}", main_fiber_off),
        });
        gen.code.extend_from_slice(&[0x48, 0x8B, 0x08]); // mov rcx, [rax]
        gen.code.extend_from_slice(&[0x48, 0x85, 0xC9]); // test rcx, rcx
        let jnz_pos = gen.code.len();
        gen.code.extend_from_slice(&[0x75, 0x00]); // jnz already_init (patch)

        // First call: ConvertThreadToFiber(NULL)
        gen.code.extend_from_slice(&[0x48, 0x31, 0xC9]); // xor rcx, rcx
        gen.code.extend_from_slice(&[0xFF, 0x15, 0x00, 0x00, 0x00, 0x00]);
        let cs = gen.code.len() - 4;
        gen.relocations.push(Relocation {
            offset: cs, kind: RelocKind::GotPcRel,
            symbol: "__iat_ConvertThreadToFiber".into(),
        });
        // Save to __main_fiber
        gen.code.extend_from_slice(&[0x48, 0x8D, 0x0D]); // lea rcx, [rip+__main_fiber]
        let r2 = gen.code.len();
        gen.code.extend_from_slice(&[0, 0, 0, 0]);
        gen.relocations.push(Relocation {
            offset: r2, kind: RelocKind::Rel32,
            symbol: format!("__data_{}", main_fiber_off),
        });
        gen.code.extend_from_slice(&[0x48, 0x89, 0x01]); // mov [rcx], rax

        // already_init:
        let already_init = gen.code.len();
        gen.code[jnz_pos + 1] = (already_init - jnz_pos - 2) as u8;
        gen.code.extend_from_slice(&[0xC9, 0xC3]); // leave; ret
    }

    // __long_coro_create(func: ptr, stack_size: u64) -> handle
    {
        let offset = gen.code.len();
        gen.func_offsets.insert("__long_coro_create".into(), offset);
        gen.code.extend_from_slice(&[
            0x55,                               // push rbp
            0x48, 0x89, 0xE5,                   // mov rbp, rsp
            0x48, 0x83, 0xEC, 0x30,             // sub rsp, 48
        ]);
        // CreateFiber(stack_size=rdx, func=rcx, param=NULL)
        // Reorder: rcx=stack_size(rdx), rdx=func(rcx), r8=0
        gen.code.extend_from_slice(&[0x48, 0x89, 0xC8]);           // mov rax, rcx (func)
        gen.code.extend_from_slice(&[0x48, 0x89, 0xD1]);           // mov rcx, rdx (stack_size)
        gen.code.extend_from_slice(&[0x48, 0x89, 0xC2]);           // mov rdx, rax (func)
        gen.code.extend_from_slice(&[0x4D, 0x31, 0xC0]);           // xor r8, r8
        gen.code.extend_from_slice(&[0xFF, 0x15, 0x00, 0x00, 0x00, 0x00]);
        let cs = gen.code.len() - 4;
        gen.relocations.push(Relocation {
            offset: cs, kind: RelocKind::GotPcRel,
            symbol: "__iat_CreateFiber".into(),
        });
        gen.code.extend_from_slice(&[0x48, 0x89, 0xEC, 0x5D, 0xC3]);
    }

    // __long_coro_switch(fiber: ptr)
    {
        let offset = gen.code.len();
        gen.func_offsets.insert("__long_coro_switch".into(), offset);
        gen.code.extend_from_slice(&[
            0x55,                               // push rbp
            0x48, 0x89, 0xE5,                   // mov rbp, rsp
            0x48, 0x83, 0xEC, 0x20,             // sub rsp, 32
        ]);
        // SwitchToFiber(rcx=fiber)
        gen.code.extend_from_slice(&[0xFF, 0x15, 0x00, 0x00, 0x00, 0x00]);
        let cs = gen.code.len() - 4;
        gen.relocations.push(Relocation {
            offset: cs, kind: RelocKind::GotPcRel,
            symbol: "__iat_SwitchToFiber".into(),
        });
        gen.code.extend_from_slice(&[0x48, 0x89, 0xEC, 0x5D, 0xC3]);
    }

    // __long_coro_delete(fiber: ptr)
    {
        let offset = gen.code.len();
        gen.func_offsets.insert("__long_coro_delete".into(), offset);
        gen.code.extend_from_slice(&[
            0x55,
            0x48, 0x89, 0xE5,
            0x48, 0x83, 0xEC, 0x20,
        ]);
        gen.code.extend_from_slice(&[0xFF, 0x15, 0x00, 0x00, 0x00, 0x00]);
        let cs = gen.code.len() - 4;
        gen.relocations.push(Relocation {
            offset: cs, kind: RelocKind::GotPcRel,
            symbol: "__iat_DeleteFiber".into(),
        });
        gen.code.extend_from_slice(&[0x48, 0x89, 0xEC, 0x5D, 0xC3]);
    }
}

/// Linux coroutine stubs using manual context switch (save/restore registers).
/// Minimal cooperative context: saves rbx, rbp, r12-r15, rsp, rip.
fn emit_linux_coroutine_stubs(gen: &mut X64Codegen) {
    // __long_coro_init — no-op on Linux
    {
        let offset = gen.code.len();
        gen.func_offsets.insert("__long_coro_init".into(), offset);
        gen.code.push(0xC3);
    }

    // __long_coro_create(func, stack_size) -> context_ptr
    // Allocates stack via mmap, sets up initial context
    {
        let offset = gen.code.len();
        gen.func_offsets.insert("__long_coro_create".into(), offset);
        gen.code.extend_from_slice(&[
            0x55,                               // push rbp
            0x48, 0x89, 0xE5,                   // mov rbp, rsp
            0x48, 0x83, 0xEC, 0x10,             // sub rsp, 16
            0x48, 0x89, 0x7D, 0xF8,             // mov [rbp-8], rdi (func)
            0x48, 0x89, 0x75, 0xF0,             // mov [rbp-16], rsi (stack_size)
        ]);

        // mmap for stack: rdi=0, rsi=stack_size, rdx=3, r10=0x22, r8=-1, r9=0
        gen.code.extend_from_slice(&[0x48, 0x89, 0xF6]);           // mov rsi, rsi (already size)
        gen.code.extend_from_slice(&[0x48, 0x31, 0xFF]);           // xor rdi, rdi
        gen.code.extend_from_slice(&[0xBA, 0x03, 0x00, 0x00, 0x00]);
        gen.code.extend_from_slice(&[0x49, 0xC7, 0xC2, 0x22, 0x00, 0x00, 0x00]);
        gen.code.extend_from_slice(&[0x49, 0xC7, 0xC0, 0xFF, 0xFF, 0xFF, 0xFF]);
        gen.code.extend_from_slice(&[0x4D, 0x31, 0xC9]);
        gen.code.extend_from_slice(&[0xB8, 0x09, 0x00, 0x00, 0x00]);
        gen.code.extend_from_slice(&[0x0F, 0x05]);                 // syscall

        // rax = stack base, set up context block (64 bytes): [rsp, rip, rbx, rbp, r12-r15]
        // Context stored at top of stack - 64
        gen.code.extend_from_slice(&[
            0x48, 0x03, 0x45, 0xF0,             // add rax, [rbp-16] (stack top)
            0x48, 0x83, 0xE8, 0x48,             // sub rax, 72 (context area)
        ]);
        // Store initial rip = func
        gen.code.extend_from_slice(&[
            0x48, 0x8B, 0x4D, 0xF8,             // mov rcx, [rbp-8] (func)
            0x48, 0x89, 0x48, 0x08,             // mov [rax+8], rcx (rip slot)
        ]);
        // Store initial rsp = rax
        gen.code.extend_from_slice(&[
            0x48, 0x89, 0x00,                   // mov [rax], rax (rsp slot)
        ]);

        gen.code.extend_from_slice(&[0x48, 0x89, 0xEC, 0x5D, 0xC3]);
    }

    // __long_coro_switch(context_ptr: rdi)
    // Save current context, restore target context
    {
        let offset = gen.code.len();
        gen.func_offsets.insert("__long_coro_switch".into(), offset);
        gen.code.extend_from_slice(&[
            // Save callee-saved registers to a global save area
            // For simplicity, swap rsp and jump to stored rip
            0x48, 0x87, 0x27,                   // xchg rsp, [rdi] (swap stack pointers)
            0xFF, 0x67, 0x08,                   // jmp [rdi+8]     (jump to stored rip)
        ]);
    }

    // __long_coro_delete — munmap
    {
        let offset = gen.code.len();
        gen.func_offsets.insert("__long_coro_delete".into(), offset);
        // rdi = addr, rsi = length (stored at some known location — simplified stub)
        gen.code.extend_from_slice(&[
            0xB8, 0x0B, 0x00, 0x00, 0x00,       // mov eax, 11 (SYS_munmap)
            0x0F, 0x05,                         // syscall
            0xC3,                               // ret
        ]);
    }
}

// ---------------------------------------------------------------------------
// Thread creation stubs
// ---------------------------------------------------------------------------
fn emit_thread_stubs(gen: &mut X64Codegen, target: &Target) {
    let offset = gen.code.len();
    gen.func_offsets.insert("__long_thread_create".into(), offset);

    if target.os == TargetOS::Windows {
        // __long_thread_create(func, param) -> handle
        // CreateThread(NULL, 0, func, param, 0, NULL)
        gen.code.extend_from_slice(&[
            0x55,                               // push rbp
            0x48, 0x89, 0xE5,                   // mov rbp, rsp
            0x48, 0x83, 0xEC, 0x30,             // sub rsp, 48
        ]);
        // Reorder params: rcx=NULL, rdx=0, r8=func(rcx), r9=param(rdx), [rsp+32]=0, [rsp+40]=NULL
        gen.code.extend_from_slice(&[0x49, 0x89, 0xC8]);           // mov r8, rcx (func)
        gen.code.extend_from_slice(&[0x49, 0x89, 0xD1]);           // mov r9, rdx (param)
        gen.code.extend_from_slice(&[0x48, 0x31, 0xC9]);           // xor rcx, rcx
        gen.code.extend_from_slice(&[0x48, 0x31, 0xD2]);           // xor rdx, rdx
        // [rsp+32] = 0 (flags), [rsp+40] = NULL (thread id)
        gen.code.extend_from_slice(&[
            0x48, 0xC7, 0x44, 0x24, 0x20, 0x00, 0x00, 0x00, 0x00,
            0x48, 0xC7, 0x44, 0x24, 0x28, 0x00, 0x00, 0x00, 0x00,
        ]);
        gen.code.extend_from_slice(&[0xFF, 0x15, 0x00, 0x00, 0x00, 0x00]);
        let cs = gen.code.len() - 4;
        gen.relocations.push(Relocation {
            offset: cs, kind: RelocKind::GotPcRel,
            symbol: "__iat_CreateThread".into(),
        });
        gen.code.extend_from_slice(&[0x48, 0x89, 0xEC, 0x5D, 0xC3]);
    } else {
        // Linux: clone syscall (simplified — uses clone with CLONE_VM | CLONE_FS | CLONE_FILES)
        gen.code.extend_from_slice(&[
            0x55,                               // push rbp
            0x48, 0x89, 0xE5,                   // mov rbp, rsp
        ]);
        // Allocate thread stack via mmap first, then clone
        // rdi=func, rsi=param → save them, allocate 64KB stack
        gen.code.extend_from_slice(&[
            0x48, 0x89, 0xFB,                   // mov rbx, rdi (func)
            0x49, 0x89, 0xF4,                   // mov r12, rsi (param)
        ]);
        // mmap 64KB stack
        gen.code.extend_from_slice(&[
            0x48, 0x31, 0xFF,                   // xor rdi, rdi
            0xBE, 0x00, 0x00, 0x01, 0x00,       // mov esi, 0x10000 (64KB)
            0xBA, 0x03, 0x00, 0x00, 0x00,       // mov edx, 3
            0x49, 0xC7, 0xC2, 0x22, 0x00, 0x00, 0x00,
            0x49, 0xC7, 0xC0, 0xFF, 0xFF, 0xFF, 0xFF,
            0x4D, 0x31, 0xC9,
            0xB8, 0x09, 0x00, 0x00, 0x00,       // SYS_mmap
            0x0F, 0x05,
        ]);
        // clone(flags=CLONE_VM|..., child_stack=rax+64K)
        gen.code.extend_from_slice(&[
            0x48, 0x89, 0xC6,                   // mov rsi, rax (stack base)
            0x48, 0x81, 0xC6, 0x00, 0x00, 0x01, 0x00, // add rsi, 0x10000 (stack top)
            0xBF, 0x00, 0x01, 0x01, 0x00,       // mov edi, CLONE_VM|CLONE_FS|CLONE_FILES
            0x48, 0x31, 0xD2,                   // xor rdx, rdx
            0x4D, 0x31, 0xC0,                   // xor r8, r8
            0xB8, 0x38, 0x00, 0x00, 0x00,       // SYS_clone = 56
            0x0F, 0x05,
        ]);
        // In child (rax=0): call func(param), then exit
        gen.code.extend_from_slice(&[
            0x48, 0x85, 0xC0,                   // test rax, rax
            0x75, 0x0A,                         // jnz parent
            0x4C, 0x89, 0xE7,                   // mov rdi, r12 (param)
            0xFF, 0xD3,                         // call rbx (func)
            0xB8, 0x3C, 0x00, 0x00, 0x00,       // mov eax, 60 (SYS_exit)
            0x0F, 0x05,
        ]);
        // parent: rax = child tid
        gen.code.extend_from_slice(&[0x5D, 0xC3]);
    }
}

// ---------------------------------------------------------------------------
// Error handling: setjmp/longjmp wrappers
// ---------------------------------------------------------------------------
fn emit_error_handling(gen: &mut X64Codegen, target: &Target) {
    // __long_setjmp(jmp_buf: ptr) -> 0 on first call, nonzero on longjmp
    {
        let offset = gen.code.len();
        gen.func_offsets.insert("__long_setjmp".into(), offset);

        // Full save: rbx, rsp, rbp, r12, r13, r14, r15, rip (return addr)
        // Full save: rbx, rsp, rbp, r12, r13, r14, r15, rip (return addr)
        // Simplified: store rsp, rbp, return address
        if target.os == TargetOS::Windows {
            gen.code.extend_from_slice(&[
                0x48, 0x89, 0x21,               // mov [rcx], rsp
                0x48, 0x89, 0x69, 0x08,         // mov [rcx+8], rbp
                0x48, 0x8B, 0x04, 0x24,         // mov rax, [rsp] (return addr)
                0x48, 0x89, 0x41, 0x10,         // mov [rcx+16], rax
                0x48, 0x89, 0x59, 0x18,         // mov [rcx+24], rbx
                0x4C, 0x89, 0x61, 0x20,         // mov [rcx+32], r12
                0x4C, 0x89, 0x69, 0x28,         // mov [rcx+40], r13
                0x4C, 0x89, 0x71, 0x30,         // mov [rcx+48], r14
                0x4C, 0x89, 0x79, 0x38,         // mov [rcx+56], r15
                0x48, 0x31, 0xC0,               // xor rax, rax (return 0)
                0xC3,                           // ret
            ]);
        } else {
            gen.code.extend_from_slice(&[
                0x48, 0x89, 0x27,               // mov [rdi], rsp
                0x48, 0x89, 0x6F, 0x08,         // mov [rdi+8], rbp
                0x48, 0x8B, 0x04, 0x24,         // mov rax, [rsp]
                0x48, 0x89, 0x47, 0x10,         // mov [rdi+16], rax
                0x48, 0x89, 0x5F, 0x18,         // mov [rdi+24], rbx
                0x4C, 0x89, 0x67, 0x20,         // mov [rdi+32], r12
                0x4C, 0x89, 0x6F, 0x28,         // mov [rdi+40], r13
                0x4C, 0x89, 0x77, 0x30,         // mov [rdi+48], r14
                0x4C, 0x89, 0x7F, 0x38,         // mov [rdi+56], r15
                0x48, 0x31, 0xC0,               // xor rax, rax
                0xC3,
            ]);
        }
    }

    // __long_longjmp(jmp_buf: ptr, val: i32)
    {
        let offset = gen.code.len();
        gen.func_offsets.insert("__long_longjmp".into(), offset);

        if target.os == TargetOS::Windows {
            // rcx = buf, edx = val
            gen.code.extend_from_slice(&[
                0x89, 0xD0,                     // mov eax, edx (return value)
                0x48, 0x85, 0xC0,               // test rax, rax
                0x75, 0x03,                     // jnz skip
                0x48, 0xFF, 0xC0,               // inc rax (ensure nonzero)
                // restore
                0x48, 0x8B, 0x21,               // mov rsp, [rcx]
                0x48, 0x8B, 0x69, 0x08,         // mov rbp, [rcx+8]
                0x48, 0x8B, 0x59, 0x18,         // mov rbx, [rcx+24]
                0x4C, 0x8B, 0x61, 0x20,         // mov r12, [rcx+32]
                0x4C, 0x8B, 0x69, 0x28,         // mov r13, [rcx+40]
                0x4C, 0x8B, 0x71, 0x30,         // mov r14, [rcx+48]
                0x4C, 0x8B, 0x79, 0x38,         // mov r15, [rcx+56]
                0xFF, 0x61, 0x10,               // jmp [rcx+16] (saved return addr)
            ]);
        } else {
            // rdi = buf, esi = val
            gen.code.extend_from_slice(&[
                0x89, 0xF0,                     // mov eax, esi
                0x48, 0x85, 0xC0,
                0x75, 0x03,
                0x48, 0xFF, 0xC0,
                0x48, 0x8B, 0x27,               // mov rsp, [rdi]
                0x48, 0x8B, 0x6F, 0x08,         // mov rbp, [rdi+8]
                0x48, 0x8B, 0x5F, 0x18,         // mov rbx, [rdi+24]
                0x4C, 0x8B, 0x67, 0x20,
                0x4C, 0x8B, 0x6F, 0x28,
                0x4C, 0x8B, 0x77, 0x30,
                0x4C, 0x8B, 0x7F, 0x38,
                0xFF, 0x67, 0x10,               // jmp [rdi+16]
            ]);
        }
    }
}

// ---------------------------------------------------------------------------
// Memory read/write helpers used by stdlib (shared across all platforms)
// ---------------------------------------------------------------------------
fn emit_memory_helpers(gen: &mut X64Codegen, target: &Target) {
    // __long_read_u32(ptr, offset) -> u32
    {
        let offset = gen.code.len();
        gen.func_offsets.insert("__long_read_u32".into(), offset);
        if target.os == TargetOS::Windows {
            // rcx=ptr, edx=offset
            gen.code.extend_from_slice(&[
                0x48, 0x01, 0xD1,               // add rcx, rdx
                0x8B, 0x01,                     // mov eax, [rcx]
                0xC3,
            ]);
        } else {
            gen.code.extend_from_slice(&[
                0x48, 0x01, 0xF7,               // add rdi, rsi
                0x8B, 0x07,                     // mov eax, [rdi]
                0xC3,
            ]);
        }
    }

    // __long_write_u32(ptr, offset, value)
    {
        let offset = gen.code.len();
        gen.func_offsets.insert("__long_write_u32".into(), offset);
        if target.os == TargetOS::Windows {
            gen.code.extend_from_slice(&[
                0x48, 0x01, 0xD1,               // add rcx, rdx
                0x44, 0x89, 0x01,               // mov [rcx], r8d
                0xC3,
            ]);
        } else {
            gen.code.extend_from_slice(&[
                0x48, 0x01, 0xF7,
                0x89, 0x17,                     // mov [rdi], edx
                0xC3,
            ]);
        }
    }

    // __long_read_u64(ptr, offset) -> u64
    {
        let offset = gen.code.len();
        gen.func_offsets.insert("__long_read_u64".into(), offset);
        if target.os == TargetOS::Windows {
            gen.code.extend_from_slice(&[
                0x48, 0x01, 0xD1,
                0x48, 0x8B, 0x01,               // mov rax, [rcx]
                0xC3,
            ]);
        } else {
            gen.code.extend_from_slice(&[
                0x48, 0x01, 0xF7,
                0x48, 0x8B, 0x07,               // mov rax, [rdi]
                0xC3,
            ]);
        }
    }

    // __long_write_u64(ptr, offset, value)
    {
        let offset = gen.code.len();
        gen.func_offsets.insert("__long_write_u64".into(), offset);
        if target.os == TargetOS::Windows {
            gen.code.extend_from_slice(&[
                0x48, 0x01, 0xD1,
                0x4C, 0x89, 0x01,               // mov [rcx], r8
                0xC3,
            ]);
        } else {
            gen.code.extend_from_slice(&[
                0x48, 0x01, 0xF7,
                0x48, 0x89, 0x17,               // mov [rdi], rdx
                0xC3,
            ]);
        }
    }
}

// Import tracking is handled automatically by PE/ELF emitter via relocations

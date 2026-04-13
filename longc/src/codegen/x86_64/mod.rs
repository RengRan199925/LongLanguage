pub mod runtime;

use std::collections::HashMap;
use crate::ir::{Module, Function, Instruction, Terminator, CmpOp};
use super::*;

const TEXT_RVA: u32 = 0x1000;
const RDATA_RVA: u32 = 0x2000;

pub fn generate(module: &Module, target: &Target) -> Result<CodegenResult, String> {
    let mut gen = X64Codegen::new(target);
    gen.compile(module)?;
    Ok(gen.into_result())
}

struct FuncInfo {
    offset: usize,
    num_regs: u32,
}

pub(crate) struct X64Codegen<'a> {
    pub(crate) target: &'a Target,
    pub(crate) code: Vec<u8>,
    pub(crate) data: Vec<u8>,
    pub(crate) exports: Vec<ExportEntry>,
    pub(crate) imports: Vec<ImportEntry>,
    pub(crate) relocations: Vec<Relocation>,
    pub(crate) entry_offset: Option<usize>,
    pub(crate) func_offsets: HashMap<String, usize>,
    call_patches: Vec<(usize, String)>,
    branch_patches: Vec<(usize, usize, usize)>,
    block_offsets: Vec<Vec<usize>>,
    str_offsets: Vec<usize>,
    newline_offset: usize,
    current_num_regs: u32,
    cb_table_ptr_off: usize,
    cb_next_id_off: usize,
    pub(crate) main_fiber_off: usize,
    async_handles_off: usize,
    async_count_off: usize,
    pub(crate) source_map: Vec<(usize, usize)>,
    var_locations: Vec<VarLocation>,
    global_var_offsets: HashMap<String, usize>,
}

impl<'a> X64Codegen<'a> {
    fn new(target: &'a Target) -> Self {
        X64Codegen {
            target,
            code: Vec::new(),
            data: Vec::new(),
            exports: Vec::new(),
            imports: Vec::new(),
            relocations: Vec::new(),
            entry_offset: None,
            func_offsets: HashMap::new(),
            call_patches: Vec::new(),
            branch_patches: Vec::new(),
            block_offsets: Vec::new(),
            str_offsets: Vec::new(),
            newline_offset: 0,
            current_num_regs: 0,
            cb_table_ptr_off: 0,
            cb_next_id_off: 0,
            main_fiber_off: 0,
            async_handles_off: 0,
            async_count_off: 0,
            source_map: Vec::new(),
            var_locations: Vec::new(),
            global_var_offsets: HashMap::new(),
        }
    }

    fn is_windows(&self) -> bool { self.target.os == TargetOS::Windows }
    fn is_linux(&self) -> bool { self.target.os == TargetOS::Linux || self.target.os == TargetOS::Android }

    fn slot(&self, reg: u32) -> i32 {
        -((reg as i32 + 1) * 8)
    }

    fn frame_size_for(&self, func: &Function) -> i32 {
        let n = self.current_num_regs.max(4) as i32;
        // Find max args in any call within this function to reserve stack space
        let max_call_args = func.blocks.iter()
            .flat_map(|b| b.instructions.iter())
            .filter_map(|inst| match inst {
                Instruction::Call { args, .. } | Instruction::ExternCall { args, .. }
                | Instruction::CallIndirect { args, .. } => Some(args.len()),
                _ => None,
            })
            .max()
            .unwrap_or(0) as i32;
        // StackAlloc (for try/catch jmp_buf) uses slot(current_num_regs + 8),
        // which is 9 extra slots beyond the normal register area
        let has_stack_alloc = func.blocks.iter()
            .flat_map(|b| b.instructions.iter())
            .any(|inst| matches!(inst, Instruction::StackAlloc { .. }));
        let stack_alloc_extra = if has_stack_alloc { 9 * 8 } else { 0 };
        // Stack space needed for call args: shadow(32) + max(0, args-4)*8
        let call_space = if max_call_args > 4 { 32 + (max_call_args - 4) * 8 } else { 32 };
        let locals = n * 8;
        let size = locals + call_space + stack_alloc_extra + 32;
        (size + 15) & !15
    }

    fn compile(&mut self, module: &Module) -> Result<(), String> {
        for ef in &module.extern_functions {
            self.imports.push(ImportEntry {
                func_name: ef.name.clone(),
                lib_name: ef.lib.clone(),
            });
        }

        for (_idx, s) in &module.string_constants {
            self.str_offsets.push(self.data.len());
            self.data.extend_from_slice(s.as_bytes());
            self.data.push(0);
        }
        self.newline_offset = self.data.len();
        if self.is_windows() {
            self.data.extend_from_slice(b"\r\n\0");
        } else {
            self.data.extend_from_slice(b"\n\0");
        }

        // Callback table global: 8 bytes for table pointer, 8 bytes for next ID counter
        self.cb_table_ptr_off = self.data.len();
        self.data.extend_from_slice(&[0u8; 8]);
        self.cb_next_id_off = self.data.len();
        self.data.extend_from_slice(&1i64.to_le_bytes());

        // Main fiber handle for coroutine yield
        self.main_fiber_off = self.data.len();
        self.data.extend_from_slice(&[0u8; 8]);

        // Async task queue: pointer to handle array (64 slots * 8 bytes) + count
        self.async_handles_off = self.data.len();
        self.data.extend_from_slice(&[0u8; 8]);
        self.async_count_off = self.data.len();
        self.data.extend_from_slice(&[0u8; 8]);

        // Allocate .data slots for global variables (8 bytes each)
        for name in &module.global_vars {
            let off = self.data.len();
            self.global_var_offsets.insert(name.clone(), off);
            self.data.extend_from_slice(&[0u8; 8]);
        }

        for (fi, func) in module.functions.iter().enumerate() {
            let offset = self.code.len();
            self.func_offsets.insert(func.name.clone(), offset);
            if func.is_entry { self.entry_offset = Some(offset); }
            if func.is_export {
                self.exports.push(ExportEntry { name: func.name.clone(), offset });
            }
            if func.source_line > 0 && func.is_main_file {
                self.source_map.push((offset, func.source_line));
            }
            self.compile_function(func, fi)?;
        }

        // Emit builtins
        self.emit_all_builtins();

        // Emit runtime stubs (GC, coroutines, threads, error handling, memory helpers)
        runtime::emit_runtime_stubs(self, self.target);

        // Patch all internal call rel32
        for (patch_off, func_name) in &self.call_patches {
            if let Some(&target_off) = self.func_offsets.get(func_name.as_str()) {
                let rel = target_off as i32 - (*patch_off as i32 + 4);
                self.code[*patch_off..*patch_off + 4].copy_from_slice(&rel.to_le_bytes());
            }
        }

        // Patch all branch rel32
        for &(patch_off, func_idx, block_idx) in &self.branch_patches {
            if func_idx < self.block_offsets.len() && block_idx < self.block_offsets[func_idx].len() {
                let target = self.block_offsets[func_idx][block_idx];
                let rel = target as i32 - (patch_off as i32 + 4);
                self.code[patch_off..patch_off + 4].copy_from_slice(&rel.to_le_bytes());
            }
        }

        Ok(())
    }

    fn emit_all_builtins(&mut self) {
        let itoa_off = self.code.len();
        self.func_offsets.insert("转文字".into(), itoa_off);
        self.func_offsets.insert("__long_itoa".into(), itoa_off);
        if self.is_windows() {
            self.emit_builtin_itoa();
        } else {
            self.emit_builtin_itoa_linux();
        }

        let print_off = self.code.len();
        self.func_offsets.insert("__long_print".into(), print_off);
        if self.is_windows() {
            self.emit_builtin_print();
        } else {
            self.emit_builtin_print_linux();
        }

        let println_off = self.code.len();
        self.func_offsets.insert("输出行".into(), println_off);
        self.emit_builtin_println();

        let print_raw_off = self.code.len();
        self.func_offsets.insert("输出".into(), print_raw_off);
        self.emit_builtin_print_raw();

        if self.is_windows() {
            let msgbox_off = self.code.len();
            self.func_offsets.insert("消息框".into(), msgbox_off);
            self.emit_builtin_msgbox();
        }

        // Heap allocation
        let heap_alloc_off = self.code.len();
        self.func_offsets.insert("__long_heap_alloc".into(), heap_alloc_off);
        self.emit_builtin_heap_alloc();

        let heap_free_off = self.code.len();
        self.func_offsets.insert("__long_heap_free".into(), heap_free_off);
        self.emit_builtin_heap_free();

        // String operations
        let strcat_off = self.code.len();
        self.func_offsets.insert("__long_strcat".into(), strcat_off);
        self.emit_builtin_strcat();

        let strlen_off = self.code.len();
        self.func_offsets.insert("字符串长度".into(), strlen_off);
        self.func_offsets.insert("__long_strlen".into(), strlen_off);
        self.emit_builtin_strlen();

        let strcmp_off = self.code.len();
        self.func_offsets.insert("__long_strcmp".into(), strcmp_off);
        self.emit_builtin_strcmp();

        // Array operations
        let arr_len_off = self.code.len();
        self.func_offsets.insert("数组长度".into(), arr_len_off);
        self.emit_builtin_array_len();

        let arr_push_off = self.code.len();
        self.func_offsets.insert("数组添加".into(), arr_push_off);
        self.emit_builtin_array_push();

        // String to int conversion
        let strtoi_off = self.code.len();
        self.func_offsets.insert("__long_strtoi".into(), strtoi_off);
        self.func_offsets.insert("转整数".into(), strtoi_off);
        self.emit_builtin_strtoi();

        // __long_write_ptr: write a 64-bit value to ptr+offset
        let write_ptr_off = self.code.len();
        self.func_offsets.insert("__写入指针".into(), write_ptr_off);
        self.emit_builtin_write_ptr();

        let read_ptr_off = self.code.len();
        self.func_offsets.insert("__读取指针".into(), read_ptr_off);
        self.emit_builtin_read_ptr();

        let write32_off = self.code.len();
        self.func_offsets.insert("__写入32位".into(), write32_off);
        self.emit_builtin_write32();

        let read32_off = self.code.len();
        self.func_offsets.insert("__读取32位".into(), read32_off);
        self.emit_builtin_read32();

        let write16_off = self.code.len();
        self.func_offsets.insert("__写入16位".into(), write16_off);
        self.emit_builtin_write16();

        let read16_off = self.code.len();
        self.func_offsets.insert("__读取16位".into(), read16_off);
        self.emit_builtin_read16();

        if self.is_windows() {
            let utf8_to_wide_off = self.code.len();
            self.func_offsets.insert("__转宽字符".into(), utf8_to_wide_off);
            self.func_offsets.insert("__long_utf8_to_wide".into(), utf8_to_wide_off);
            self.emit_builtin_utf8_to_wide();
        }

        // String char-at for string iteration
        let str_char_at_off = self.code.len();
        self.func_offsets.insert("__long_str_char_at".into(), str_char_at_off);
        self.emit_builtin_str_char_at();

        // Substring: __子串(str, start, end) -> new heap string
        let substr_off = self.code.len();
        self.func_offsets.insert("__子串".into(), substr_off);
        self.emit_builtin_substr();

        if self.is_windows() {
            // Callback table builtins
            let cb_init_off = self.code.len();
            self.func_offsets.insert("__long_cb_init".into(), cb_init_off);
            self.emit_builtin_cb_init();

            let cb_register_off = self.code.len();
            self.func_offsets.insert("__long_cb_register".into(), cb_register_off);
            self.emit_builtin_cb_register();

            let cb_dispatch_off = self.code.len();
            self.func_offsets.insert("__long_cb_dispatch".into(), cb_dispatch_off);
            self.emit_builtin_cb_dispatch();

            // Auto WndProc
            let auto_wndproc_off = self.code.len();
            self.func_offsets.insert("__long_auto_wndproc".into(), auto_wndproc_off);
            self.emit_builtin_auto_wndproc();

            // High-level window builtins (new API: 3/6 params)
            let create_win_off = self.code.len();
            self.func_offsets.insert("创建窗口".into(), create_win_off);
            self.emit_builtin_create_window();

            let add_btn_off = self.code.len();
            self.func_offsets.insert("按钮".into(), add_btn_off);
            self.emit_builtin_add_button();

            let add_lbl_off = self.code.len();
            self.func_offsets.insert("标签".into(), add_lbl_off);
            self.emit_builtin_add_label();

            let run_off = self.code.len();
            self.func_offsets.insert("运行".into(), run_off);
            self.emit_builtin_run_window();

            let quit_off = self.code.len();
            self.func_offsets.insert("退出窗口".into(), quit_off);
            self.emit_builtin_quit_window();

            let beep_off = self.code.len();
            self.func_offsets.insert("蜂鸣".into(), beep_off);
            self.emit_builtin_beep();

            // Async task management
            let async_init_off = self.code.len();
            self.func_offsets.insert("__long_async_init".into(), async_init_off);
            self.emit_builtin_async_init();

            let async_spawn_off = self.code.len();
            self.func_offsets.insert("异步执行".into(), async_spawn_off);
            self.emit_builtin_async_spawn();

            let async_wait_off = self.code.len();
            self.func_offsets.insert("等待全部".into(), async_wait_off);
            self.emit_builtin_async_wait_all();
        }
    }

    fn compile_function(&mut self, func: &Function, func_idx: usize) -> Result<(), String> {
        self.current_num_regs = func.blocks.iter()
            .flat_map(|b| b.instructions.iter())
            .filter_map(|i| self.max_reg_of(i))
            .max().map(|m| m + 1).unwrap_or(4);

        let frame = self.frame_size_for(func);
        let is_entry = func.is_entry;

        if is_entry {
            self.emit_bytes(&[0x55]);
            self.emit_bytes(&[0x48, 0x89, 0xE5]);
            self.emit_sub_rsp(frame);

            if self.is_windows() {
                self.emit_bytes(&[0xB9, 0xE9, 0xFD, 0x00, 0x00]);
                self.emit_bytes(&[0xFF, 0x15]);
                let p = self.code.len();
                self.emit_bytes(&[0, 0, 0, 0]);
                self.relocations.push(Relocation { offset: p, kind: RelocKind::GotPcRel, symbol: "__iat_SetConsoleOutputCP".into() });
                // Initialize callback table for window event binding
                self.emit_bytes(&[0xE8]);
                let cb_p = self.code.len();
                self.emit_bytes(&[0, 0, 0, 0]);
                self.call_patches.push((cb_p, "__long_cb_init".into()));
                // Initialize async task queue
                self.emit_bytes(&[0xE8]);
                let async_p = self.code.len();
                self.emit_bytes(&[0, 0, 0, 0]);
                self.call_patches.push((async_p, "__long_async_init".into()));
            }
        } else {
            self.emit_bytes(&[0x55]);
            self.emit_bytes(&[0x48, 0x89, 0xE5]);
            self.emit_sub_rsp(frame);
            if self.is_windows() {
                if func.params.len() > 0 { self.emit_mov_slot_rcx(self.slot(0)); }
                if func.params.len() > 1 { self.emit_mov_slot_rdx(self.slot(1)); }
                if func.params.len() > 2 { self.emit_mov_slot_r8(self.slot(2)); }
                if func.params.len() > 3 { self.emit_mov_slot_r9(self.slot(3)); }
                // Win64: params 5+ are at [rbp+48], [rbp+56], ... (caller's [rsp+32], [rsp+40]...)
                // After push rbp (8 bytes) + return addr (8 bytes) = rbp+16 is old rsp
                // Caller put param5 at [old_rsp+32] = [rbp+48]
                for i in 4..func.params.len() {
                    let caller_off = 16 + (i as i32) * 8; // rbp+16 = retaddr, +8*i for each param (including shadow)
                    self.emit_bytes(&[0x48, 0x8B, 0x85]); // mov rax, [rbp+disp32]
                    self.emit_i32(caller_off);
                    self.emit_mov_slot_rax(self.slot(i as u32));
                }
            } else {
                if func.params.len() > 0 { self.emit_mov_slot_rdi(self.slot(0)); }
                if func.params.len() > 1 { self.emit_mov_slot_rsi(self.slot(1)); }
                if func.params.len() > 2 { self.emit_mov_slot_rdx(self.slot(2)); }
                if func.params.len() > 3 { self.emit_mov_slot_rcx(self.slot(3)); }
                if func.params.len() > 4 { self.emit_mov_slot_r8(self.slot(4)); }
                if func.params.len() > 5 { self.emit_mov_slot_rsi(self.slot(5)); }
                for i in 6..func.params.len() {
                    let caller_off = 16 + ((i - 6) as i32) * 8;
                    self.emit_bytes(&[0x48, 0x8B, 0x85]);
                    self.emit_i32(caller_off);
                    self.emit_mov_slot_rax(self.slot(i as u32));
                }
            }
        }

        let mut blk_offsets = vec![0usize; func.blocks.len()];

        let mut last_mapped_line = 0usize;
        let is_main = func.is_main_file;
        for (bi, block) in func.blocks.iter().enumerate() {
            blk_offsets[bi] = self.code.len();

            for (ii, inst) in block.instructions.iter().enumerate() {
                let line = block.inst_lines.get(ii).copied().unwrap_or(0);
                if is_main && line > 0 && line != last_mapped_line {
                    self.source_map.push((self.code.len(), line));
                    last_mapped_line = line;
                }
                self.compile_instruction(inst, func_idx);
            }

            if let Some(term) = &block.terminator {
                self.compile_terminator(term, func_idx, is_entry, func.is_coroutine);
            }
        }

        while self.block_offsets.len() <= func_idx {
            self.block_offsets.push(Vec::new());
        }
        self.block_offsets[func_idx] = blk_offsets;

        if func.is_main_file {
            for (name, reg) in &func.var_names {
                let struct_name = func.reg_struct_names.iter()
                    .find(|(r, _)| r == reg)
                    .map(|(_, s)| s.clone());
                self.var_locations.push(VarLocation {
                    name: name.clone(),
                    func_name: func.name.clone(),
                    stack_offset: self.slot(*reg),
                    struct_name,
                });
            }
        }

        Ok(())
    }

    fn compile_instruction(&mut self, inst: &Instruction, func_idx: usize) {
        match inst {
            Instruction::IConst { dst, value } => {
                self.emit_mov_rax_imm64(*value);
                self.emit_mov_slot_rax(self.slot(*dst));
            }
            Instruction::FConst { dst, value } => {
                // Store float bits as i64 in the slot
                self.emit_mov_rax_imm64(value.to_bits() as i64);
                self.emit_mov_slot_rax(self.slot(*dst));
            }
            Instruction::SConst { dst, idx } => {
                self.emit_bytes(&[0x48, 0x8D, 0x05]);
                let patch = self.code.len();
                self.emit_bytes(&[0, 0, 0, 0]);
                let str_data_off = self.str_offsets.get(*idx).copied().unwrap_or(0);
                self.relocations.push(Relocation {
                    offset: patch,
                    kind: RelocKind::Rel32,
                    symbol: format!("__data_{}", str_data_off),
                });
                self.emit_mov_slot_rax(self.slot(*dst));
            }
            Instruction::BConst { dst, value } => {
                let v = if *value { 1i64 } else { 0 };
                self.emit_mov_rax_imm64(v);
                self.emit_mov_slot_rax(self.slot(*dst));
            }
            Instruction::NullConst { dst } => {
                self.emit_bytes(&[0x31, 0xC0]);
                self.emit_mov_slot_rax(self.slot(*dst));
            }

            // Integer arithmetic
            Instruction::IAdd { dst, a, b } => {
                self.emit_load_rax(self.slot(*a));
                self.emit_bytes(&[0x48, 0x03, 0x85]);
                self.emit_i32(self.slot(*b));
                self.emit_mov_slot_rax(self.slot(*dst));
            }
            Instruction::ISub { dst, a, b } => {
                self.emit_load_rax(self.slot(*a));
                self.emit_bytes(&[0x48, 0x2B, 0x85]);
                self.emit_i32(self.slot(*b));
                self.emit_mov_slot_rax(self.slot(*dst));
            }
            Instruction::IMul { dst, a, b } => {
                self.emit_load_rax(self.slot(*a));
                self.emit_bytes(&[0x48, 0x0F, 0xAF, 0x85]);
                self.emit_i32(self.slot(*b));
                self.emit_mov_slot_rax(self.slot(*dst));
            }
            Instruction::IDiv { dst, a, b } => {
                self.emit_load_rax(self.slot(*a));
                self.emit_bytes(&[0x48, 0x99]);
                self.emit_bytes(&[0x48, 0x8B, 0x8D]);
                self.emit_i32(self.slot(*b));
                self.emit_bytes(&[0x48, 0xF7, 0xF9]);
                self.emit_mov_slot_rax(self.slot(*dst));
            }
            Instruction::IMod { dst, a, b } => {
                self.emit_load_rax(self.slot(*a));
                self.emit_bytes(&[0x48, 0x99]);
                self.emit_bytes(&[0x48, 0x8B, 0x8D]);
                self.emit_i32(self.slot(*b));
                self.emit_bytes(&[0x48, 0xF7, 0xF9]);
                self.emit_bytes(&[0x48, 0x89, 0x95]);
                self.emit_i32(self.slot(*dst));
            }
            Instruction::INeg { dst, src } => {
                self.emit_load_rax(self.slot(*src));
                self.emit_bytes(&[0x48, 0xF7, 0xD8]);
                self.emit_mov_slot_rax(self.slot(*dst));
            }

            // Float arithmetic using SSE2
            Instruction::FAdd { dst, a, b } => {
                self.emit_float_binop(0x58, *dst, *a, *b); // addsd
            }
            Instruction::FSub { dst, a, b } => {
                self.emit_float_binop(0x5C, *dst, *a, *b); // subsd
            }
            Instruction::FMul { dst, a, b } => {
                self.emit_float_binop(0x59, *dst, *a, *b); // mulsd
            }
            Instruction::FDiv { dst, a, b } => {
                self.emit_float_binop(0x5E, *dst, *a, *b); // divsd
            }
            Instruction::FNeg { dst, src } => {
                // Load, xor with sign bit mask
                // movsd xmm0, [rbp+slot_src]
                self.emit_bytes(&[0xF2, 0x0F, 0x10, 0x85]);
                self.emit_i32(self.slot(*src));
                // xorpd xmm0, [sign_mask] - use subtraction from zero instead
                // pxor xmm1, xmm1; subsd xmm1, xmm0; movsd [dst], xmm1
                self.emit_bytes(&[0x66, 0x0F, 0xEF, 0xC9]); // pxor xmm1, xmm1
                self.emit_bytes(&[0xF2, 0x0F, 0x5C, 0xC8]); // subsd xmm1, xmm0
                self.emit_bytes(&[0xF2, 0x0F, 0x11, 0x8D]); // movsd [rbp+slot], xmm1
                self.emit_i32(self.slot(*dst));
            }
            Instruction::FCmp { dst, op, a, b } => {
                // movsd xmm0, [a]; ucomisd xmm0, [b]
                self.emit_bytes(&[0xF2, 0x0F, 0x10, 0x85]);
                self.emit_i32(self.slot(*a));
                self.emit_bytes(&[0x66, 0x0F, 0x2E, 0x85]);
                self.emit_i32(self.slot(*b));
                let setcc = match op {
                    CmpOp::Eq => [0x0F, 0x94, 0xC0],
                    CmpOp::Ne => [0x0F, 0x95, 0xC0],
                    CmpOp::Lt => [0x0F, 0x92, 0xC0], // setb (below for unsigned/float)
                    CmpOp::Gt => [0x0F, 0x97, 0xC0], // seta
                    CmpOp::Le => [0x0F, 0x96, 0xC0], // setbe
                    CmpOp::Ge => [0x0F, 0x93, 0xC0], // setae
                };
                self.emit_bytes(&setcc);
                self.emit_bytes(&[0x48, 0x0F, 0xB6, 0xC0]);
                self.emit_mov_slot_rax(self.slot(*dst));
            }

            // Integer comparison
            Instruction::ICmp { dst, op, a, b } => {
                self.emit_load_rax(self.slot(*a));
                self.emit_bytes(&[0x48, 0x3B, 0x85]);
                self.emit_i32(self.slot(*b));
                let setcc = match op {
                    CmpOp::Eq => [0x0F, 0x94, 0xC0],
                    CmpOp::Ne => [0x0F, 0x95, 0xC0],
                    CmpOp::Lt => [0x0F, 0x9C, 0xC0],
                    CmpOp::Gt => [0x0F, 0x9F, 0xC0],
                    CmpOp::Le => [0x0F, 0x9E, 0xC0],
                    CmpOp::Ge => [0x0F, 0x9D, 0xC0],
                };
                self.emit_bytes(&setcc);
                self.emit_bytes(&[0x48, 0x0F, 0xB6, 0xC0]);
                self.emit_mov_slot_rax(self.slot(*dst));
            }

            // Boolean
            Instruction::BoolAnd { dst, a, b } => {
                self.emit_load_rax(self.slot(*a));
                self.emit_bytes(&[0x48, 0x23, 0x85]);
                self.emit_i32(self.slot(*b));
                self.emit_mov_slot_rax(self.slot(*dst));
            }
            Instruction::BoolOr { dst, a, b } => {
                self.emit_load_rax(self.slot(*a));
                self.emit_bytes(&[0x48, 0x0B, 0x85]);
                self.emit_i32(self.slot(*b));
                self.emit_mov_slot_rax(self.slot(*dst));
            }
            Instruction::BoolNot { dst, src } => {
                self.emit_load_rax(self.slot(*src));
                self.emit_bytes(&[0x48, 0x83, 0xF0, 0x01]);
                self.emit_mov_slot_rax(self.slot(*dst));
            }

            // Bitwise operations
            Instruction::IBitAnd { dst, a, b } => {
                self.emit_load_rax(self.slot(*a));
                self.emit_bytes(&[0x48, 0x23, 0x85]); // and rax, [rbp+disp]
                self.emit_i32(self.slot(*b));
                self.emit_mov_slot_rax(self.slot(*dst));
            }
            Instruction::IBitOr { dst, a, b } => {
                self.emit_load_rax(self.slot(*a));
                self.emit_bytes(&[0x48, 0x0B, 0x85]); // or rax, [rbp+disp]
                self.emit_i32(self.slot(*b));
                self.emit_mov_slot_rax(self.slot(*dst));
            }
            Instruction::IBitXor { dst, a, b } => {
                self.emit_load_rax(self.slot(*a));
                self.emit_bytes(&[0x48, 0x33, 0x85]); // xor rax, [rbp+disp]
                self.emit_i32(self.slot(*b));
                self.emit_mov_slot_rax(self.slot(*dst));
            }
            Instruction::IBitNot { dst, src } => {
                self.emit_load_rax(self.slot(*src));
                self.emit_bytes(&[0x48, 0xF7, 0xD0]); // not rax
                self.emit_mov_slot_rax(self.slot(*dst));
            }
            Instruction::IShl { dst, a, b } => {
                self.emit_load_rax(self.slot(*a));
                self.emit_bytes(&[0x48, 0x8B, 0x8D]); // mov rcx, [rbp+disp]
                self.emit_i32(self.slot(*b));
                self.emit_bytes(&[0x48, 0xD3, 0xE0]); // shl rax, cl
                self.emit_mov_slot_rax(self.slot(*dst));
            }
            Instruction::IShr { dst, a, b } => {
                self.emit_load_rax(self.slot(*a));
                self.emit_bytes(&[0x48, 0x8B, 0x8D]); // mov rcx, [rbp+disp]
                self.emit_i32(self.slot(*b));
                self.emit_bytes(&[0x48, 0xD3, 0xF8]); // sar rax, cl
                self.emit_mov_slot_rax(self.slot(*dst));
            }

            // Type conversion
            Instruction::I2F { dst, src } => {
                // cvtsi2sd xmm0, [rbp+src]
                self.emit_bytes(&[0xF2, 0x48, 0x0F, 0x2A, 0x85]);
                self.emit_i32(self.slot(*src));
                // movsd [rbp+dst], xmm0
                self.emit_bytes(&[0xF2, 0x0F, 0x11, 0x85]);
                self.emit_i32(self.slot(*dst));
            }
            Instruction::F2I { dst, src } => {
                // cvttsd2si rax, [rbp+src]
                self.emit_bytes(&[0xF2, 0x48, 0x0F, 0x2C, 0x85]);
                self.emit_i32(self.slot(*src));
                self.emit_mov_slot_rax(self.slot(*dst));
            }
            Instruction::I2S { dst, src } => {
                // Call 转文字(value)
                self.emit_setup_call_args(&[*src]);
                self.emit_bytes(&[0xE8]);
                let patch = self.code.len();
                self.emit_bytes(&[0, 0, 0, 0]);
                self.call_patches.push((patch, "转文字".into()));
                self.emit_mov_slot_rax(self.slot(*dst));
            }
            Instruction::S2I { dst, src } => {
                // Call __long_strtoi(str)
                self.emit_setup_call_args(&[*src]);
                self.emit_bytes(&[0xE8]);
                let patch = self.code.len();
                self.emit_bytes(&[0, 0, 0, 0]);
                self.call_patches.push((patch, "__long_strtoi".into()));
                self.emit_mov_slot_rax(self.slot(*dst));
            }

            Instruction::Move { dst, src } => {
                self.emit_load_rax(self.slot(*src));
                self.emit_mov_slot_rax(self.slot(*dst));
            }

            // Function calls
            Instruction::Call { dst, func, args } => {
                self.emit_setup_call_args(args);
                self.emit_bytes(&[0xE8]);
                let patch = self.code.len();
                self.emit_bytes(&[0, 0, 0, 0]);
                self.call_patches.push((patch, func.clone()));
                if let Some(d) = dst {
                    self.emit_mov_slot_rax(self.slot(*d));
                }
            }
            Instruction::FuncAddr { dst, func } => {
                // lea rax, [rip + func_offset] — load function code address
                self.emit_bytes(&[0x48, 0x8D, 0x05]); // lea rax, [rip+disp32]
                let patch = self.code.len();
                self.emit_bytes(&[0, 0, 0, 0]);
                self.call_patches.push((patch, func.clone()));
                self.emit_mov_slot_rax(self.slot(*dst));
            }
            Instruction::CallIndirect { dst, addr, args } => {
                // Save function pointer to r10 BEFORE setting up args (args clobber rax/rcx/rdx/r8/r9)
                self.emit_load_rax(self.slot(*addr));
                self.emit_bytes(&[0x49, 0x89, 0xC2]); // mov r10, rax
                self.emit_setup_call_args(args);
                self.emit_bytes(&[0x41, 0xFF, 0xD2]); // call r10
                if let Some(d) = dst {
                    self.emit_mov_slot_rax(self.slot(*d));
                }
            }
            Instruction::ExternCall { dst, func, args } => {
                self.emit_setup_call_args(args);
                self.emit_bytes(&[0xFF, 0x15]);
                let patch = self.code.len();
                self.emit_bytes(&[0, 0, 0, 0]);
                self.relocations.push(Relocation {
                    offset: patch,
                    kind: RelocKind::GotPcRel,
                    symbol: format!("__iat_{}", func),
                });
                if let Some(d) = dst {
                    self.emit_mov_slot_rax(self.slot(*d));
                }
            }

            // String operations
            Instruction::StrConcat { dst, a, b } => {
                self.emit_setup_call_args(&[*a, *b]);
                self.emit_bytes(&[0xE8]);
                let patch = self.code.len();
                self.emit_bytes(&[0, 0, 0, 0]);
                self.call_patches.push((patch, "__long_strcat".into()));
                self.emit_mov_slot_rax(self.slot(*dst));
            }
            Instruction::StrLen { dst, s } => {
                self.emit_setup_call_args(&[*s]);
                self.emit_bytes(&[0xE8]);
                let patch = self.code.len();
                self.emit_bytes(&[0, 0, 0, 0]);
                self.call_patches.push((patch, "__long_strlen".into()));
                self.emit_mov_slot_rax(self.slot(*dst));
            }

            // Array operations
            Instruction::ArrayNew { dst, size } => {
                self.emit_setup_call_args(&[*size]);
                self.emit_bytes(&[0xE8]);
                let patch = self.code.len();
                self.emit_bytes(&[0, 0, 0, 0]);
                self.call_patches.push((patch, "__long_heap_alloc".into()));
                self.emit_mov_slot_rax(self.slot(*dst));
            }
            Instruction::ArrayLen { dst, arr } => {
                // Array layout: [length(8)][capacity(8)][data...]
                self.emit_load_rax(self.slot(*arr));
                self.emit_bytes(&[0x48, 0x8B, 0x00]); // mov rax, [rax]
                self.emit_mov_slot_rax(self.slot(*dst));
            }
            Instruction::ArrayPush { arr, value } => {
                self.emit_setup_call_args(&[*arr, *value]);
                self.emit_bytes(&[0xE8]);
                let patch = self.code.len();
                self.emit_bytes(&[0, 0, 0, 0]);
                self.call_patches.push((patch, "数组添加".into()));
            }

            // Memory operations
            Instruction::GetField { dst, obj, field_idx } => {
                // obj[field_idx * 8]
                self.emit_load_rax(self.slot(*obj));
                let offset = (*field_idx as i32).wrapping_mul(8);
                if offset == 0 {
                    self.emit_bytes(&[0x48, 0x8B, 0x00]); // mov rax, [rax]
                } else {
                    self.emit_bytes(&[0x48, 0x8B, 0x80]); // mov rax, [rax+disp32]
                    self.emit_i32(offset);
                }
                self.emit_mov_slot_rax(self.slot(*dst));
            }
            Instruction::SetField { obj, field_idx, value } => {
                // obj[field_idx * 8] = value
                self.emit_load_rax(self.slot(*value));
                self.emit_bytes(&[0x48, 0x8B, 0x8D]); // mov rcx, [rbp+disp]
                self.emit_i32(self.slot(*obj));
                let offset = (*field_idx as i32).wrapping_mul(8);
                if offset == 0 {
                    self.emit_bytes(&[0x48, 0x89, 0x01]); // mov [rcx], rax
                } else {
                    self.emit_bytes(&[0x48, 0x89, 0x81]); // mov [rcx+disp32], rax
                    self.emit_i32(offset);
                }
            }
            Instruction::GetIndex { dst, arr, idx } => {
                // Array layout: [length(8)][capacity(8)][elements...]
                // element = arr + 16 + idx * 8
                self.emit_load_rax(self.slot(*arr));
                self.emit_bytes(&[0x48, 0x83, 0xC0, 0x10]); // add rax, 16
                self.emit_bytes(&[0x48, 0x8B, 0x8D]); // mov rcx, [rbp+disp]
                self.emit_i32(self.slot(*idx));
                self.emit_bytes(&[0x48, 0xC1, 0xE1, 0x03]); // shl rcx, 3
                self.emit_bytes(&[0x48, 0x01, 0xC8]); // add rax, rcx
                self.emit_bytes(&[0x48, 0x8B, 0x00]); // mov rax, [rax]
                self.emit_mov_slot_rax(self.slot(*dst));
            }
            Instruction::SetIndex { arr, idx, value } => {
                // arr + 16 + idx * 8 = value
                self.emit_load_rax(self.slot(*arr));
                self.emit_bytes(&[0x48, 0x83, 0xC0, 0x10]); // add rax, 16
                self.emit_bytes(&[0x48, 0x8B, 0x8D]); // mov rcx, [rbp+disp]
                self.emit_i32(self.slot(*idx));
                self.emit_bytes(&[0x48, 0xC1, 0xE1, 0x03]); // shl rcx, 3
                self.emit_bytes(&[0x48, 0x01, 0xC8]); // add rax, rcx
                self.emit_bytes(&[0x48, 0x8B, 0x95]); // mov rdx, [rbp+disp]
                self.emit_i32(self.slot(*value));
                self.emit_bytes(&[0x48, 0x89, 0x10]); // mov [rax], rdx
            }

            Instruction::Load { dst, addr } => {
                self.emit_load_rax(self.slot(*addr));
                self.emit_bytes(&[0x48, 0x8B, 0x00]);
                self.emit_mov_slot_rax(self.slot(*dst));
            }
            Instruction::Store { addr, value } => {
                self.emit_load_rax(self.slot(*value));
                self.emit_bytes(&[0x48, 0x8B, 0x8D]);
                self.emit_i32(self.slot(*addr));
                self.emit_bytes(&[0x48, 0x89, 0x01]);
            }
            Instruction::StackAlloc { dst, .. } => {
                // Allocate 64 bytes on the stack for a jmp_buf or similar
                self.emit_bytes(&[0x48, 0x8D, 0x85]); // lea rax, [rbp-<deep_slot>]
                let deep_slot = self.slot(self.current_num_regs + 8);
                self.emit_i32(deep_slot);
                self.emit_mov_slot_rax(self.slot(*dst));
            }

            // Coroutine instructions - call runtime stubs
            Instruction::CoroSpawn { dst, func, args } => {
                // Call __long_coro_init first time, then __long_coro_create
                self.emit_bytes(&[0xE8]);
                let p1 = self.code.len();
                self.emit_bytes(&[0, 0, 0, 0]);
                self.call_patches.push((p1, "__long_coro_init".into()));

                // Load function address into rcx/rdi
                self.emit_bytes(&[0x48, 0x8D, 0x05]); // lea rax, [rip+disp]
                let p2 = self.code.len();
                self.emit_bytes(&[0, 0, 0, 0]);
                self.call_patches.push((p2, func.clone()));
                if self.is_windows() {
                    self.emit_bytes(&[0x48, 0x89, 0xC1]); // mov rcx, rax (func)
                    self.emit_mov_rax_imm64(0x10000); // 64KB stack
                    self.emit_bytes(&[0x48, 0x89, 0xC2]); // mov rdx, rax (stack size)
                } else {
                    self.emit_bytes(&[0x48, 0x89, 0xC7]); // mov rdi, rax
                    self.emit_mov_rax_imm64(0x10000);
                    self.emit_bytes(&[0x48, 0x89, 0xC6]); // mov rsi, rax
                }
                self.emit_bytes(&[0xE8]);
                let p3 = self.code.len();
                self.emit_bytes(&[0, 0, 0, 0]);
                self.call_patches.push((p3, "__long_coro_create".into()));
                self.emit_mov_slot_rax(self.slot(*dst));
            }
            Instruction::CoroYield { .. } => {
                // Switch back to main fiber via SwitchToFiber
                self.emit_bytes(&[0x48, 0x8D, 0x05]); // lea rax, [rip+__main_fiber]
                let p_mf = self.code.len();
                self.emit_bytes(&[0, 0, 0, 0]);
                self.relocations.push(Relocation {
                    offset: p_mf, kind: RelocKind::Rel32,
                    symbol: format!("__data_{}", self.main_fiber_off),
                });
                self.emit_bytes(&[0x48, 0x8B, 0x08]); // mov rcx, [rax] (main fiber handle)
                self.emit_bytes(&[0xE8]);
                let p_sw = self.code.len();
                self.emit_bytes(&[0, 0, 0, 0]);
                self.call_patches.push((p_sw, "__long_coro_switch".into()));
            }
            Instruction::CoroAwait { dst, coro } => {
                // Switch to the coroutine fiber and get result
                self.emit_setup_call_args(&[*coro]);
                self.emit_bytes(&[0xE8]);
                let patch = self.code.len();
                self.emit_bytes(&[0, 0, 0, 0]);
                self.call_patches.push((patch, "__long_coro_switch".into()));
                self.emit_mov_slot_rax(self.slot(*dst));
            }
            Instruction::CoroResume { dst, coro } => {
                self.emit_setup_call_args(&[*coro]);
                self.emit_bytes(&[0xE8]);
                let patch = self.code.len();
                self.emit_bytes(&[0, 0, 0, 0]);
                self.call_patches.push((patch, "__long_coro_switch".into()));
                self.emit_mov_slot_rax(self.slot(*dst));
            }
            Instruction::ChanCreate { dst, capacity } => {
                // Allocate channel: [cap(8)][len(8)][read_pos(8)][write_pos(8)][buffer...]
                let total = if let Some(cap) = capacity {
                    self.emit_load_rax(self.slot(*cap));
                    self.emit_bytes(&[0x48, 0xC1, 0xE0, 0x03]); // shl rax, 3
                    self.emit_bytes(&[0x48, 0x83, 0xC0, 0x20]); // add rax, 32
                    self.emit_bytes(&[0x48, 0x89, 0xC1]); // mov rcx, rax
                    0 // dynamic
                } else {
                    0
                };
                if capacity.is_none() {
                    self.emit_mov_rax_imm64(32 + 8 * 16);
                    if self.is_windows() {
                        self.emit_bytes(&[0x48, 0x89, 0xC1]);
                    } else {
                        self.emit_bytes(&[0x48, 0x89, 0xC7]);
                    }
                }
                self.emit_bytes(&[0xE8]);
                let patch = self.code.len();
                self.emit_bytes(&[0, 0, 0, 0]);
                self.call_patches.push((patch, "__long_heap_alloc".into()));
                self.emit_mov_slot_rax(self.slot(*dst));
            }
            Instruction::ChanSend { chan, value } => {
                // Simple ring buffer write
                self.emit_load_rax(self.slot(*chan));
                self.emit_bytes(&[0x48, 0x8B, 0x8D]); // mov rcx, [rbp+disp] (value)
                self.emit_i32(self.slot(*value));
                // Write value at buffer[write_pos]
                self.emit_bytes(&[0x48, 0x8B, 0x50, 0x18]); // mov rdx, [rax+24] (write_pos)
                self.emit_bytes(&[0x48, 0x89, 0x4C, 0xD0, 0x20]); // mov [rax+rdx*8+32], rcx
                // Increment write_pos
                self.emit_bytes(&[0x48, 0xFF, 0xC2]); // inc rdx
                self.emit_bytes(&[0x48, 0x89, 0x50, 0x18]); // mov [rax+24], rdx
                // Increment len
                self.emit_bytes(&[0x48, 0xFF, 0x40, 0x08]); // inc [rax+8]
            }
            Instruction::ChanRecv { dst, chan } => {
                self.emit_load_rax(self.slot(*chan));
                // Read value from buffer[read_pos]
                self.emit_bytes(&[0x48, 0x8B, 0x50, 0x10]); // mov rdx, [rax+16] (read_pos)
                self.emit_bytes(&[0x48, 0x8B, 0x4C, 0xD0, 0x20]); // mov rcx, [rax+rdx*8+32]
                // Increment read_pos
                self.emit_bytes(&[0x48, 0xFF, 0xC2]); // inc rdx
                self.emit_bytes(&[0x48, 0x89, 0x50, 0x10]); // mov [rax+16], rdx
                // Decrement len
                self.emit_bytes(&[0x48, 0xFF, 0x48, 0x08]); // dec [rax+8]
                self.emit_bytes(&[0x48, 0x89, 0xC8]); // mov rax, rcx
                self.emit_mov_slot_rax(self.slot(*dst));
            }
            Instruction::ChanClose { chan } => {
                // Mark channel as closed by setting capacity to 0
                self.emit_load_rax(self.slot(*chan));
                self.emit_bytes(&[0x48, 0xC7, 0x00, 0x00, 0x00, 0x00, 0x00]); // mov qword [rax], 0
            }

            // Thread instructions
            Instruction::ThreadCreate { dst, func, args } => {
                // Load function address
                self.emit_bytes(&[0x48, 0x8D, 0x05]); // lea rax, [rip+disp]
                let p1 = self.code.len();
                self.emit_bytes(&[0, 0, 0, 0]);
                self.call_patches.push((p1, func.clone()));
                if self.is_windows() {
                    self.emit_bytes(&[0x48, 0x89, 0xC1]); // mov rcx, rax
                    self.emit_bytes(&[0x48, 0x31, 0xD2]); // xor rdx, rdx
                } else {
                    self.emit_bytes(&[0x48, 0x89, 0xC7]); // mov rdi, rax
                    self.emit_bytes(&[0x48, 0x31, 0xF6]); // xor rsi, rsi
                }
                self.emit_bytes(&[0xE8]);
                let p2 = self.code.len();
                self.emit_bytes(&[0, 0, 0, 0]);
                self.call_patches.push((p2, "__long_thread_create".into()));
                self.emit_mov_slot_rax(self.slot(*dst));
            }
            Instruction::ThreadJoin { thread } => {
                if self.is_windows() {
                    // WaitForSingleObject(handle, INFINITE)
                    self.emit_load_rax(self.slot(*thread));
                    self.emit_bytes(&[0x48, 0x89, 0xC1]); // mov rcx, rax
                    self.emit_bytes(&[0x48, 0xC7, 0xC2, 0xFF, 0xFF, 0xFF, 0xFF]); // mov rdx, -1 (INFINITE)
                    self.emit_bytes(&[0xFF, 0x15]);
                    let p = self.code.len();
                    self.emit_bytes(&[0, 0, 0, 0]);
                    self.relocations.push(Relocation {
                        offset: p, kind: RelocKind::GotPcRel,
                        symbol: "__iat_WaitForSingleObject".into(),
                    });
                }
            }

            // Error handling
            Instruction::SetJmp { dst, buf } => {
                self.emit_setup_call_args(&[*buf]);
                self.emit_bytes(&[0xE8]);
                let patch = self.code.len();
                self.emit_bytes(&[0, 0, 0, 0]);
                self.call_patches.push((patch, "__long_setjmp".into()));
                self.emit_mov_slot_rax(self.slot(*dst));
            }
            Instruction::LongJmp { buf, value } => {
                self.emit_setup_call_args(&[*buf, *value]);
                self.emit_bytes(&[0xE8]);
                let patch = self.code.len();
                self.emit_bytes(&[0, 0, 0, 0]);
                self.call_patches.push((patch, "__long_longjmp".into()));
            }

            Instruction::GlobalLoad { dst, name } => {
                if let Some(&data_off) = self.global_var_offsets.get(name) {
                    // lea rax, [rip + disp32]  — address of global in .data
                    self.emit_bytes(&[0x48, 0x8D, 0x05]);
                    let p = self.code.len();
                    self.emit_bytes(&[0, 0, 0, 0]);
                    self.relocations.push(Relocation {
                        offset: p,
                        kind: RelocKind::Rel32,
                        symbol: format!("__data_{}", data_off),
                    });
                    // mov rax, [rax]  — load the 8-byte value
                    self.emit_bytes(&[0x48, 0x8B, 0x00]);
                    self.emit_mov_slot_rax(self.slot(*dst));
                } else {
                    self.emit_bytes(&[0x48, 0x31, 0xC0]); // xor rax, rax
                    self.emit_mov_slot_rax(self.slot(*dst));
                }
            }

            Instruction::GlobalStore { name, value } => {
                if let Some(&data_off) = self.global_var_offsets.get(name) {
                    self.emit_load_rax(self.slot(*value));
                    self.emit_bytes(&[0x48, 0x89, 0xC1]); // mov rcx, rax
                    // lea rax, [rip + disp32]  — address of global in .data
                    self.emit_bytes(&[0x48, 0x8D, 0x05]);
                    let p = self.code.len();
                    self.emit_bytes(&[0, 0, 0, 0]);
                    self.relocations.push(Relocation {
                        offset: p,
                        kind: RelocKind::Rel32,
                        symbol: format!("__data_{}", data_off),
                    });
                    // mov [rax], rcx  — store the 8-byte value
                    self.emit_bytes(&[0x48, 0x89, 0x08]);
                }
            }
        }
    }

    fn compile_terminator(&mut self, term: &Terminator, func_idx: usize, is_entry: bool, is_coroutine: bool) {
        match term {
            Terminator::Return(val) => {
                if let Some(reg) = val {
                    self.emit_load_rax(self.slot(*reg));
                }
                if is_coroutine && self.is_windows() {
                    // Coroutine function ending: switch back to main fiber before exiting
                    // (a fiber's entry function must NOT return, it would terminate the thread)
                    self.emit_bytes(&[0x48, 0x8D, 0x05]); // lea rax, [rip+__main_fiber]
                    let p_mf = self.code.len();
                    self.emit_bytes(&[0, 0, 0, 0]);
                    self.relocations.push(Relocation {
                        offset: p_mf, kind: RelocKind::Rel32,
                        symbol: format!("__data_{}", self.main_fiber_off),
                    });
                    self.emit_bytes(&[0x48, 0x8B, 0x08]); // mov rcx, [rax]
                    self.emit_bytes(&[0xE8]);
                    let p_sw = self.code.len();
                    self.emit_bytes(&[0, 0, 0, 0]);
                    self.call_patches.push((p_sw, "__long_coro_switch".into()));
                    // infinite loop guard (should never reach here)
                    self.emit_bytes(&[0xEB, 0xFE]); // jmp $
                } else if is_entry {
                    if self.is_windows() {
                        self.emit_bytes(&[0x31, 0xC9]);
                        self.emit_bytes(&[0xFF, 0x15]);
                        let patch = self.code.len();
                        self.emit_bytes(&[0, 0, 0, 0]);
                        self.relocations.push(Relocation {
                            offset: patch,
                            kind: RelocKind::GotPcRel,
                            symbol: "__iat_ExitProcess".into(),
                        });
                    } else {
                        self.emit_bytes(&[0x48, 0x31, 0xFF]);
                        self.emit_bytes(&[0x48, 0xC7, 0xC0, 0x3C, 0x00, 0x00, 0x00]);
                        self.emit_bytes(&[0x0F, 0x05]);
                    }
                } else {
                    self.emit_bytes(&[0xC9, 0xC3]);
                }
            }
            Terminator::Branch(target) => {
                self.emit_bytes(&[0xE9]);
                let patch = self.code.len();
                self.emit_bytes(&[0, 0, 0, 0]);
                self.branch_patches.push((patch, func_idx, *target));
            }
            Terminator::CondBranch { cond, then_bb, else_bb } => {
                self.emit_load_rax(self.slot(*cond));
                self.emit_bytes(&[0x48, 0x85, 0xC0]);
                self.emit_bytes(&[0x0F, 0x85]);
                let patch_then = self.code.len();
                self.emit_bytes(&[0, 0, 0, 0]);
                self.branch_patches.push((patch_then, func_idx, *then_bb));
                self.emit_bytes(&[0xE9]);
                let patch_else = self.code.len();
                self.emit_bytes(&[0, 0, 0, 0]);
                self.branch_patches.push((patch_else, func_idx, *else_bb));
            }
        }
    }

    // ---- Float SSE2 helper ----
    fn emit_float_binop(&mut self, sse_op: u8, dst: u32, a: u32, b: u32) {
        // movsd xmm0, [rbp+slot_a]
        self.emit_bytes(&[0xF2, 0x0F, 0x10, 0x85]);
        self.emit_i32(self.slot(a));
        // <op>sd xmm0, [rbp+slot_b]
        self.emit_bytes(&[0xF2, 0x0F, sse_op, 0x85]);
        self.emit_i32(self.slot(b));
        // movsd [rbp+slot_dst], xmm0
        self.emit_bytes(&[0xF2, 0x0F, 0x11, 0x85]);
        self.emit_i32(self.slot(dst));
    }

    // ---- Win64 calling convention helpers ----

    fn emit_setup_call_args(&mut self, args: &[u32]) {
        if self.is_windows() {
            if args.len() > 0 { self.emit_load_rax(self.slot(args[0])); self.emit_bytes(&[0x48, 0x89, 0xC1]); }
            if args.len() > 1 { self.emit_load_rax(self.slot(args[1])); self.emit_bytes(&[0x48, 0x89, 0xC2]); }
            if args.len() > 2 { self.emit_load_rax(self.slot(args[2])); self.emit_bytes(&[0x49, 0x89, 0xC0]); }
            if args.len() > 3 { self.emit_load_rax(self.slot(args[3])); self.emit_bytes(&[0x49, 0x89, 0xC1]); }
            for i in 4..args.len() {
                self.emit_load_rax(self.slot(args[i]));
                let stack_off = ((i - 4) * 8 + 32) as i32;
                self.emit_bytes(&[0x48, 0x89, 0x44, 0x24]);
                self.code.push(stack_off as u8);
            }
        } else {
            if args.len() > 0 { self.emit_load_rax(self.slot(args[0])); self.emit_bytes(&[0x48, 0x89, 0xC7]); }
            if args.len() > 1 { self.emit_load_rax(self.slot(args[1])); self.emit_bytes(&[0x48, 0x89, 0xC6]); }
            if args.len() > 2 { self.emit_load_rax(self.slot(args[2])); self.emit_bytes(&[0x48, 0x89, 0xC2]); }
            if args.len() > 3 { self.emit_load_rax(self.slot(args[3])); self.emit_bytes(&[0x48, 0x89, 0xC1]); }
            if args.len() > 4 { self.emit_load_rax(self.slot(args[4])); self.emit_bytes(&[0x49, 0x89, 0xC0]); }
            if args.len() > 5 { self.emit_load_rax(self.slot(args[5])); self.emit_bytes(&[0x49, 0x89, 0xC1]); }
        }
    }

    // ---- Builtin subroutines ----

    fn emit_builtin_heap_alloc(&mut self) {
        // __long_heap_alloc: RCX = size (Win64), returns ptr in RAX
        self.emit_bytes(&[0x55]);
        self.emit_bytes(&[0x48, 0x89, 0xE5]);
        self.emit_sub_rsp(64);
        self.emit_bytes(&[0x48, 0x89, 0x4D, 0xF8]); // mov [rbp-8], rcx (save size)

        if self.is_windows() {
            // GetProcessHeap()
            self.emit_bytes(&[0xFF, 0x15]);
            let p1 = self.code.len();
            self.emit_bytes(&[0, 0, 0, 0]);
            self.relocations.push(Relocation { offset: p1, kind: RelocKind::GotPcRel, symbol: "__iat_GetProcessHeap".into() });
            // HeapAlloc(heap, 8=HEAP_ZERO_MEMORY, size)
            self.emit_bytes(&[0x48, 0x89, 0xC1]); // mov rcx, rax (heap)
            self.emit_bytes(&[0xBA, 0x08, 0x00, 0x00, 0x00]); // mov edx, 8 (HEAP_ZERO_MEMORY)
            self.emit_bytes(&[0x4C, 0x8B, 0x45, 0xF8]); // mov r8, [rbp-8] (size)
            self.emit_bytes(&[0xFF, 0x15]);
            let p2 = self.code.len();
            self.emit_bytes(&[0, 0, 0, 0]);
            self.relocations.push(Relocation { offset: p2, kind: RelocKind::GotPcRel, symbol: "__iat_HeapAlloc".into() });
        } else {
            // mmap(NULL, size, PROT_READ|PROT_WRITE, MAP_PRIVATE|MAP_ANONYMOUS, -1, 0)
            self.emit_bytes(&[0x48, 0x8B, 0x75, 0xF8]); // mov rsi, [rbp-8] (size)
            self.emit_bytes(&[0x48, 0x31, 0xFF]); // xor rdi, rdi
            self.emit_bytes(&[0xBA, 0x03, 0x00, 0x00, 0x00]); // mov edx, 3
            self.emit_bytes(&[0x49, 0xC7, 0xC2, 0x22, 0x00, 0x00, 0x00]); // mov r10, 0x22
            self.emit_bytes(&[0x49, 0xC7, 0xC0, 0xFF, 0xFF, 0xFF, 0xFF]); // mov r8, -1
            self.emit_bytes(&[0x4D, 0x31, 0xC9]); // xor r9, r9
            self.emit_bytes(&[0xB8, 0x09, 0x00, 0x00, 0x00]); // mov eax, 9
            self.emit_bytes(&[0x0F, 0x05]); // syscall
        }
        self.emit_bytes(&[0xC9, 0xC3]);
    }

    fn emit_builtin_heap_free(&mut self) {
        // __long_heap_free: RCX = ptr (Win64)
        self.emit_bytes(&[0x55]);
        self.emit_bytes(&[0x48, 0x89, 0xE5]);
        self.emit_sub_rsp(64);
        self.emit_bytes(&[0x48, 0x89, 0x4D, 0xF8]); // save ptr

        if self.is_windows() {
            self.emit_bytes(&[0xFF, 0x15]);
            let p1 = self.code.len();
            self.emit_bytes(&[0, 0, 0, 0]);
            self.relocations.push(Relocation { offset: p1, kind: RelocKind::GotPcRel, symbol: "__iat_GetProcessHeap".into() });
            self.emit_bytes(&[0x48, 0x89, 0xC1]); // mov rcx, rax (heap)
            self.emit_bytes(&[0x31, 0xD2]); // xor edx, edx (flags=0)
            self.emit_bytes(&[0x4C, 0x8B, 0x45, 0xF8]); // mov r8, [rbp-8] (ptr)
            self.emit_bytes(&[0xFF, 0x15]);
            let p2 = self.code.len();
            self.emit_bytes(&[0, 0, 0, 0]);
            self.relocations.push(Relocation { offset: p2, kind: RelocKind::GotPcRel, symbol: "__iat_HeapFree".into() });
        } else {
            // munmap(ptr, size) - simplified, just nop for now
            self.emit_bytes(&[0x90]); // nop
        }
        self.emit_bytes(&[0xC9, 0xC3]);
    }

    fn emit_builtin_strcat(&mut self) {
        // __long_strcat(a: ptr, b: ptr) -> new_string: ptr
        // Concatenate two null-terminated strings into a new heap-allocated buffer
        self.emit_bytes(&[0x55]);
        self.emit_bytes(&[0x48, 0x89, 0xE5]);
        self.emit_sub_rsp(128);
        self.emit_bytes(&[0x48, 0x89, 0x4D, 0xF8]); // mov [rbp-8], rcx (a)
        self.emit_bytes(&[0x48, 0x89, 0x55, 0xF0]); // mov [rbp-16], rdx (b)

        // strlen(a) -> r12
        self.emit_bytes(&[0x48, 0x8B, 0x7D, 0xF8]); // mov rdi, a (use rdi as temp)
        self.emit_bytes(&[0x31, 0xC9]); // xor ecx, ecx
        let lp1 = self.code.len();
        self.emit_bytes(&[0x80, 0x3C, 0x0F, 0x00]); // cmp byte [rdi+rcx], 0
        self.emit_bytes(&[0x74, 0x04]); // je +4
        self.emit_bytes(&[0x48, 0xFF, 0xC1]); // inc rcx
        let b1 = lp1 as i32 - (self.code.len() as i32 + 2);
        self.emit_bytes(&[0xEB, b1 as u8]);
        self.emit_bytes(&[0x48, 0x89, 0x4D, 0xE8]); // mov [rbp-24], rcx (len_a)

        // strlen(b) -> [rbp-32]
        self.emit_bytes(&[0x48, 0x8B, 0x7D, 0xF0]); // mov rdi, b
        self.emit_bytes(&[0x31, 0xC9]); // xor ecx, ecx
        let lp2 = self.code.len();
        self.emit_bytes(&[0x80, 0x3C, 0x0F, 0x00]);
        self.emit_bytes(&[0x74, 0x04]);
        self.emit_bytes(&[0x48, 0xFF, 0xC1]);
        let b2 = lp2 as i32 - (self.code.len() as i32 + 2);
        self.emit_bytes(&[0xEB, b2 as u8]);
        self.emit_bytes(&[0x48, 0x89, 0x4D, 0xE0]); // mov [rbp-32], rcx (len_b)

        // total = len_a + len_b + 1
        self.emit_bytes(&[0x48, 0x8B, 0x45, 0xE8]); // mov rax, len_a
        self.emit_bytes(&[0x48, 0x03, 0x45, 0xE0]); // add rax, len_b
        self.emit_bytes(&[0x48, 0xFF, 0xC0]); // inc rax
        if self.is_windows() {
            self.emit_bytes(&[0x48, 0x89, 0xC1]); // mov rcx, rax (size)
        } else {
            self.emit_bytes(&[0x48, 0x89, 0xC7]); // mov rdi, rax
        }
        self.emit_bytes(&[0xE8]);
        let p_alloc = self.code.len();
        self.emit_bytes(&[0, 0, 0, 0]);
        self.call_patches.push((p_alloc, "__long_heap_alloc".into()));
        self.emit_bytes(&[0x48, 0x89, 0x45, 0xD8]); // mov [rbp-40], rax (buf)

        // memcpy(buf, a, len_a)
        self.emit_bytes(&[0x48, 0x8B, 0x7D, 0xD8]); // mov rdi, buf
        self.emit_bytes(&[0x48, 0x8B, 0x75, 0xF8]); // mov rsi, a
        self.emit_bytes(&[0x48, 0x8B, 0x4D, 0xE8]); // mov rcx, len_a
        self.emit_bytes(&[0xF3, 0xA4]); // rep movsb

        // memcpy(buf+len_a, b, len_b+1) -- includes null terminator
        self.emit_bytes(&[0x48, 0x8B, 0x75, 0xF0]); // mov rsi, b
        self.emit_bytes(&[0x48, 0x8B, 0x4D, 0xE0]); // mov rcx, len_b
        self.emit_bytes(&[0x48, 0xFF, 0xC1]); // inc rcx (include null)
        self.emit_bytes(&[0xF3, 0xA4]); // rep movsb

        self.emit_bytes(&[0x48, 0x8B, 0x45, 0xD8]); // mov rax, buf
        self.emit_bytes(&[0xC9, 0xC3]);
    }

    fn emit_builtin_strlen(&mut self) {
        // 字符串长度(s: ptr) -> i64
        self.emit_bytes(&[0x55]);
        self.emit_bytes(&[0x48, 0x89, 0xE5]);
        self.emit_bytes(&[0x48, 0x89, 0xCF]); // mov rdi, rcx
        self.emit_bytes(&[0x31, 0xC0]); // xor eax, eax
        let lp = self.code.len();
        self.emit_bytes(&[0x80, 0x3C, 0x07, 0x00]); // cmp byte [rdi+rax], 0
        self.emit_bytes(&[0x74, 0x04]); // je +4
        self.emit_bytes(&[0x48, 0xFF, 0xC0]); // inc rax
        let back = lp as i32 - (self.code.len() as i32 + 2);
        self.emit_bytes(&[0xEB, back as u8]);
        self.emit_bytes(&[0x5D, 0xC3]);
    }

    fn emit_builtin_strcmp(&mut self) {
        // __long_strcmp(a: rcx, b: rdx) -> 0 if equal, nonzero otherwise
        self.emit_bytes(&[0x55]);
        self.emit_bytes(&[0x48, 0x89, 0xE5]);
        let lp = self.code.len();
        self.emit_bytes(&[0x8A, 0x01]); // mov al, [rcx]
        self.emit_bytes(&[0x3A, 0x02]); // cmp al, [rdx]
        self.emit_bytes(&[0x75, 0x09]); // jne diff
        self.emit_bytes(&[0x84, 0xC0]); // test al, al
        self.emit_bytes(&[0x74, 0x08]); // je equal
        self.emit_bytes(&[0x48, 0xFF, 0xC1]); // inc rcx
        self.emit_bytes(&[0x48, 0xFF, 0xC2]); // inc rdx
        let back = lp as i32 - (self.code.len() as i32 + 2);
        self.emit_bytes(&[0xEB, back as u8]);
        // equal: return 0
        self.emit_bytes(&[0x31, 0xC0]); // xor eax, eax
        self.emit_bytes(&[0x5D, 0xC3]);
        // diff: return al - [rdx] (nonzero)
        self.emit_bytes(&[0x0F, 0xB6, 0xC0]); // movzx eax, al
        self.emit_bytes(&[0x0F, 0xB6, 0x0A]); // movzx ecx, byte [rdx]
        self.emit_bytes(&[0x29, 0xC8]); // sub eax, ecx
        self.emit_bytes(&[0x5D, 0xC3]);
    }

    fn emit_builtin_array_len(&mut self) {
        // 数组长度(arr: rcx) -> length (first 8 bytes of array)
        self.emit_bytes(&[0x48, 0x8B, 0x01]); // mov rax, [rcx]
        self.emit_bytes(&[0xC3]);
    }

    fn emit_builtin_array_push(&mut self) {
        // 数组添加(arr: rcx, val: rdx) - appends value at arr[16 + len*8], increments len
        self.emit_bytes(&[0x55]);
        self.emit_bytes(&[0x48, 0x89, 0xE5]);
        self.emit_bytes(&[0x48, 0x8B, 0x01]); // mov rax, [rcx] (length)
        self.emit_bytes(&[0x48, 0x89, 0x54, 0xC1, 0x10]); // mov [rcx+rax*8+16], rdx
        self.emit_bytes(&[0x48, 0xFF, 0x01]); // inc qword [rcx] (length++)
        self.emit_bytes(&[0x5D, 0xC3]);
    }

    // ---- High-level window builtins ----

    // ---- Callback table builtins ----

    fn emit_builtin_cb_init(&mut self) {
        // __long_cb_init(): allocate 256*8=2048 bytes callback table, store in global
        self.emit_bytes(&[0x55, 0x48, 0x89, 0xE5]);
        self.emit_sub_rsp(48);
        // HeapAlloc(GetProcessHeap(), 8, 2048)
        self.emit_bytes(&[0xFF, 0x15]);
        let p1 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p1, kind: RelocKind::GotPcRel, symbol: "__iat_GetProcessHeap".into() });
        self.emit_bytes(&[0x48, 0x89, 0xC1]); // mov rcx, rax (heap handle)
        self.emit_bytes(&[0xBA, 0x08, 0x00, 0x00, 0x00]); // mov edx, 8 (HEAP_ZERO_MEMORY)
        self.emit_bytes(&[0x49, 0xC7, 0xC0, 0x00, 0x08, 0x00, 0x00]); // mov r8, 2048
        self.emit_bytes(&[0xFF, 0x15]);
        let p2 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p2, kind: RelocKind::GotPcRel, symbol: "__iat_HeapAlloc".into() });
        // Store table pointer to global __cb_table_ptr
        self.emit_bytes(&[0x48, 0x8D, 0x0D]); // lea rcx, [rip+cb_table_ptr]
        let p3 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p3, kind: RelocKind::Rel32, symbol: format!("__data_{}", self.cb_table_ptr_off) });
        self.emit_bytes(&[0x48, 0x89, 0x01]); // mov [rcx], rax
        self.emit_bytes(&[0xC9, 0xC3]); // leave; ret
    }

    fn emit_builtin_cb_register(&mut self) {
        // __long_cb_register(id: rcx, func_ptr: rdx): table[id*8] = func_ptr
        self.emit_bytes(&[0x55, 0x48, 0x89, 0xE5]);
        self.emit_sub_rsp(48);
        self.emit_bytes(&[0x48, 0x89, 0x4D, 0xF8]); // [rbp-8] = id
        self.emit_bytes(&[0x48, 0x89, 0x55, 0xF0]); // [rbp-16] = func_ptr
        // Load table pointer
        self.emit_bytes(&[0x48, 0x8D, 0x05]); // lea rax, [rip+cb_table_ptr]
        let p1 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p1, kind: RelocKind::Rel32, symbol: format!("__data_{}", self.cb_table_ptr_off) });
        self.emit_bytes(&[0x48, 0x8B, 0x00]); // mov rax, [rax] (table base)
        // table[id*8] = func_ptr
        self.emit_bytes(&[0x48, 0x8B, 0x4D, 0xF8]); // mov rcx, id
        self.emit_bytes(&[0x48, 0xC1, 0xE1, 0x03]); // shl rcx, 3 (id*8)
        self.emit_bytes(&[0x48, 0x8B, 0x55, 0xF0]); // mov rdx, func_ptr
        self.emit_bytes(&[0x48, 0x89, 0x14, 0x08]); // mov [rax+rcx], rdx
        self.emit_bytes(&[0xC9, 0xC3]);
    }

    fn emit_builtin_cb_dispatch(&mut self) {
        // __long_cb_dispatch(id: rcx): if table[id*8] != 0, call it
        self.emit_bytes(&[0x55, 0x48, 0x89, 0xE5]);
        self.emit_sub_rsp(48);
        self.emit_bytes(&[0x48, 0x89, 0x4D, 0xF8]); // [rbp-8] = id
        // Load table pointer
        self.emit_bytes(&[0x48, 0x8D, 0x05]); // lea rax, [rip+cb_table_ptr]
        let p1 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p1, kind: RelocKind::Rel32, symbol: format!("__data_{}", self.cb_table_ptr_off) });
        self.emit_bytes(&[0x48, 0x8B, 0x00]); // mov rax, [rax] (table base)
        // ptr = table[id*8]
        self.emit_bytes(&[0x48, 0x8B, 0x4D, 0xF8]); // mov rcx, id
        self.emit_bytes(&[0x48, 0xC1, 0xE1, 0x03]); // shl rcx, 3
        self.emit_bytes(&[0x48, 0x8B, 0x04, 0x08]); // mov rax, [rax+rcx]
        // if rax == 0, skip call
        self.emit_bytes(&[0x48, 0x85, 0xC0]); // test rax, rax
        self.emit_bytes(&[0x74, 0x02]); // jz skip (2 bytes: call rax)
        self.emit_bytes(&[0xFF, 0xD0]); // call rax
        // skip:
        self.emit_bytes(&[0xC9, 0xC3]);
    }

    fn emit_builtin_auto_wndproc(&mut self) {
        // __long_auto_wndproc(hwnd: rcx, msg: edx, wparam: r8, lparam: r9) -> i64
        self.emit_bytes(&[0x55, 0x48, 0x89, 0xE5]);
        self.emit_sub_rsp(96);
        // Save all params for possible DefWindowProcW call
        self.emit_bytes(&[0x48, 0x89, 0x4D, 0xF8]); // [rbp-8] = hwnd
        self.emit_bytes(&[0x89, 0x55, 0xF0]);         // [rbp-16] = msg (32-bit)
        self.emit_bytes(&[0x4C, 0x89, 0x45, 0xE8]); // [rbp-24] = wparam
        self.emit_bytes(&[0x4C, 0x89, 0x4D, 0xE0]); // [rbp-32] = lparam

        // if msg == WM_COMMAND (273)
        self.emit_bytes(&[0x81, 0xFA, 0x11, 0x01, 0x00, 0x00]); // cmp edx, 273
        let jne_cmd = self.code.len();
        self.emit_bytes(&[0x0F, 0x85, 0x00, 0x00, 0x00, 0x00]); // jne check_destroy (patch)
        // WM_COMMAND: id = wparam & 0xFFFF
        self.emit_bytes(&[0x4C, 0x89, 0xC1]); // mov rcx, r8 (wparam)
        self.emit_bytes(&[0x48, 0x81, 0xE1, 0xFF, 0xFF, 0x00, 0x00]); // and rcx, 0xFFFF
        // call __long_cb_dispatch(id)
        self.emit_bytes(&[0xE8]);
        let p_disp = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.call_patches.push((p_disp, "__long_cb_dispatch".into()));
        // return 0
        self.emit_bytes(&[0x48, 0x31, 0xC0]); // xor rax, rax
        self.emit_bytes(&[0xC9, 0xC3]); // leave; ret

        // check_destroy: if msg == WM_DESTROY (2)
        let check_destroy = self.code.len();
        let jne_off = (check_destroy as i32) - (jne_cmd as i32 + 6);
        self.code[jne_cmd+2..jne_cmd+6].copy_from_slice(&jne_off.to_le_bytes());
        self.emit_bytes(&[0x83, 0x7D, 0xF0, 0x02]); // cmp dword [rbp-16], 2
        let jne_def = self.code.len();
        self.emit_bytes(&[0x75, 0x00]); // jne default (patch)
        // PostQuitMessage(0)
        self.emit_bytes(&[0x31, 0xC9]); // xor ecx, ecx
        self.emit_bytes(&[0xFF, 0x15]);
        let p_quit = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p_quit, kind: RelocKind::GotPcRel, symbol: "__iat_PostQuitMessage".into() });
        self.emit_bytes(&[0x48, 0x31, 0xC0]); // xor rax, rax
        self.emit_bytes(&[0xC9, 0xC3]);

        // default: DefWindowProcW(hwnd, msg, wparam, lparam)
        let default_pos = self.code.len();
        self.code[jne_def+1] = (default_pos - jne_def - 2) as u8;
        self.emit_bytes(&[0x48, 0x8B, 0x4D, 0xF8]); // mov rcx, hwnd
        self.emit_bytes(&[0x8B, 0x55, 0xF0]);         // mov edx, msg
        self.emit_bytes(&[0x4C, 0x8B, 0x45, 0xE8]); // mov r8, wparam
        self.emit_bytes(&[0x4C, 0x8B, 0x4D, 0xE0]); // mov r9, lparam
        self.emit_bytes(&[0xFF, 0x15]);
        let p_def = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p_def, kind: RelocKind::GotPcRel, symbol: "__iat_DefWindowProcW".into() });
        self.emit_bytes(&[0xC9, 0xC3]);
    }

    // ---- Window API builtins ----

    fn emit_builtin_create_window(&mut self) {
        // 创建窗口(标题: rcx, 宽: rdx, 高: r8) -> hwnd  (3 params, auto WndProc)
        self.emit_bytes(&[0x55, 0x48, 0x89, 0xE5]);
        self.emit_sub_rsp(256);
        // Save params (only 3 now)
        self.emit_bytes(&[0x48, 0x89, 0x4D, 0xF8]); // [rbp-8] = 标题
        self.emit_bytes(&[0x48, 0x89, 0x55, 0xF0]); // [rbp-16] = 宽
        self.emit_bytes(&[0x4C, 0x89, 0x45, 0xE8]); // [rbp-24] = 高
        // Load auto WndProc address into [rbp-32]
        self.emit_bytes(&[0x48, 0x8D, 0x05]); // lea rax, [rip+__long_auto_wndproc]
        let p_wndproc = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.call_patches.push((p_wndproc, "__long_auto_wndproc".into()));
        self.emit_bytes(&[0x48, 0x89, 0x45, 0xE0]); // [rbp-32] = auto_wndproc

        // GetModuleHandleA(0)
        self.emit_bytes(&[0x48, 0x31, 0xC9]); // xor rcx, rcx
        self.emit_bytes(&[0xFF, 0x15]); let p1 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p1, kind: RelocKind::GotPcRel, symbol: "__iat_GetModuleHandleA".into() });
        self.emit_bytes(&[0x48, 0x89, 0x45, 0xD8]); // [rbp-40] = hInstance

        // Convert class name to wide
        self.emit_bytes(&[0x48, 0x8D, 0x0D]); // lea rcx, [rip+class_name]
        let cls_off = self.data.len();
        self.data.extend_from_slice(b"LongWin\0");
        let p_cls = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p_cls, kind: RelocKind::Rel32, symbol: format!("__data_{}", cls_off) });
        self.emit_bytes(&[0xE8]); let p2 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.call_patches.push((p2, "__转宽字符".into()));
        self.emit_bytes(&[0x48, 0x89, 0x45, 0xD0]); // [rbp-48] = classNameW

        // Build WNDCLASSEXW at [rbp-208] (80 bytes)
        let wc_base: i32 = -208;
        // Zero it
        self.emit_bytes(&[0x48, 0x8D, 0xBD]); self.emit_i32(wc_base); // lea rdi, [rbp+wc_base]
        self.emit_bytes(&[0x48, 0xC7, 0xC1, 0x50, 0x00, 0x00, 0x00]); // mov rcx, 80
        self.emit_bytes(&[0x31, 0xC0]); // xor eax, eax
        self.emit_bytes(&[0xF3, 0xAA]); // rep stosb

        // Fill fields
        self.emit_bytes(&[0x48, 0x8D, 0x85]); self.emit_i32(wc_base); // lea rax, [rbp+wc_base]
        // cbSize = 80
        self.emit_bytes(&[0xC7, 0x00, 0x50, 0x00, 0x00, 0x00]); // mov dword [rax], 80
        // style = 3
        self.emit_bytes(&[0xC7, 0x40, 0x04, 0x03, 0x00, 0x00, 0x00]); // mov dword [rax+4], 3
        // lpfnWndProc = __long_auto_wndproc
        self.emit_bytes(&[0x48, 0x8B, 0x4D, 0xE0]); // mov rcx, [rbp-32] (auto wndproc addr)
        self.emit_bytes(&[0x48, 0x89, 0x48, 0x08]); // mov [rax+8], rcx
        // hInstance
        self.emit_bytes(&[0x48, 0x8B, 0x4D, 0xD8]); // mov rcx, hInstance
        self.emit_bytes(&[0x48, 0x89, 0x48, 0x18]); // mov [rax+24], rcx
        // hCursor = LoadCursorW(0, 32512)
        self.emit_bytes(&[0x48, 0x89, 0x45, 0xC8]); // save wc ptr to [rbp-56]
        self.emit_bytes(&[0x48, 0x31, 0xC9]); // xor rcx, rcx
        self.emit_bytes(&[0xBA, 0x00, 0x7F, 0x00, 0x00]); // mov edx, 32512
        self.emit_bytes(&[0xFF, 0x15]); let p3 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p3, kind: RelocKind::GotPcRel, symbol: "__iat_LoadCursorW".into() });
        self.emit_bytes(&[0x48, 0x8B, 0x4D, 0xC8]); // restore wc ptr
        self.emit_bytes(&[0x48, 0x89, 0x41, 0x28]); // mov [wc+40], cursor
        // hbrBackground = 16
        self.emit_bytes(&[0x48, 0xC7, 0x41, 0x30, 0x10, 0x00, 0x00, 0x00]); // [wc+48] = 16
        // lpszClassName
        self.emit_bytes(&[0x48, 0x8B, 0x45, 0xD0]); // mov rax, classNameW
        self.emit_bytes(&[0x48, 0x89, 0x41, 0x40]); // [wc+64] = classNameW

        // RegisterClassExW(&wc)
        self.emit_bytes(&[0x48, 0x89, 0xC9]); // mov rcx, wc (already in rcx=wc ptr from restore)
        self.emit_bytes(&[0x48, 0x8D, 0x8D]); self.emit_i32(wc_base); // lea rcx, [rbp+wc_base]
        self.emit_bytes(&[0xFF, 0x15]); let p4 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p4, kind: RelocKind::GotPcRel, symbol: "__iat_RegisterClassExW".into() });

        // Convert title to wide
        self.emit_bytes(&[0x48, 0x8B, 0x4D, 0xF8]); // mov rcx, title
        self.emit_bytes(&[0xE8]); let p5 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.call_patches.push((p5, "__转宽字符".into()));
        self.emit_bytes(&[0x48, 0x89, 0x45, 0xC0]); // [rbp-64] = titleW

        // CreateWindowExW(0, className, title, WS_OVERLAPPEDWINDOW, 100, 80, w, h, 0, 0, hInst, 0)
        self.emit_bytes(&[0x48, 0x31, 0xC9]); // rcx = 0 (exStyle)
        self.emit_bytes(&[0x48, 0x8B, 0x55, 0xD0]); // rdx = classNameW
        self.emit_bytes(&[0x4C, 0x8B, 0x45, 0xC0]); // r8 = titleW
        self.emit_bytes(&[0x49, 0xC7, 0xC1, 0x00, 0x00, 0xCF, 0x00]); // r9 = 0xCF0000 (WS_OVERLAPPEDWINDOW)
        // Stack args: x=100, y=80, w, h, parent=0, menu=0, hInst, extra=0
        self.emit_bytes(&[0x48, 0xC7, 0x44, 0x24, 0x20, 0x64, 0x00, 0x00, 0x00]); // [rsp+32] = 100
        self.emit_bytes(&[0x48, 0xC7, 0x44, 0x24, 0x28, 0x50, 0x00, 0x00, 0x00]); // [rsp+40] = 80
        self.emit_bytes(&[0x48, 0x8B, 0x45, 0xF0]); // rax = 宽
        self.emit_bytes(&[0x48, 0x89, 0x44, 0x24, 0x30]); // [rsp+48] = 宽
        self.emit_bytes(&[0x48, 0x8B, 0x45, 0xE8]); // rax = 高
        self.emit_bytes(&[0x48, 0x89, 0x44, 0x24, 0x38]); // [rsp+56] = 高
        self.emit_bytes(&[0x48, 0xC7, 0x44, 0x24, 0x40, 0x00, 0x00, 0x00, 0x00]); // [rsp+64] = 0
        self.emit_bytes(&[0x48, 0xC7, 0x44, 0x24, 0x48, 0x00, 0x00, 0x00, 0x00]); // [rsp+72] = 0
        self.emit_bytes(&[0x48, 0x8B, 0x45, 0xD8]); // rax = hInstance
        self.emit_bytes(&[0x48, 0x89, 0x44, 0x24, 0x50]); // [rsp+80] = hInstance
        self.emit_bytes(&[0x48, 0xC7, 0x44, 0x24, 0x58, 0x00, 0x00, 0x00, 0x00]); // [rsp+88] = 0
        self.emit_bytes(&[0xFF, 0x15]); let p6 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p6, kind: RelocKind::GotPcRel, symbol: "__iat_CreateWindowExW".into() });
        // rax = hwnd
        self.emit_bytes(&[0xC9, 0xC3]);
    }

    fn emit_builtin_add_button(&mut self) {
        // 按钮(hwnd: rcx, text: rdx, x: r8, y: r9, w: [rbp+48], h: [rbp+56]) -> control ID
        // Auto-assigns ID from __cb_next_id, returns the ID (not hwnd)
        self.emit_bytes(&[0x55, 0x48, 0x89, 0xE5]);
        self.emit_sub_rsp(192);
        self.emit_bytes(&[0x48, 0x89, 0x4D, 0xF8]); // [rbp-8] = parent
        self.emit_bytes(&[0x48, 0x89, 0x55, 0xF0]); // [rbp-16] = text
        self.emit_bytes(&[0x4C, 0x89, 0x45, 0xE8]); // [rbp-24] = x
        self.emit_bytes(&[0x4C, 0x89, 0x4D, 0xE0]); // [rbp-32] = y
        // Read stack params: w=[rbp+48], h=[rbp+56]
        self.emit_bytes(&[0x48, 0x8B, 0x45, 0x30]); self.emit_bytes(&[0x48, 0x89, 0x45, 0xD8]); // [rbp-40] = w
        self.emit_bytes(&[0x48, 0x8B, 0x45, 0x38]); self.emit_bytes(&[0x48, 0x89, 0x45, 0xD0]); // [rbp-48] = h

        // Read and increment __cb_next_id
        self.emit_bytes(&[0x48, 0x8D, 0x05]); // lea rax, [rip+__cb_next_id]
        let p_id = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p_id, kind: RelocKind::Rel32, symbol: format!("__data_{}", self.cb_next_id_off) });
        self.emit_bytes(&[0x48, 0x8B, 0x08]); // mov rcx, [rax] (current id)
        self.emit_bytes(&[0x48, 0x89, 0x4D, 0xC8]); // [rbp-56] = id
        self.emit_bytes(&[0x48, 0x8D, 0x49, 0x01]); // lea rcx, [rcx+1]
        self.emit_bytes(&[0x48, 0x89, 0x08]); // mov [rax], rcx (next_id++)

        // Convert "BUTTON" to wide
        self.emit_bytes(&[0x48, 0x8D, 0x0D]); // lea rcx, "BUTTON"
        let btn_off = self.data.len(); self.data.extend_from_slice(b"BUTTON\0");
        let pb = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: pb, kind: RelocKind::Rel32, symbol: format!("__data_{}", btn_off) });
        self.emit_bytes(&[0xE8]); let p1 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.call_patches.push((p1, "__转宽字符".into()));
        self.emit_bytes(&[0x48, 0x89, 0x45, 0xC0]); // [rbp-64] = btnClassW

        // Convert text to wide
        self.emit_bytes(&[0x48, 0x8B, 0x4D, 0xF0]); // rcx = text
        self.emit_bytes(&[0xE8]); let p2 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.call_patches.push((p2, "__转宽字符".into()));
        self.emit_bytes(&[0x48, 0x89, 0x45, 0xB8]); // [rbp-72] = textW

        // GetModuleHandleA(0)
        self.emit_bytes(&[0x48, 0x31, 0xC9]);
        self.emit_bytes(&[0xFF, 0x15]); let p3 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p3, kind: RelocKind::GotPcRel, symbol: "__iat_GetModuleHandleA".into() });
        self.emit_bytes(&[0x48, 0x89, 0x45, 0xB0]); // [rbp-80] = hInst

        // CreateWindowExW(0, BUTTON, text, WS_CHILD|WS_VISIBLE=0x50000000, x, y, w, h, parent, id, hInst, 0)
        self.emit_bytes(&[0x48, 0x31, 0xC9]); // rcx = 0
        self.emit_bytes(&[0x48, 0x8B, 0x55, 0xC0]); // rdx = btnClassW
        self.emit_bytes(&[0x4C, 0x8B, 0x45, 0xB8]); // r8 = textW
        self.emit_bytes(&[0x49, 0xC7, 0xC1, 0x00, 0x00, 0x00, 0x50]); // r9 = 0x50000000
        self.emit_bytes(&[0x48, 0x8B, 0x45, 0xE8]); self.emit_bytes(&[0x48, 0x89, 0x44, 0x24, 0x20]); // [rsp+32] = x
        self.emit_bytes(&[0x48, 0x8B, 0x45, 0xE0]); self.emit_bytes(&[0x48, 0x89, 0x44, 0x24, 0x28]); // [rsp+40] = y
        self.emit_bytes(&[0x48, 0x8B, 0x45, 0xD8]); self.emit_bytes(&[0x48, 0x89, 0x44, 0x24, 0x30]); // [rsp+48] = w
        self.emit_bytes(&[0x48, 0x8B, 0x45, 0xD0]); self.emit_bytes(&[0x48, 0x89, 0x44, 0x24, 0x38]); // [rsp+56] = h
        self.emit_bytes(&[0x48, 0x8B, 0x45, 0xF8]); self.emit_bytes(&[0x48, 0x89, 0x44, 0x24, 0x40]); // [rsp+64] = parent
        self.emit_bytes(&[0x48, 0x8B, 0x45, 0xC8]); self.emit_bytes(&[0x48, 0x89, 0x44, 0x24, 0x48]); // [rsp+72] = id
        self.emit_bytes(&[0x48, 0x8B, 0x45, 0xB0]); self.emit_bytes(&[0x48, 0x89, 0x44, 0x24, 0x50]); // [rsp+80] = hInst
        self.emit_bytes(&[0x48, 0xC7, 0x44, 0x24, 0x58, 0x00, 0x00, 0x00, 0x00]); // [rsp+88] = 0
        self.emit_bytes(&[0xFF, 0x15]); let p4 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p4, kind: RelocKind::GotPcRel, symbol: "__iat_CreateWindowExW".into() });
        // Return the control ID (not hwnd)
        self.emit_bytes(&[0x48, 0x8B, 0x45, 0xC8]); // mov rax, [rbp-56] = id
        self.emit_bytes(&[0xC9, 0xC3]);
    }

    fn emit_builtin_add_label(&mut self) {
        // 标签(hwnd: rcx, text: rdx, x: r8, y: r9, w: [rbp+48], h: [rbp+56]) -> lbl hwnd
        self.emit_bytes(&[0x55, 0x48, 0x89, 0xE5]);
        self.emit_sub_rsp(192);
        self.emit_bytes(&[0x48, 0x89, 0x4D, 0xF8]); // parent
        self.emit_bytes(&[0x48, 0x89, 0x55, 0xF0]); // text
        self.emit_bytes(&[0x4C, 0x89, 0x45, 0xE8]); // x
        self.emit_bytes(&[0x4C, 0x89, 0x4D, 0xE0]); // y
        self.emit_bytes(&[0x48, 0x8B, 0x45, 0x30]); self.emit_bytes(&[0x48, 0x89, 0x45, 0xD8]); // w
        self.emit_bytes(&[0x48, 0x8B, 0x45, 0x38]); self.emit_bytes(&[0x48, 0x89, 0x45, 0xD0]); // h

        let sta_off = self.data.len(); self.data.extend_from_slice(b"STATIC\0");
        self.emit_bytes(&[0x48, 0x8D, 0x0D]); let ps = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: ps, kind: RelocKind::Rel32, symbol: format!("__data_{}", sta_off) });
        self.emit_bytes(&[0xE8]); let p1 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.call_patches.push((p1, "__转宽字符".into()));
        self.emit_bytes(&[0x48, 0x89, 0x45, 0xC8]); // staticW

        self.emit_bytes(&[0x48, 0x8B, 0x4D, 0xF0]); // text
        self.emit_bytes(&[0xE8]); let p2 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.call_patches.push((p2, "__转宽字符".into()));
        self.emit_bytes(&[0x48, 0x89, 0x45, 0xC0]); // textW

        self.emit_bytes(&[0x48, 0x31, 0xC9]);
        self.emit_bytes(&[0xFF, 0x15]); let p3 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p3, kind: RelocKind::GotPcRel, symbol: "__iat_GetModuleHandleA".into() });
        self.emit_bytes(&[0x48, 0x89, 0x45, 0xB8]); // hInst

        self.emit_bytes(&[0x48, 0x31, 0xC9]); // 0
        self.emit_bytes(&[0x48, 0x8B, 0x55, 0xC8]); // staticW
        self.emit_bytes(&[0x4C, 0x8B, 0x45, 0xC0]); // textW
        self.emit_bytes(&[0x49, 0xC7, 0xC1, 0x00, 0x00, 0x00, 0x50]); // WS_CHILD|WS_VISIBLE
        self.emit_bytes(&[0x48, 0x8B, 0x45, 0xE8]); self.emit_bytes(&[0x48, 0x89, 0x44, 0x24, 0x20]); // x
        self.emit_bytes(&[0x48, 0x8B, 0x45, 0xE0]); self.emit_bytes(&[0x48, 0x89, 0x44, 0x24, 0x28]); // y
        self.emit_bytes(&[0x48, 0x8B, 0x45, 0xD8]); self.emit_bytes(&[0x48, 0x89, 0x44, 0x24, 0x30]); // w
        self.emit_bytes(&[0x48, 0x8B, 0x45, 0xD0]); self.emit_bytes(&[0x48, 0x89, 0x44, 0x24, 0x38]); // h
        self.emit_bytes(&[0x48, 0x8B, 0x45, 0xF8]); self.emit_bytes(&[0x48, 0x89, 0x44, 0x24, 0x40]); // parent
        self.emit_bytes(&[0x48, 0xC7, 0x44, 0x24, 0x48, 0x00, 0x00, 0x00, 0x00]); // 0
        self.emit_bytes(&[0x48, 0x8B, 0x45, 0xB8]); self.emit_bytes(&[0x48, 0x89, 0x44, 0x24, 0x50]); // hInst
        self.emit_bytes(&[0x48, 0xC7, 0x44, 0x24, 0x58, 0x00, 0x00, 0x00, 0x00]); // 0
        self.emit_bytes(&[0xFF, 0x15]); let p4 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p4, kind: RelocKind::GotPcRel, symbol: "__iat_CreateWindowExW".into() });
        self.emit_bytes(&[0xC9, 0xC3]);
    }

    fn emit_builtin_run_window(&mut self) {
        // 运行(hwnd: rcx)
        self.emit_bytes(&[0x55, 0x48, 0x89, 0xE5]);
        self.emit_sub_rsp(128);
        self.emit_bytes(&[0x48, 0x89, 0x4D, 0xF8]); // [rbp-8] = hwnd
        // ShowWindow(hwnd, SW_SHOW=1)
        // rcx already = hwnd, rdx = 1
        self.emit_bytes(&[0xBA, 0x01, 0x00, 0x00, 0x00]);
        self.emit_bytes(&[0xFF, 0x15]); let p1 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p1, kind: RelocKind::GotPcRel, symbol: "__iat_ShowWindow".into() });
        // UpdateWindow(hwnd)
        self.emit_bytes(&[0x48, 0x8B, 0x4D, 0xF8]);
        self.emit_bytes(&[0xFF, 0x15]); let p2 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p2, kind: RelocKind::GotPcRel, symbol: "__iat_UpdateWindow".into() });
        // Message loop
        // Allocate MSG (48 bytes) at [rbp-96]
        let msg_base: i32 = -96;
        let loop_start = self.code.len();
        // GetMessageW(&msg, 0, 0, 0)
        self.emit_bytes(&[0x48, 0x8D, 0x8D]); self.emit_i32(msg_base); // lea rcx, [rbp+msg_base]
        self.emit_bytes(&[0x48, 0x31, 0xD2]); // xor rdx, rdx
        self.emit_bytes(&[0x4D, 0x31, 0xC0]); // xor r8, r8
        self.emit_bytes(&[0x4D, 0x31, 0xC9]); // xor r9, r9
        self.emit_bytes(&[0xFF, 0x15]); let p3 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p3, kind: RelocKind::GotPcRel, symbol: "__iat_GetMessageW".into() });
        self.emit_bytes(&[0x85, 0xC0]); // test eax, eax
        self.emit_bytes(&[0x74]); let exit_patch = self.code.len(); self.emit_bytes(&[0x00]); // je exit (patch)
        // TranslateMessage(&msg)
        self.emit_bytes(&[0x48, 0x8D, 0x8D]); self.emit_i32(msg_base);
        self.emit_bytes(&[0xFF, 0x15]); let p4 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p4, kind: RelocKind::GotPcRel, symbol: "__iat_TranslateMessage".into() });
        // DispatchMessageW(&msg)
        self.emit_bytes(&[0x48, 0x8D, 0x8D]); self.emit_i32(msg_base);
        self.emit_bytes(&[0xFF, 0x15]); let p5 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p5, kind: RelocKind::GotPcRel, symbol: "__iat_DispatchMessageW".into() });
        // jmp loop
        let back = loop_start as i32 - (self.code.len() as i32 + 2);
        self.emit_bytes(&[0xEB, back as u8]);
        // exit:
        let exit_pos = self.code.len();
        self.code[exit_patch] = (exit_pos - exit_patch - 1) as u8;
        self.emit_bytes(&[0xC9, 0xC3]);
    }

    fn emit_builtin_quit_window(&mut self) {
        // 退出窗口()
        self.emit_bytes(&[0x48, 0x31, 0xC9]); // xor rcx, rcx
        self.emit_bytes(&[0xFF, 0x15]); let p1 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p1, kind: RelocKind::GotPcRel, symbol: "__iat_PostQuitMessage".into() });
        self.emit_bytes(&[0xC3]);
    }

    fn emit_builtin_beep(&mut self) {
        // 蜂鸣(freq: rcx, duration: rdx)
        self.emit_bytes(&[0x55, 0x48, 0x89, 0xE5]);
        self.emit_sub_rsp(32);
        self.emit_bytes(&[0xFF, 0x15]); let p1 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p1, kind: RelocKind::GotPcRel, symbol: "__iat_Beep".into() });
        self.emit_bytes(&[0xC9, 0xC3]);
    }

    // ---- Async task management builtins ----

    fn emit_builtin_async_init(&mut self) {
        // __long_async_init(): allocate handle array (64 * 8 = 512 bytes), reset count
        self.emit_bytes(&[0x55, 0x48, 0x89, 0xE5]);
        self.emit_sub_rsp(48);
        // HeapAlloc(GetProcessHeap(), HEAP_ZERO_MEMORY, 512)
        self.emit_bytes(&[0xFF, 0x15]);
        let p1 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p1, kind: RelocKind::GotPcRel, symbol: "__iat_GetProcessHeap".into() });
        self.emit_bytes(&[0x48, 0x89, 0xC1]); // mov rcx, rax
        self.emit_bytes(&[0xBA, 0x08, 0x00, 0x00, 0x00]); // mov edx, 8 (HEAP_ZERO_MEMORY)
        self.emit_bytes(&[0x49, 0xC7, 0xC0, 0x00, 0x02, 0x00, 0x00]); // mov r8, 512
        self.emit_bytes(&[0xFF, 0x15]);
        let p2 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p2, kind: RelocKind::GotPcRel, symbol: "__iat_HeapAlloc".into() });
        // Store handle array pointer
        self.emit_bytes(&[0x48, 0x8D, 0x0D]);
        let p3 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p3, kind: RelocKind::Rel32, symbol: format!("__data_{}", self.async_handles_off) });
        self.emit_bytes(&[0x48, 0x89, 0x01]); // mov [rcx], rax
        // Reset count to 0
        self.emit_bytes(&[0x48, 0x8D, 0x0D]);
        let p4 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p4, kind: RelocKind::Rel32, symbol: format!("__data_{}", self.async_count_off) });
        self.emit_bytes(&[0x48, 0xC7, 0x01, 0x00, 0x00, 0x00, 0x00]); // mov qword [rcx], 0
        self.emit_bytes(&[0xC9, 0xC3]);
    }

    fn emit_builtin_async_spawn(&mut self) {
        // 异步执行(func_ptr: rcx): CreateThread(NULL,0,func,NULL,0,NULL) + store handle
        self.emit_bytes(&[0x55, 0x48, 0x89, 0xE5]);
        self.emit_sub_rsp(80);
        self.emit_bytes(&[0x48, 0x89, 0x4D, 0xF8]); // [rbp-8] = func_ptr
        // CreateThread(NULL, 0, func, NULL, 0, NULL)
        self.emit_bytes(&[0x49, 0x89, 0xC8]); // mov r8, rcx (func as start routine)
        self.emit_bytes(&[0x48, 0x31, 0xC9]); // xor rcx, rcx (lpSecurity = NULL)
        self.emit_bytes(&[0x48, 0x31, 0xD2]); // xor rdx, rdx (stack = 0)
        self.emit_bytes(&[0x4D, 0x31, 0xC9]); // xor r9, r9 (param = NULL)
        self.emit_bytes(&[0x48, 0xC7, 0x44, 0x24, 0x20, 0x00, 0x00, 0x00, 0x00]); // [rsp+32] = 0 (flags)
        self.emit_bytes(&[0x48, 0xC7, 0x44, 0x24, 0x28, 0x00, 0x00, 0x00, 0x00]); // [rsp+40] = NULL (threadId)
        self.emit_bytes(&[0xFF, 0x15]);
        let p1 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p1, kind: RelocKind::GotPcRel, symbol: "__iat_CreateThread".into() });
        self.emit_bytes(&[0x48, 0x89, 0x45, 0xF0]); // [rbp-16] = thread handle
        // Store handle: handles[count] = handle; count++
        self.emit_bytes(&[0x48, 0x8D, 0x0D]); // lea rcx, [rip+__async_count]
        let p2 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p2, kind: RelocKind::Rel32, symbol: format!("__data_{}", self.async_count_off) });
        self.emit_bytes(&[0x48, 0x8B, 0x11]); // mov rdx, [rcx] (count)
        self.emit_bytes(&[0x48, 0x8D, 0x05]); // lea rax, [rip+__async_handles]
        let p3 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p3, kind: RelocKind::Rel32, symbol: format!("__data_{}", self.async_handles_off) });
        self.emit_bytes(&[0x48, 0x8B, 0x00]); // mov rax, [rax] (handles array base)
        // handles[count*8] = thread_handle
        self.emit_bytes(&[0x48, 0x8B, 0x75, 0xF0]); // mov rsi, [rbp-16] (handle)
        self.emit_bytes(&[0x48, 0x89, 0x34, 0xD0]); // mov [rax+rdx*8], rsi
        // count++
        self.emit_bytes(&[0x48, 0xFF, 0xC2]); // inc rdx
        self.emit_bytes(&[0x48, 0x89, 0x11]); // mov [rcx], rdx
        self.emit_bytes(&[0xC9, 0xC3]);
    }

    fn emit_builtin_async_wait_all(&mut self) {
        // 等待全部(): WaitForMultipleObjects(count, handles, TRUE, INFINITE)
        self.emit_bytes(&[0x55, 0x48, 0x89, 0xE5]);
        self.emit_sub_rsp(64);
        // Load count
        self.emit_bytes(&[0x48, 0x8D, 0x05]); // lea rax, [rip+__async_count]
        let p1 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p1, kind: RelocKind::Rel32, symbol: format!("__data_{}", self.async_count_off) });
        self.emit_bytes(&[0x48, 0x8B, 0x08]); // mov rcx, [rax] (count)
        self.emit_bytes(&[0x48, 0x89, 0x4D, 0xF8]); // [rbp-8] = count
        // If count == 0, skip
        self.emit_bytes(&[0x48, 0x85, 0xC9]); // test rcx, rcx
        let jz_patch = self.code.len();
        self.emit_bytes(&[0x74, 0x00]); // jz done (patch)
        // Load handles array ptr
        self.emit_bytes(&[0x48, 0x8D, 0x05]); // lea rax, [rip+__async_handles]
        let p2 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p2, kind: RelocKind::Rel32, symbol: format!("__data_{}", self.async_handles_off) });
        self.emit_bytes(&[0x48, 0x8B, 0x10]); // mov rdx, [rax] (handles array)
        // WaitForMultipleObjects(count=rcx, handles=rdx, bWaitAll=TRUE, timeout=INFINITE)
        // rcx = count (already set), rdx = handles (already set)
        self.emit_bytes(&[0x41, 0xB8, 0x01, 0x00, 0x00, 0x00]); // mov r8d, 1 (bWaitAll=TRUE)
        self.emit_bytes(&[0x49, 0xC7, 0xC1, 0xFF, 0xFF, 0xFF, 0xFF]); // mov r9, -1 (INFINITE)
        self.emit_bytes(&[0xFF, 0x15]);
        let p3 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p3, kind: RelocKind::GotPcRel, symbol: "__iat_WaitForMultipleObjects".into() });
        // Reset count to 0
        self.emit_bytes(&[0x48, 0x8D, 0x0D]);
        let p4 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p4, kind: RelocKind::Rel32, symbol: format!("__data_{}", self.async_count_off) });
        self.emit_bytes(&[0x48, 0xC7, 0x01, 0x00, 0x00, 0x00, 0x00]); // mov qword [rcx], 0
        // done:
        let done_pos = self.code.len();
        self.code[jz_patch + 1] = (done_pos - jz_patch - 2) as u8;
        self.emit_bytes(&[0xC9, 0xC3]);
    }

    fn emit_builtin_utf8_to_wide(&mut self) {
        // __转宽字符(utf8_str: rcx) -> ptr to wchar_t buffer (heap allocated)
        // Calls MultiByteToWideChar twice: first to get length, then to convert
        self.emit_bytes(&[0x55, 0x48, 0x89, 0xE5]);
        self.emit_sub_rsp(128);
        self.emit_bytes(&[0x48, 0x89, 0x4D, 0xF8]); // save utf8 ptr to [rbp-8]

        // First call: get required buffer size
        // MultiByteToWideChar(65001, 0, src, -1, NULL, 0)
        self.emit_bytes(&[0xB9, 0xE9, 0xFD, 0x00, 0x00]); // mov ecx, 65001 (CP_UTF8)
        self.emit_bytes(&[0x31, 0xD2]); // xor edx, edx (flags=0)
        self.emit_bytes(&[0x4C, 0x8B, 0x45, 0xF8]); // mov r8, [rbp-8] (src)
        self.emit_bytes(&[0x49, 0xC7, 0xC1, 0xFF, 0xFF, 0xFF, 0xFF]); // mov r9, -1
        self.emit_bytes(&[0x48, 0xC7, 0x44, 0x24, 0x20, 0x00, 0x00, 0x00, 0x00]); // [rsp+32]=NULL
        self.emit_bytes(&[0x48, 0xC7, 0x44, 0x24, 0x28, 0x00, 0x00, 0x00, 0x00]); // [rsp+40]=0
        self.emit_bytes(&[0xFF, 0x15]);
        let p1 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p1, kind: RelocKind::GotPcRel, symbol: "__iat_MultiByteToWideChar".into() });
        self.emit_bytes(&[0x89, 0x45, 0xF0]); // save wchar count to [rbp-16]

        // Allocate buffer: wchar_count * 2 bytes
        self.emit_bytes(&[0x8B, 0x4D, 0xF0]); // mov ecx, [rbp-16]
        self.emit_bytes(&[0x48, 0x01, 0xC9]); // add rcx, rcx (count * 2)
        self.emit_bytes(&[0xE8]);
        let p2 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.call_patches.push((p2, "__long_heap_alloc".into()));
        self.emit_bytes(&[0x48, 0x89, 0x45, 0xE8]); // save wbuf to [rbp-24]

        // Second call: actual conversion
        // MultiByteToWideChar(65001, 0, src, -1, wbuf, count)
        self.emit_bytes(&[0xB9, 0xE9, 0xFD, 0x00, 0x00]); // mov ecx, 65001
        self.emit_bytes(&[0x31, 0xD2]); // xor edx, edx
        self.emit_bytes(&[0x4C, 0x8B, 0x45, 0xF8]); // mov r8, [rbp-8]
        self.emit_bytes(&[0x49, 0xC7, 0xC1, 0xFF, 0xFF, 0xFF, 0xFF]); // mov r9, -1
        self.emit_bytes(&[0x48, 0x8B, 0x45, 0xE8]); // mov rax, wbuf
        self.emit_bytes(&[0x48, 0x89, 0x44, 0x24, 0x20]); // [rsp+32]=wbuf
        self.emit_bytes(&[0x8B, 0x45, 0xF0]); // mov eax, count
        self.emit_bytes(&[0x89, 0x44, 0x24, 0x28]); // [rsp+40]=count
        self.emit_bytes(&[0xFF, 0x15]);
        let p3 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p3, kind: RelocKind::GotPcRel, symbol: "__iat_MultiByteToWideChar".into() });

        // Return wbuf pointer
        self.emit_bytes(&[0x48, 0x8B, 0x45, 0xE8]); // mov rax, wbuf
        self.emit_bytes(&[0xC9, 0xC3]);
    }

    fn emit_builtin_write_ptr(&mut self) {
        // __写入指针(ptr: rcx, offset: rdx, value: r8) — writes 8 bytes
        self.emit_bytes(&[0x48, 0x01, 0xD1]); // add rcx, rdx
        self.emit_bytes(&[0x4C, 0x89, 0x01]); // mov [rcx], r8
        self.emit_bytes(&[0xC3]);
    }

    fn emit_builtin_read_ptr(&mut self) {
        // __读取指针(ptr: rcx, offset: rdx) -> value: rax — reads 8 bytes
        self.emit_bytes(&[0x48, 0x01, 0xD1]); // add rcx, rdx
        self.emit_bytes(&[0x48, 0x8B, 0x01]); // mov rax, [rcx]
        self.emit_bytes(&[0xC3]);
    }

    fn emit_builtin_write32(&mut self) {
        // __写入32位(ptr: rcx, offset: rdx, value: r8) — writes 4 bytes
        self.emit_bytes(&[0x48, 0x01, 0xD1]); // add rcx, rdx
        self.emit_bytes(&[0x44, 0x89, 0x01]); // mov [rcx], r8d
        self.emit_bytes(&[0xC3]);
    }

    fn emit_builtin_read32(&mut self) {
        // __读取32位(ptr: rcx, offset: rdx) -> value: rax — reads 4 bytes
        self.emit_bytes(&[0x48, 0x01, 0xD1]); // add rcx, rdx
        self.emit_bytes(&[0x8B, 0x01]); // mov eax, [rcx]
        self.emit_bytes(&[0xC3]);
    }

    fn emit_builtin_write16(&mut self) {
        // __写入16位(ptr: rcx, offset: rdx, value: r8) — writes 2 bytes
        self.emit_bytes(&[0x48, 0x01, 0xD1]); // add rcx, rdx
        self.emit_bytes(&[0x66, 0x44, 0x89, 0x01]); // mov word [rcx], r8w
        self.emit_bytes(&[0xC3]);
    }

    fn emit_builtin_read16(&mut self) {
        // __读取16位(ptr: rcx, offset: rdx) -> value: rax — reads 2 bytes
        self.emit_bytes(&[0x48, 0x01, 0xD1]); // add rcx, rdx
        self.emit_bytes(&[0x0F, 0xB7, 0x01]); // movzx eax, word [rcx]
        self.emit_bytes(&[0xC3]);
    }

    fn emit_builtin_strtoi(&mut self) {
        // __long_strtoi(s: rcx) -> i64 in rax
        // Full Win64 ABI compliant: proper stack frame
        self.emit_bytes(&[0x55]); // push rbp
        self.emit_bytes(&[0x48, 0x89, 0xE5]); // mov rbp, rsp
        self.emit_sub_rsp(48); // sub rsp, 48 (align + locals)
        // Save string pointer to [rbp-8]
        self.emit_bytes(&[0x48, 0x89, 0x4D, 0xF8]); // mov [rbp-8], rcx
        // result in [rbp-16], sign in [rbp-24]
        self.emit_bytes(&[0x48, 0xC7, 0x45, 0xF0, 0x00, 0x00, 0x00, 0x00]); // mov qword [rbp-16], 0 (result)
        self.emit_bytes(&[0x48, 0xC7, 0x45, 0xE8, 0x00, 0x00, 0x00, 0x00]); // mov qword [rbp-24], 0 (sign)
        // Check for minus sign: if byte [rcx] == '-'
        self.emit_bytes(&[0x48, 0x8B, 0x4D, 0xF8]); // mov rcx, [rbp-8]
        self.emit_bytes(&[0x80, 0x39, 0x2D]); // cmp byte [rcx], '-'
        self.emit_bytes(&[0x75, 0x0E]); // jne skip_neg (14 bytes to skip)
        self.emit_bytes(&[0x48, 0xC7, 0x45, 0xE8, 0x01, 0x00, 0x00, 0x00]); // mov qword [rbp-24], 1
        self.emit_bytes(&[0x48, 0xFF, 0xC1]); // inc rcx
        self.emit_bytes(&[0x48, 0x89, 0x4D, 0xF8]); // mov [rbp-8], rcx
        // skip_neg: loop
        let loop_top = self.code.len();
        self.emit_bytes(&[0x48, 0x8B, 0x4D, 0xF8]); // mov rcx, [rbp-8]
        self.emit_bytes(&[0x0F, 0xB6, 0x01]); // movzx eax, byte [rcx]
        self.emit_bytes(&[0x84, 0xC0]); // test al, al
        let je_patch = self.code.len();
        self.emit_bytes(&[0x74, 0x00]); // je done (patch offset later)
        // digit = al - '0'; result = result * 10 + digit
        self.emit_bytes(&[0x2C, 0x30]); // sub al, '0'
        self.emit_bytes(&[0x0F, 0xB6, 0xC0]); // movzx eax, al
        self.emit_bytes(&[0x48, 0x89, 0xC2]); // mov rdx, rax (save digit)
        self.emit_bytes(&[0x48, 0x8B, 0x45, 0xF0]); // mov rax, [rbp-16] (result)
        self.emit_bytes(&[0x48, 0x6B, 0xC0, 0x0A]); // imul rax, rax, 10
        self.emit_bytes(&[0x48, 0x01, 0xD0]); // add rax, rdx
        self.emit_bytes(&[0x48, 0x89, 0x45, 0xF0]); // mov [rbp-16], rax (result)
        self.emit_bytes(&[0x48, 0xFF, 0x45, 0xF8]); // inc qword [rbp-8] (ptr++)
        let back = loop_top as i32 - (self.code.len() as i32 + 2);
        self.emit_bytes(&[0xEB, back as u8]); // jmp loop_top
        // done: patch je offset
        let done_pos = self.code.len();
        self.code[je_patch + 1] = (done_pos - je_patch - 2) as u8;
        // load result
        self.emit_bytes(&[0x48, 0x8B, 0x45, 0xF0]); // mov rax, [rbp-16]
        // negate if sign
        self.emit_bytes(&[0x48, 0x83, 0x7D, 0xE8, 0x00]); // cmp qword [rbp-24], 0
        self.emit_bytes(&[0x74, 0x03]); // jz skip_neg2
        self.emit_bytes(&[0x48, 0xF7, 0xD8]); // neg rax
        // skip_neg2:
        self.emit_bytes(&[0xC9]); // leave
        self.emit_bytes(&[0xC3]); // ret
    }

    fn emit_builtin_str_char_at(&mut self) {
        // __long_str_char_at(s: rcx, idx: rdx) -> byte as i64
        self.emit_bytes(&[0x48, 0x0F, 0xB6, 0x04, 0x11]); // movzx rax, byte [rcx+rdx]
        self.emit_bytes(&[0xC3]); // ret
    }

    fn emit_builtin_substr(&mut self) {
        // __子串(str: rcx, start: rdx, end: r8) -> new heap string
        // Copies bytes [start, end) from str to a new heap-allocated string
        self.emit_bytes(&[0x55, 0x48, 0x89, 0xE5]);
        self.emit_sub_rsp(64);
        self.emit_bytes(&[0x48, 0x89, 0x4D, 0xF8]); // [rbp-8] = str
        self.emit_bytes(&[0x48, 0x89, 0x55, 0xF0]); // [rbp-16] = start
        self.emit_bytes(&[0x4C, 0x89, 0x45, 0xE8]); // [rbp-24] = end
        // len = end - start
        self.emit_bytes(&[0x4C, 0x89, 0xC0]); // mov rax, r8
        self.emit_bytes(&[0x48, 0x29, 0xD0]); // sub rax, rdx (len = end - start)
        self.emit_bytes(&[0x48, 0x89, 0x45, 0xE0]); // [rbp-32] = len
        // Alloc: __long_heap_alloc(len + 1)
        self.emit_bytes(&[0x48, 0x8D, 0x48, 0x01]); // lea rcx, [rax+1]
        self.emit_bytes(&[0xE8]);
        let p1 = self.code.len(); self.emit_bytes(&[0, 0, 0, 0]);
        self.call_patches.push((p1, "__long_heap_alloc".into()));
        self.emit_bytes(&[0x48, 0x89, 0x45, 0xD8]); // [rbp-40] = dest
        // Copy loop: memcpy(dest, str+start, len)
        self.emit_bytes(&[0x48, 0x8B, 0x4D, 0xF8]); // rcx = str
        self.emit_bytes(&[0x48, 0x03, 0x4D, 0xF0]); // rcx += start (src = str+start)
        self.emit_bytes(&[0x48, 0x8B, 0x55, 0xD8]); // rdx = dest
        self.emit_bytes(&[0x4C, 0x8B, 0x45, 0xE0]); // r8 = len
        self.emit_bytes(&[0x4D, 0x31, 0xC9]); // xor r9, r9 (i = 0)
        let loop_top = self.code.len();
        self.emit_bytes(&[0x4D, 0x39, 0xC1]); // cmp r9, r8
        let jge_patch = self.code.len();
        self.emit_bytes(&[0x7D, 0x00]); // jge done (patch)
        self.emit_bytes(&[0x42, 0x0F, 0xB6, 0x04, 0x09]); // movzx eax, byte [rcx+r9]
        self.emit_bytes(&[0x42, 0x88, 0x04, 0x0A]); // mov byte [rdx+r9], al
        self.emit_bytes(&[0x49, 0xFF, 0xC1]); // inc r9
        let back = loop_top as i32 - (self.code.len() as i32 + 2);
        self.emit_bytes(&[0xEB, back as u8]); // jmp loop
        // done:
        let done_pos = self.code.len();
        self.code[jge_patch + 1] = (done_pos - jge_patch - 2) as u8;
        // Null-terminate
        self.emit_bytes(&[0x48, 0x8B, 0x45, 0xD8]); // rax = dest
        self.emit_bytes(&[0x48, 0x8B, 0x4D, 0xE0]); // rcx = len
        self.emit_bytes(&[0xC6, 0x04, 0x08, 0x00]); // mov byte [rax+rcx], 0
        // Return dest
        self.emit_bytes(&[0x48, 0x8B, 0x45, 0xD8]); // rax = dest
        self.emit_bytes(&[0xC9, 0xC3]);
    }

    fn emit_builtin_msgbox(&mut self) {
        self.emit_bytes(&[0x55]);
        self.emit_bytes(&[0x48, 0x89, 0xE5]);
        self.emit_sub_rsp(1088);
        self.emit_bytes(&[0x48, 0x89, 0x4D, 0xF8]);
        self.emit_bytes(&[0x48, 0x89, 0x55, 0xF0]);

        self.emit_bytes(&[0xB9, 0xE9, 0xFD, 0x00, 0x00]);
        self.emit_bytes(&[0x31, 0xD2]);
        self.emit_bytes(&[0x4C, 0x8B, 0x45, 0xF8]);
        self.emit_bytes(&[0x49, 0xC7, 0xC1, 0xFF, 0xFF, 0xFF, 0xFF]);
        self.emit_bytes(&[0x48, 0x8D, 0x85]); self.emit_i32(-528);
        self.emit_bytes(&[0x48, 0x89, 0x44, 0x24, 0x20]);
        self.emit_bytes(&[0x48, 0xC7, 0x44, 0x24, 0x28, 0x00, 0x01, 0x00, 0x00]);
        self.emit_bytes(&[0xFF, 0x15]);
        let p1 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p1, kind: RelocKind::GotPcRel, symbol: "__iat_MultiByteToWideChar".into() });

        self.emit_bytes(&[0xB9, 0xE9, 0xFD, 0x00, 0x00]);
        self.emit_bytes(&[0x31, 0xD2]);
        self.emit_bytes(&[0x4C, 0x8B, 0x45, 0xF0]);
        self.emit_bytes(&[0x49, 0xC7, 0xC1, 0xFF, 0xFF, 0xFF, 0xFF]);
        self.emit_bytes(&[0x48, 0x8D, 0x85]); self.emit_i32(-1040);
        self.emit_bytes(&[0x48, 0x89, 0x44, 0x24, 0x20]);
        self.emit_bytes(&[0x48, 0xC7, 0x44, 0x24, 0x28, 0x00, 0x01, 0x00, 0x00]);
        self.emit_bytes(&[0xFF, 0x15]);
        let p2 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p2, kind: RelocKind::GotPcRel, symbol: "__iat_MultiByteToWideChar".into() });

        self.emit_bytes(&[0x31, 0xC9]);
        self.emit_bytes(&[0x48, 0x8D, 0x95]); self.emit_i32(-528);
        self.emit_bytes(&[0x4C, 0x8D, 0x85]); self.emit_i32(-1040);
        self.emit_bytes(&[0x45, 0x31, 0xC9]);
        self.emit_bytes(&[0xFF, 0x15]);
        let p3 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p3, kind: RelocKind::GotPcRel, symbol: "__iat_MessageBoxW".into() });

        self.emit_bytes(&[0xC9, 0xC3]);
    }

    fn emit_builtin_itoa(&mut self) {
        let buf_off = self.data.len();
        self.data.extend_from_slice(&[0u8; 24]);
        let fmt_off = self.data.len();
        self.data.extend_from_slice(b"%lld\0");

        self.emit_bytes(&[0x55]);
        self.emit_bytes(&[0x48, 0x89, 0xE5]);
        self.emit_sub_rsp(64);
        self.emit_bytes(&[0x48, 0x89, 0x4D, 0xF8]);

        self.emit_bytes(&[0x48, 0x8D, 0x0D]);
        let p_buf = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p_buf, kind: RelocKind::Rel32, symbol: format!("__data_{}", buf_off) });

        self.emit_bytes(&[0xBA, 0x18, 0x00, 0x00, 0x00]);

        self.emit_bytes(&[0x4C, 0x8D, 0x05]);
        let p_fmt = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p_fmt, kind: RelocKind::Rel32, symbol: format!("__data_{}", fmt_off) });

        self.emit_bytes(&[0x4C, 0x8B, 0x4D, 0xF8]);

        self.emit_bytes(&[0xFF, 0x15]);
        let p_call = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p_call, kind: RelocKind::GotPcRel, symbol: "__iat__snprintf".into() });

        self.emit_bytes(&[0x48, 0x8D, 0x05]);
        let p_ret = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p_ret, kind: RelocKind::Rel32, symbol: format!("__data_{}", buf_off) });

        self.emit_bytes(&[0xC9, 0xC3]);
    }

    fn emit_builtin_print(&mut self) {
        self.emit_bytes(&[0x55]);
        self.emit_bytes(&[0x48, 0x89, 0xE5]);
        self.emit_bytes(&[0x48, 0x81, 0xEC]); self.emit_i32(640);

        self.emit_bytes(&[0x48, 0x89, 0x4D, 0xF8]);
        self.emit_bytes(&[0x48, 0x89, 0x55, 0xF0]);

        self.emit_bytes(&[0xB9]); self.emit_bytes(&(-11i32 as u32).to_le_bytes());
        self.emit_bytes(&[0xFF, 0x15]);
        let ph = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: ph, kind: RelocKind::GotPcRel, symbol: "__iat_GetStdHandle".into() });
        self.emit_bytes(&[0x48, 0x89, 0x45, 0xE0]);

        self.emit_bytes(&[0xB9, 0xE9, 0xFD, 0x00, 0x00]);
        self.emit_bytes(&[0x31, 0xD2]);
        self.emit_bytes(&[0x4C, 0x8B, 0x45, 0xF8]);
        self.emit_bytes(&[0x44, 0x8B, 0x4D, 0xF0]);
        self.emit_bytes(&[0x48, 0x8D, 0x85]); self.emit_i32(-552);
        self.emit_bytes(&[0x48, 0x89, 0x44, 0x24, 0x20]);
        self.emit_bytes(&[0x48, 0xC7, 0x44, 0x24, 0x28]); self.emit_i32(256);
        self.emit_bytes(&[0xFF, 0x15]);
        let p1 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p1, kind: RelocKind::GotPcRel, symbol: "__iat_MultiByteToWideChar".into() });
        self.emit_bytes(&[0x89, 0x45, 0xE8]);

        self.emit_bytes(&[0x48, 0x8B, 0x4D, 0xE0]);
        self.emit_bytes(&[0x48, 0x8D, 0x95]); self.emit_i32(-552);
        self.emit_bytes(&[0x44, 0x8B, 0x45, 0xE8]);
        self.emit_bytes(&[0x4C, 0x8D, 0x4D, 0xD8]);
        self.emit_bytes(&[0x48, 0xC7, 0x44, 0x24, 0x20, 0x00, 0x00, 0x00, 0x00]);
        self.emit_bytes(&[0xFF, 0x15]);
        let p2 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p2, kind: RelocKind::GotPcRel, symbol: "__iat_WriteConsoleW".into() });

        self.emit_bytes(&[0x85, 0xC0]);
        self.emit_bytes(&[0x75, 0x00]);
        let jnz_patch = self.code.len() - 1;

        self.emit_bytes(&[0x48, 0x8B, 0x4D, 0xE0]);
        self.emit_bytes(&[0x48, 0x8B, 0x55, 0xF8]);
        self.emit_bytes(&[0x44, 0x8B, 0x45, 0xF0]);
        self.emit_bytes(&[0x4C, 0x8D, 0x4D, 0xD8]);
        self.emit_bytes(&[0x48, 0xC7, 0x44, 0x24, 0x20, 0x00, 0x00, 0x00, 0x00]);
        self.emit_bytes(&[0xFF, 0x15]);
        let p3 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p3, kind: RelocKind::GotPcRel, symbol: "__iat_WriteFile".into() });

        let skip_target = self.code.len();
        let fallback_size = (skip_target - jnz_patch - 1) as u8;
        self.code[jnz_patch] = fallback_size;

        self.emit_bytes(&[0xC9, 0xC3]);
    }

    fn emit_builtin_println(&mut self) {
        self.emit_bytes(&[0x55]);
        self.emit_bytes(&[0x48, 0x89, 0xE5]);
        self.emit_sub_rsp(64);
        self.emit_bytes(&[0x48, 0x89, 0x4D, 0xF0]);

        self.emit_bytes(&[0x48, 0x89, 0xCF]);
        self.emit_bytes(&[0x31, 0xC9]);
        let loop_pos = self.code.len();
        self.emit_bytes(&[0x80, 0x3C, 0x0F, 0x00]);
        self.emit_bytes(&[0x74, 0x04]);
        self.emit_bytes(&[0x48, 0xFF, 0xC1]);
        let back = loop_pos as i32 - (self.code.len() as i32 + 2);
        self.emit_bytes(&[0xEB, back as u8]);

        self.emit_bytes(&[0x48, 0x89, 0xCA]);
        self.emit_bytes(&[0x48, 0x8B, 0x4D, 0xF0]);
        self.emit_bytes(&[0xE8]);
        let p1 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.call_patches.push((p1, "__long_print".into()));

        self.emit_bytes(&[0x48, 0x8D, 0x0D]);
        let p2 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p2, kind: RelocKind::Rel32, symbol: format!("__data_{}", self.newline_offset) });
        let nl_len: u8 = if self.is_windows() { 2 } else { 1 };
        self.emit_bytes(&[0xBA, nl_len, 0x00, 0x00, 0x00]);
        self.emit_bytes(&[0xE8]);
        let p3 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.call_patches.push((p3, "__long_print".into()));

        self.emit_bytes(&[0xC9, 0xC3]);
    }

    fn emit_builtin_print_raw(&mut self) {
        self.emit_bytes(&[0x55]);
        self.emit_bytes(&[0x48, 0x89, 0xE5]);
        self.emit_sub_rsp(64);
        self.emit_bytes(&[0x48, 0x89, 0x4D, 0xF0]);

        self.emit_bytes(&[0x48, 0x89, 0xCF]);
        self.emit_bytes(&[0x31, 0xC9]);
        let lp = self.code.len();
        self.emit_bytes(&[0x80, 0x3C, 0x0F, 0x00]);
        self.emit_bytes(&[0x74, 0x04]);
        self.emit_bytes(&[0x48, 0xFF, 0xC1]);
        let back = lp as i32 - (self.code.len() as i32 + 2);
        self.emit_bytes(&[0xEB, back as u8]);

        self.emit_bytes(&[0x48, 0x89, 0xCA]);
        self.emit_bytes(&[0x48, 0x8B, 0x4D, 0xF0]);
        self.emit_bytes(&[0xE8]);
        let p1 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.call_patches.push((p1, "__long_print".into()));

        self.emit_bytes(&[0xC9, 0xC3]);
    }

    fn emit_builtin_print_linux(&mut self) {
        self.emit_bytes(&[0x55]);
        self.emit_bytes(&[0x48, 0x89, 0xE5]);
        self.emit_sub_rsp(32);
        self.emit_bytes(&[0x48, 0x89, 0xCE]);
        self.emit_bytes(&[0x48, 0xC7, 0xC7, 0x01, 0x00, 0x00, 0x00]);
        self.emit_bytes(&[0x48, 0xC7, 0xC0, 0x01, 0x00, 0x00, 0x00]);
        self.emit_bytes(&[0x0F, 0x05]);
        self.emit_bytes(&[0xC9, 0xC3]);
    }

    fn emit_builtin_itoa_linux(&mut self) {
        let buf_off = self.data.len();
        self.data.extend_from_slice(&[0u8; 24]);

        self.emit_bytes(&[0x55]);
        self.emit_bytes(&[0x48, 0x89, 0xE5]);
        self.emit_sub_rsp(64);

        self.emit_bytes(&[0x4C, 0x8D, 0x15]);
        let p1 = self.code.len(); self.emit_bytes(&[0,0,0,0]);
        self.relocations.push(Relocation { offset: p1, kind: RelocKind::Rel32, symbol: format!("__data_{}", buf_off + 22) });
        self.emit_bytes(&[0x41, 0xC6, 0x42, 0x01, 0x00]);

        self.emit_bytes(&[0x45, 0x31, 0xC9]);
        self.emit_bytes(&[0x48, 0x85, 0xC9]);
        self.emit_bytes(&[0x79, 0x06]);
        self.emit_bytes(&[0x48, 0xF7, 0xD9]);
        self.emit_bytes(&[0x41, 0xB1, 0x01]);

        self.emit_bytes(&[0x48, 0x89, 0xC8]);

        self.emit_bytes(&[0x48, 0x85, 0xC0]);
        self.emit_bytes(&[0x75, 0x08]);
        self.emit_bytes(&[0x41, 0xC6, 0x02, 0x30]);
        self.emit_bytes(&[0x4C, 0x89, 0xD0]);
        self.emit_bytes(&[0xC9, 0xC3]);

        self.emit_bytes(&[0x49, 0xC7, 0xC0, 0x0A, 0x00, 0x00, 0x00]);
        let loop_start = self.code.len();
        self.emit_bytes(&[0x31, 0xD2]);
        self.emit_bytes(&[0x49, 0xF7, 0xF0]);
        self.emit_bytes(&[0x80, 0xC2, 0x30]);
        self.emit_bytes(&[0x41, 0x88, 0x12]);
        self.emit_bytes(&[0x49, 0xFF, 0xCA]);
        self.emit_bytes(&[0x48, 0x85, 0xC0]);
        let rel = loop_start as i32 - (self.code.len() as i32 + 2);
        self.emit_bytes(&[0x75, rel as u8]);

        self.emit_bytes(&[0x45, 0x84, 0xC9]);
        self.emit_bytes(&[0x74, 0x06]);
        self.emit_bytes(&[0x41, 0xC6, 0x02, 0x2D]);
        self.emit_bytes(&[0x49, 0xFF, 0xCA]);

        self.emit_bytes(&[0x49, 0xFF, 0xC2]);
        self.emit_bytes(&[0x4C, 0x89, 0xD0]);
        self.emit_bytes(&[0xC9, 0xC3]);
    }

    // ---- Low-level helpers ----

    pub(crate) fn emit_bytes(&mut self, bytes: &[u8]) {
        self.code.extend_from_slice(bytes);
    }

    pub(crate) fn emit_i32(&mut self, v: i32) {
        self.code.extend_from_slice(&v.to_le_bytes());
    }

    fn emit_mov_rax_imm64(&mut self, v: i64) {
        if v >= i32::MIN as i64 && v <= i32::MAX as i64 {
            self.emit_bytes(&[0x48, 0xC7, 0xC0]);
            self.emit_i32(v as i32);
        } else {
            self.emit_bytes(&[0x48, 0xB8]);
            self.code.extend_from_slice(&v.to_le_bytes());
        }
    }

    fn emit_load_rax(&mut self, slot: i32) {
        self.emit_bytes(&[0x48, 0x8B, 0x85]);
        self.emit_i32(slot);
    }

    fn emit_mov_slot_rax(&mut self, slot: i32) {
        self.emit_bytes(&[0x48, 0x89, 0x85]);
        self.emit_i32(slot);
    }

    fn emit_sub_rsp(&mut self, n: i32) {
        self.emit_bytes(&[0x48, 0x81, 0xEC]);
        self.emit_i32(n);
    }

    fn emit_mov_slot_rcx(&mut self, slot: i32) { self.emit_bytes(&[0x48, 0x89, 0x8D]); self.emit_i32(slot); }
    fn emit_mov_slot_rdx(&mut self, slot: i32) { self.emit_bytes(&[0x48, 0x89, 0x95]); self.emit_i32(slot); }
    fn emit_mov_slot_r8(&mut self, slot: i32) { self.emit_bytes(&[0x4C, 0x89, 0x85]); self.emit_i32(slot); }
    fn emit_mov_slot_r9(&mut self, slot: i32) { self.emit_bytes(&[0x4C, 0x89, 0x8D]); self.emit_i32(slot); }
    fn emit_mov_slot_rdi(&mut self, slot: i32) { self.emit_bytes(&[0x48, 0x89, 0xBD]); self.emit_i32(slot); }
    fn emit_mov_slot_rsi(&mut self, slot: i32) { self.emit_bytes(&[0x48, 0x89, 0xB5]); self.emit_i32(slot); }

    fn max_reg_of(&self, inst: &Instruction) -> Option<u32> {
        match inst {
            Instruction::IConst { dst, .. } | Instruction::FConst { dst, .. }
            | Instruction::SConst { dst, .. } | Instruction::BConst { dst, .. }
            | Instruction::NullConst { dst } => Some(*dst),
            Instruction::IAdd { dst, a, b } | Instruction::ISub { dst, a, b }
            | Instruction::IMul { dst, a, b } | Instruction::IDiv { dst, a, b }
            | Instruction::IMod { dst, a, b } => Some(*dst.max(a).max(b)),
            Instruction::FAdd { dst, a, b } | Instruction::FSub { dst, a, b }
            | Instruction::FMul { dst, a, b } | Instruction::FDiv { dst, a, b } => Some(*dst.max(a).max(b)),
            Instruction::INeg { dst, src } | Instruction::FNeg { dst, src } => Some(*dst.max(src)),
            Instruction::ICmp { dst, a, b, .. } | Instruction::FCmp { dst, a, b, .. } => Some(*dst.max(a).max(b)),
            Instruction::BoolAnd { dst, a, b } | Instruction::BoolOr { dst, a, b } => Some(*dst.max(a).max(b)),
            Instruction::BoolNot { dst, src } => Some(*dst.max(src)),
            Instruction::IBitAnd { dst, a, b } | Instruction::IBitOr { dst, a, b }
            | Instruction::IBitXor { dst, a, b } | Instruction::IShl { dst, a, b }
            | Instruction::IShr { dst, a, b } => Some(*dst.max(a).max(b)),
            Instruction::IBitNot { dst, src } => Some(*dst.max(src)),
            Instruction::I2F { dst, src } | Instruction::F2I { dst, src }
            | Instruction::I2S { dst, src } | Instruction::S2I { dst, src } => Some(*dst.max(src)),
            Instruction::Move { dst, src } => Some(*dst.max(src)),
            Instruction::FuncAddr { dst, .. } => Some(*dst),
            Instruction::CallIndirect { dst, addr, args } => {
                let m = args.iter().max().copied().unwrap_or(0);
                Some(dst.unwrap_or(0).max(m).max(*addr))
            }
            Instruction::Call { dst, args, .. } | Instruction::ExternCall { dst, args, .. } => {
                let m = args.iter().max().copied().unwrap_or(0);
                Some(dst.unwrap_or(0).max(m))
            }
            Instruction::Load { dst, addr } => Some(*dst.max(addr)),
            Instruction::Store { addr, value } => Some(*addr.max(value)),
            Instruction::StackAlloc { dst, .. } => Some(*dst),
            Instruction::GetField { dst, obj, .. } => Some(*dst.max(obj)),
            Instruction::SetField { obj, value, .. } => Some(*obj.max(value)),
            Instruction::GetIndex { dst, arr, idx } => Some(*dst.max(arr).max(idx)),
            Instruction::SetIndex { arr, idx, value } => Some(*arr.max(idx).max(value)),
            Instruction::StrConcat { dst, a, b } => Some(*dst.max(a).max(b)),
            Instruction::StrLen { dst, s } => Some(*dst.max(s)),
            Instruction::GlobalLoad { dst, .. } => Some(*dst),
            Instruction::GlobalStore { value, .. } => Some(*value),
            Instruction::ArrayNew { dst, size } => Some(*dst.max(size)),
            Instruction::ArrayLen { dst, arr } => Some(*dst.max(arr)),
            Instruction::ArrayPush { arr, value } => Some(*arr.max(value)),
            Instruction::CoroSpawn { dst, args, .. } => {
                let m = args.iter().max().copied().unwrap_or(0);
                Some((*dst).max(m))
            }
            Instruction::CoroAwait { dst, coro } | Instruction::CoroResume { dst, coro } => Some(*dst.max(coro)),
            Instruction::ChanCreate { dst, capacity } => Some(capacity.map(|c| (*dst).max(c)).unwrap_or(*dst)),
            Instruction::ChanRecv { dst, chan } => Some(*dst.max(chan)),
            Instruction::ChanSend { chan, value } => Some(*chan.max(value)),
            Instruction::ChanClose { chan } => Some(*chan),
            Instruction::CoroYield { value } => value.map(|v| v),
            Instruction::ThreadCreate { dst, args, .. } => {
                let m = args.iter().max().copied().unwrap_or(0);
                Some((*dst).max(m))
            }
            Instruction::ThreadJoin { thread } => Some(*thread),
            Instruction::SetJmp { dst, buf } => Some(*dst.max(buf)),
            Instruction::LongJmp { buf, value } => Some(*buf.max(value)),
        }
    }

    fn into_result(self) -> CodegenResult {
        CodegenResult {
            code: self.code,
            data: self.data,
            exports: self.exports,
            imports: self.imports,
            relocations: self.relocations,
            entry_offset: self.entry_offset,
            source_map: self.source_map,
            var_locations: self.var_locations,
        }
    }
}

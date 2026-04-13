use std::collections::HashMap;
use crate::ir::{Module, Function, Instruction, Terminator, CmpOp};
use super::*;

pub fn generate(module: &Module, _target: &Target) -> Result<CodegenResult, String> {
    let mut gen = Arm64Codegen::new();
    gen.compile(module)?;
    Ok(gen.into_result())
}

struct Arm64Codegen {
    code: Vec<u8>,
    data: Vec<u8>,
    exports: Vec<ExportEntry>,
    relocations: Vec<Relocation>,
    entry_offset: Option<usize>,
    func_offsets: HashMap<String, usize>,
    call_patches: Vec<(usize, String)>,
    branch_patches: Vec<(usize, usize, usize)>,
    block_offsets: Vec<Vec<usize>>,
    str_offsets: Vec<usize>,
    newline_offset: usize,
    current_num_regs: u32,
}

impl Arm64Codegen {
    fn new() -> Self {
        Arm64Codegen {
            code: Vec::new(), data: Vec::new(),
            exports: Vec::new(), relocations: Vec::new(),
            entry_offset: None, func_offsets: HashMap::new(),
            call_patches: Vec::new(), branch_patches: Vec::new(),
            block_offsets: Vec::new(), str_offsets: Vec::new(),
            newline_offset: 0, current_num_regs: 0,
        }
    }

    fn slot_off(&self, reg: u32) -> i32 { -((reg as i32 + 1) * 8) }
    fn frame_size(&self) -> u32 {
        let n = self.current_num_regs.max(4);
        let size = n * 8 + 48;
        (size + 15) & !15
    }

    fn compile(&mut self, module: &Module) -> Result<(), String> {
        for (_idx, s) in &module.string_constants {
            self.str_offsets.push(self.data.len());
            self.data.extend_from_slice(s.as_bytes());
            self.data.push(0);
        }
        self.newline_offset = self.data.len();
        self.data.extend_from_slice(b"\n\0");

        for (fi, func) in module.functions.iter().enumerate() {
            let offset = self.code.len();
            self.func_offsets.insert(func.name.clone(), offset);
            if func.is_entry { self.entry_offset = Some(offset); }
            if func.is_export { self.exports.push(ExportEntry { name: func.name.clone(), offset }); }
            self.compile_function(func, fi)?;
        }

        // Builtins
        let itoa_off = self.code.len();
        self.func_offsets.insert("转文字".into(), itoa_off);
        self.emit_builtin_itoa();

        let print_off = self.code.len();
        self.func_offsets.insert("__long_print".into(), print_off);
        self.emit_builtin_print();

        let println_off = self.code.len();
        self.func_offsets.insert("输出行".into(), println_off);
        self.emit_builtin_println();

        let praw_off = self.code.len();
        self.func_offsets.insert("输出".into(), praw_off);
        self.emit_builtin_print_raw();

        // Patch calls (BL rel26)
        for (patch_off, name) in &self.call_patches {
            if let Some(&tgt) = self.func_offsets.get(name.as_str()) {
                let offset = (tgt as i32 - *patch_off as i32) >> 2;
                let inst = 0x94000000u32 | (offset as u32 & 0x03FFFFFF);
                self.code[*patch_off..*patch_off + 4].copy_from_slice(&inst.to_le_bytes());
            }
        }

        // Patch branches (B rel26)
        for &(patch_off, fi, bi) in &self.branch_patches {
            if fi < self.block_offsets.len() && bi < self.block_offsets[fi].len() {
                let tgt = self.block_offsets[fi][bi];
                let offset = (tgt as i32 - patch_off as i32) >> 2;
                let existing = u32::from_le_bytes([self.code[patch_off], self.code[patch_off+1], self.code[patch_off+2], self.code[patch_off+3]]);
                let opcode = existing & 0xFF000000;
                let inst = opcode | (offset as u32 & 0x03FFFFFF);
                self.code[patch_off..patch_off + 4].copy_from_slice(&inst.to_le_bytes());
            }
        }

        Ok(())
    }

    fn compile_function(&mut self, func: &Function, fi: usize) -> Result<(), String> {
        self.current_num_regs = func.blocks.iter()
            .flat_map(|b| b.instructions.iter())
            .filter_map(|i| self.max_reg(i))
            .max().map(|m| m + 1).unwrap_or(4);
        let frame = self.frame_size();
        let is_entry = func.is_entry;

        // Prologue: stp x29, x30, [sp, #-frame]!; mov x29, sp
        self.emit32(0xA9800000 | (((-(frame as i32) / 8) as u32 & 0x7F) << 15) | (30 << 10) | (31 << 5) | 29);
        self.emit32(0x910003FD); // mov x29, sp

        // Store params (AAPCS64: X0-X7)
        for i in 0..func.params.len().min(8) {
            let off = self.slot_off(i as u32);
            // str x{i}, [x29, #off]
            self.emit_str_xn_fp(i as u32, off);
        }

        let mut blk_off = vec![0usize; func.blocks.len()];
        for (bi, block) in func.blocks.iter().enumerate() {
            blk_off[bi] = self.code.len();
            for inst in &block.instructions { self.compile_inst(inst, fi); }
            if let Some(term) = &block.terminator { self.compile_term(term, fi, is_entry, frame); }
        }
        while self.block_offsets.len() <= fi { self.block_offsets.push(Vec::new()); }
        self.block_offsets[fi] = blk_off;
        Ok(())
    }

    fn compile_inst(&mut self, inst: &Instruction, _fi: usize) {
        match inst {
            Instruction::IConst { dst, value } => {
                self.emit_mov_x0_imm(*value);
                self.emit_str_x0_fp(self.slot_off(*dst));
            }
            Instruction::SConst { dst, idx } => {
                // ADR/ADRP would need relocation; for simplicity use a data reloc
                let soff = self.str_offsets.get(*idx).copied().unwrap_or(0);
                self.emit_mov_x0_imm(0); // placeholder
                let p = self.code.len() - 4;
                self.relocations.push(Relocation { offset: p, kind: RelocKind::Abs64, symbol: format!("__data_{}", soff) });
                self.emit_str_x0_fp(self.slot_off(*dst));
            }
            Instruction::BConst { dst, value } => {
                self.emit_mov_x0_imm(if *value { 1 } else { 0 });
                self.emit_str_x0_fp(self.slot_off(*dst));
            }
            Instruction::NullConst { dst } => {
                self.emit_mov_x0_imm(0);
                self.emit_str_x0_fp(self.slot_off(*dst));
            }
            Instruction::IAdd { dst, a, b } => {
                self.emit_ldr_x0_fp(self.slot_off(*a));
                self.emit_ldr_x1_fp(self.slot_off(*b));
                self.emit32(0x8B010000); // add x0, x0, x1
                self.emit_str_x0_fp(self.slot_off(*dst));
            }
            Instruction::ISub { dst, a, b } => {
                self.emit_ldr_x0_fp(self.slot_off(*a));
                self.emit_ldr_x1_fp(self.slot_off(*b));
                self.emit32(0xCB010000); // sub x0, x0, x1
                self.emit_str_x0_fp(self.slot_off(*dst));
            }
            Instruction::IMul { dst, a, b } => {
                self.emit_ldr_x0_fp(self.slot_off(*a));
                self.emit_ldr_x1_fp(self.slot_off(*b));
                self.emit32(0x9B017C00); // mul x0, x0, x1
                self.emit_str_x0_fp(self.slot_off(*dst));
            }
            Instruction::IDiv { dst, a, b } => {
                self.emit_ldr_x0_fp(self.slot_off(*a));
                self.emit_ldr_x1_fp(self.slot_off(*b));
                self.emit32(0x9AC10C00); // sdiv x0, x0, x1
                self.emit_str_x0_fp(self.slot_off(*dst));
            }
            Instruction::ICmp { dst, op, a, b } => {
                self.emit_ldr_x0_fp(self.slot_off(*a));
                self.emit_ldr_x1_fp(self.slot_off(*b));
                self.emit32(0xEB01001F); // cmp x0, x1
                let cond = match op {
                    CmpOp::Eq => 0, CmpOp::Ne => 1, CmpOp::Lt => 11,
                    CmpOp::Ge => 10, CmpOp::Le => 13, CmpOp::Gt => 12,
                };
                self.emit32(0x9A9F07E0 | (cond << 12)); // cset x0, cond
                self.emit_str_x0_fp(self.slot_off(*dst));
            }
            Instruction::Move { dst, src } => {
                self.emit_ldr_x0_fp(self.slot_off(*src));
                self.emit_str_x0_fp(self.slot_off(*dst));
            }
            Instruction::Call { dst, func, args } => {
                for i in 0..args.len().min(8) {
                    self.emit_ldr_xn_fp(i as u32, self.slot_off(args[i]));
                }
                // BL placeholder
                let p = self.code.len();
                self.emit32(0x94000000); // bl 0 (patched later)
                self.call_patches.push((p, func.clone()));
                if let Some(d) = dst {
                    self.emit_str_x0_fp(self.slot_off(*d));
                }
            }
            _ => {}
        }
    }

    fn compile_term(&mut self, term: &Terminator, fi: usize, is_entry: bool, frame: u32) {
        match term {
            Terminator::Return(val) => {
                if let Some(r) = val { self.emit_ldr_x0_fp(self.slot_off(*r)); }
                if is_entry {
                    // exit(0): x8=93, x0=0, svc #0
                    self.emit_mov_x0_imm(0);
                    self.emit32(0xD2800BA8); // mov x8, #93
                    self.emit32(0xD4000001); // svc #0
                } else {
                    // ldp x29, x30, [sp], #frame; ret
                    self.emit32(0xA8C00000 | (((frame / 8) & 0x7F) << 15) | (30 << 10) | (31 << 5) | 29);
                    self.emit32(0xD65F03C0); // ret
                }
            }
            Terminator::Branch(tgt) => {
                let p = self.code.len();
                self.emit32(0x14000000); // b 0 (patched)
                self.branch_patches.push((p, fi, *tgt));
            }
            Terminator::CondBranch { cond, then_bb, else_bb } => {
                self.emit_ldr_x0_fp(self.slot_off(*cond));
                // cbnz x0, then
                let p1 = self.code.len();
                self.emit32(0xB5000000); // cbnz x0, 0 (patched)
                self.branch_patches.push((p1, fi, *then_bb));
                // b else
                let p2 = self.code.len();
                self.emit32(0x14000000);
                self.branch_patches.push((p2, fi, *else_bb));
            }
        }
    }

    // Builtins use Linux/Android syscall interface
    fn emit_builtin_itoa(&mut self) {
        // Simplified: just return pointer to "0"
        let buf_off = self.data.len();
        self.data.extend_from_slice(b"0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0");
        self.emit_mov_x0_imm(0); // placeholder addr
        let p = self.code.len() - 4;
        self.relocations.push(Relocation { offset: p, kind: RelocKind::Abs64, symbol: format!("__data_{}", buf_off) });
        self.emit32(0xD65F03C0); // ret
    }

    fn emit_builtin_print(&mut self) {
        // write(1, x0=buf, x1=len): x8=64, x0=1, x1=buf, x2=len
        // Incoming: x0=buf, x1=len
        self.emit32(0xAA0003E2); // mov x2, x0 -> actually we need: x1=buf, x2=len
        // Rearrange: save args
        self.emit32(0xAA0103E2); // mov x2, x1 (len)
        self.emit32(0xAA0003E1); // mov x1, x0 (buf)
        self.emit32(0xD2800020); // mov x0, #1 (fd=stdout)
        self.emit32(0xD2800808); // mov x8, #64 (write syscall)
        self.emit32(0xD4000001); // svc #0
        self.emit32(0xD65F03C0); // ret
    }

    fn emit_builtin_println(&mut self) {
        // Save LR, call print with strlen, then print newline
        self.emit32(0xA9BF7BFD); // stp x29, x30, [sp, #-16]!
        self.emit32(0x910003FD); // mov x29, sp
        // strlen in x0 (ptr) -> count in x1
        self.emit32(0xAA0003E8); // mov x8, x0 (save ptr)
        self.emit32(0xD2800001); // mov x1, #0 (counter)
        let lp = self.code.len();
        self.emit32(0x38616900); // ldrb w0, [x8, x1]
        self.emit32(0x34000060); // cbz w0, +3 instructions
        self.emit32(0x91000421); // add x1, x1, #1
        let back = (lp as i32 - self.code.len() as i32) >> 2;
        self.emit32(0x14000000 | (back as u32 & 0x03FFFFFF)); // b loop
        // x8=ptr, x1=len -> call __long_print(x0=ptr, x1=len)
        self.emit32(0xAA0803E0); // mov x0, x8
        let p1 = self.code.len();
        self.emit32(0x94000000); // bl __long_print
        self.call_patches.push((p1, "__long_print".into()));
        // Print newline
        self.emit_mov_x0_imm(0);
        let p2 = self.code.len() - 4;
        self.relocations.push(Relocation { offset: p2, kind: RelocKind::Abs64, symbol: format!("__data_{}", self.newline_offset) });
        self.emit32(0xD2800021); // mov x1, #1
        let p3 = self.code.len();
        self.emit32(0x94000000); // bl __long_print
        self.call_patches.push((p3, "__long_print".into()));
        self.emit32(0xA8C17BFD); // ldp x29, x30, [sp], #16
        self.emit32(0xD65F03C0); // ret
    }

    fn emit_builtin_print_raw(&mut self) {
        // Same as println but without newline
        self.emit32(0xA9BF7BFD);
        self.emit32(0x910003FD);
        self.emit32(0xAA0003E8);
        self.emit32(0xD2800001);
        let lp = self.code.len();
        self.emit32(0x38616900);
        self.emit32(0x34000060);
        self.emit32(0x91000421);
        let back = (lp as i32 - self.code.len() as i32) >> 2;
        self.emit32(0x14000000 | (back as u32 & 0x03FFFFFF));
        self.emit32(0xAA0803E0);
        let p = self.code.len();
        self.emit32(0x94000000);
        self.call_patches.push((p, "__long_print".into()));
        self.emit32(0xA8C17BFD);
        self.emit32(0xD65F03C0);
    }

    // Helpers
    fn emit32(&mut self, v: u32) { self.code.extend_from_slice(&v.to_le_bytes()); }
    fn emit_mov_x0_imm(&mut self, v: i64) {
        let lo = (v & 0xFFFF) as u32;
        self.emit32(0xD2800000 | (lo << 5)); // movz x0, #lo
        if v > 0xFFFF || v < 0 {
            let hi = ((v >> 16) & 0xFFFF) as u32;
            self.emit32(0xF2A00000 | (hi << 5)); // movk x0, #hi, lsl #16
        }
    }
    fn emit_str_x0_fp(&mut self, off: i32) {
        let uoff = ((off as u32) >> 3) & 0x1FF;
        self.emit32(0xF81F0BA0 | (uoff << 12) | (29 << 5)); // stur x0, [x29, #off]
    }
    fn emit_ldr_x0_fp(&mut self, off: i32) {
        let uoff = ((off as u32) >> 3) & 0x1FF;
        self.emit32(0xF85F0BA0 | (uoff << 12) | (29 << 5)); // ldur x0, [x29, #off]
    }
    fn emit_ldr_x1_fp(&mut self, off: i32) {
        let uoff = ((off as u32) >> 3) & 0x1FF;
        self.emit32(0xF85F0BA1 | (uoff << 12) | (29 << 5));
    }
    fn emit_str_xn_fp(&mut self, n: u32, off: i32) {
        let uoff = ((off as u32) >> 3) & 0x1FF;
        self.emit32(0xF81F0BA0 | (uoff << 12) | (29 << 5) | (n & 0x1F));
    }
    fn emit_ldr_xn_fp(&mut self, n: u32, off: i32) {
        let uoff = ((off as u32) >> 3) & 0x1FF;
        self.emit32(0xF85F0BA0 | (uoff << 12) | (29 << 5) | (n & 0x1F));
    }

    fn max_reg(&self, inst: &Instruction) -> Option<u32> {
        match inst {
            Instruction::IConst { dst, .. } | Instruction::SConst { dst, .. }
            | Instruction::BConst { dst, .. } | Instruction::NullConst { dst }
            | Instruction::FConst { dst, .. } => Some(*dst),
            Instruction::IAdd { dst, a, b } | Instruction::ISub { dst, a, b }
            | Instruction::IMul { dst, a, b } | Instruction::IDiv { dst, a, b }
            | Instruction::IMod { dst, a, b } => Some(*dst.max(a).max(b)),
            Instruction::INeg { dst, src } | Instruction::Move { dst, src }
            | Instruction::BoolNot { dst, src } => Some(*dst.max(src)),
            Instruction::ICmp { dst, a, b, .. } | Instruction::BoolAnd { dst, a, b }
            | Instruction::BoolOr { dst, a, b } => Some(*dst.max(a).max(b)),
            Instruction::Call { dst, args, .. } => {
                let m = args.iter().max().copied().unwrap_or(0);
                Some(dst.unwrap_or(0).max(m))
            }
            _ => None,
        }
    }

    fn into_result(self) -> CodegenResult {
        CodegenResult {
            code: self.code, data: self.data, exports: self.exports,
            imports: Vec::new(), relocations: self.relocations,
            entry_offset: self.entry_offset,
            source_map: Vec::new(),
            var_locations: Vec::new(),
        }
    }
}

use crate::codegen::{CodegenResult, Target, TargetArch, RelocKind};

pub fn emit(result: &CodegenResult, target: &Target) -> Result<Vec<u8>, String> {
    let is_64 = target.arch != TargetArch::X86;
    if is_64 {
        emit_elf64(result, target)
    } else {
        emit_elf32(result, target)
    }
}

fn emit_elf64(result: &CodegenResult, target: &Target) -> Result<Vec<u8>, String> {
    let base_addr: u64 = 0x400000;
    let page: u64 = 0x1000;

    // Layout:
    // ELF header: 64 bytes
    // Program headers: 2 * 56 = 112 bytes (text + data)
    // Total headers: 64 + 112 = 176 = 0xB0 bytes
    let ehdr_size: u64 = 64;
    let phdr_size: u64 = 56;
    let num_phdrs: u64 = 2;
    let headers_end: u64 = ehdr_size + phdr_size * num_phdrs;

    // .text starts right after headers
    let text_offset = headers_end;
    let text_size = result.code.len() as u64;

    // .data (writable) starts after .text, page-aligned in virtual memory
    let data_file_offset = text_offset + text_size;
    let data_size = result.data.len().max(1) as u64;

    // Virtual addresses
    let text_vaddr = base_addr + text_offset;
    let data_vaddr_base = (text_vaddr + text_size + page - 1) & !(page - 1);
    // For simplicity, map data at a page after text
    let data_vaddr = data_vaddr_base;

    // Patch code relocations (__data_N references)
    let mut code = result.code.clone();
    for reloc in &result.relocations {
        if let RelocKind::Rel32 = &reloc.kind {
            if let Some(off_str) = reloc.symbol.strip_prefix("__data_") {
                let data_off: u64 = off_str.parse().unwrap_or(0);
                let target_va = data_vaddr + data_off;
                let next_ip_va = text_vaddr + reloc.offset as u64 + 4;
                let disp = target_va as i64 - next_ip_va as i64;
                code[reloc.offset..reloc.offset + 4].copy_from_slice(&(disp as i32).to_le_bytes());
            }
        }
        // GotPcRel relocations (IAT calls) don't apply to Linux static executables
    }

    let entry_addr = text_vaddr + result.entry_offset.unwrap_or(0) as u64;

    let mut bin = Vec::new();

    // ELF header
    bin.extend_from_slice(&[0x7F, b'E', b'L', b'F']);
    bin.push(2); // 64-bit
    bin.push(1); // little-endian
    bin.push(1); // ELF version
    let osabi = match target.arch {
        TargetArch::Arm64 => 0, // ELFOSABI_NONE (Android)
        _ => 0, // ELFOSABI_NONE (works on Linux)
    };
    bin.push(osabi);
    bin.extend_from_slice(&[0; 8]); // padding
    bin.extend_from_slice(&2u16.to_le_bytes()); // ET_EXEC
    let machine: u16 = match target.arch {
        TargetArch::X86_64 => 0x3E,
        TargetArch::Arm64 => 0xB7,
        _ => 0x3E,
    };
    bin.extend_from_slice(&machine.to_le_bytes());
    bin.extend_from_slice(&1u32.to_le_bytes()); // version
    bin.extend_from_slice(&entry_addr.to_le_bytes());
    bin.extend_from_slice(&ehdr_size.to_le_bytes()); // phoff
    bin.extend_from_slice(&0u64.to_le_bytes()); // shoff
    bin.extend_from_slice(&0u32.to_le_bytes()); // flags
    bin.extend_from_slice(&(ehdr_size as u16).to_le_bytes()); // ehsize
    bin.extend_from_slice(&(phdr_size as u16).to_le_bytes()); // phentsize
    bin.extend_from_slice(&(num_phdrs as u16).to_le_bytes()); // phnum
    bin.extend_from_slice(&64u16.to_le_bytes()); // shentsize
    bin.extend_from_slice(&0u16.to_le_bytes()); // shnum
    bin.extend_from_slice(&0u16.to_le_bytes()); // shstrndx

    // Program header 1: .text (R+X)
    bin.extend_from_slice(&1u32.to_le_bytes()); // PT_LOAD
    bin.extend_from_slice(&5u32.to_le_bytes()); // PF_R | PF_X
    bin.extend_from_slice(&text_offset.to_le_bytes()); // offset
    bin.extend_from_slice(&text_vaddr.to_le_bytes()); // vaddr
    bin.extend_from_slice(&text_vaddr.to_le_bytes()); // paddr
    bin.extend_from_slice(&text_size.to_le_bytes()); // filesz
    bin.extend_from_slice(&text_size.to_le_bytes()); // memsz
    bin.extend_from_slice(&page.to_le_bytes()); // align

    // Program header 2: .data (R+W)
    bin.extend_from_slice(&1u32.to_le_bytes()); // PT_LOAD
    bin.extend_from_slice(&6u32.to_le_bytes()); // PF_R | PF_W
    bin.extend_from_slice(&data_file_offset.to_le_bytes()); // offset
    bin.extend_from_slice(&data_vaddr.to_le_bytes()); // vaddr
    bin.extend_from_slice(&data_vaddr.to_le_bytes()); // paddr
    bin.extend_from_slice(&data_size.to_le_bytes()); // filesz
    bin.extend_from_slice(&data_size.to_le_bytes()); // memsz
    bin.extend_from_slice(&page.to_le_bytes()); // align

    // .text
    bin.extend_from_slice(&code);

    // .data
    bin.extend_from_slice(&result.data);

    Ok(bin)
}

fn emit_elf32(result: &CodegenResult, _target: &Target) -> Result<Vec<u8>, String> {
    let base_addr: u32 = 0x08048000;

    let ehdr_size: u32 = 52;
    let phdr_size: u32 = 32;
    let num_phdrs: u32 = 2;
    let headers_end: u32 = ehdr_size + phdr_size * num_phdrs;

    let text_offset = headers_end;
    let text_size = result.code.len() as u32;
    let data_file_offset = text_offset + text_size;
    let data_size = result.data.len().max(1) as u32;

    let text_vaddr = base_addr + text_offset;
    let data_vaddr = ((text_vaddr + text_size + 0xFFF) & !0xFFF) as u32;

    let mut code = result.code.clone();
    for reloc in &result.relocations {
        if let RelocKind::Rel32 = &reloc.kind {
            if let Some(off_str) = reloc.symbol.strip_prefix("__data_") {
                let data_off: u32 = off_str.parse().unwrap_or(0);
                let target_va = data_vaddr + data_off;
                let next_ip_va = text_vaddr + reloc.offset as u32 + 4;
                let disp = target_va as i32 - next_ip_va as i32;
                code[reloc.offset..reloc.offset + 4].copy_from_slice(&disp.to_le_bytes());
            }
        }
    }

    let entry_addr = text_vaddr + result.entry_offset.unwrap_or(0) as u32;

    let mut bin = Vec::new();

    bin.extend_from_slice(&[0x7F, b'E', b'L', b'F']);
    bin.push(1); bin.push(1); bin.push(1); bin.push(0);
    bin.extend_from_slice(&[0; 8]);
    bin.extend_from_slice(&2u16.to_le_bytes()); // ET_EXEC
    bin.extend_from_slice(&3u16.to_le_bytes()); // EM_386
    bin.extend_from_slice(&1u32.to_le_bytes());
    bin.extend_from_slice(&entry_addr.to_le_bytes());
    bin.extend_from_slice(&ehdr_size.to_le_bytes()); // phoff
    bin.extend_from_slice(&0u32.to_le_bytes()); // shoff
    bin.extend_from_slice(&0u32.to_le_bytes()); // flags
    bin.extend_from_slice(&(ehdr_size as u16).to_le_bytes());
    bin.extend_from_slice(&(phdr_size as u16).to_le_bytes());
    bin.extend_from_slice(&(num_phdrs as u16).to_le_bytes());
    bin.extend_from_slice(&40u16.to_le_bytes()); // shentsize
    bin.extend_from_slice(&0u16.to_le_bytes());
    bin.extend_from_slice(&0u16.to_le_bytes());

    // .text
    bin.extend_from_slice(&1u32.to_le_bytes()); // PT_LOAD
    bin.extend_from_slice(&text_offset.to_le_bytes());
    bin.extend_from_slice(&text_vaddr.to_le_bytes());
    bin.extend_from_slice(&text_vaddr.to_le_bytes());
    bin.extend_from_slice(&text_size.to_le_bytes());
    bin.extend_from_slice(&text_size.to_le_bytes());
    bin.extend_from_slice(&5u32.to_le_bytes()); // PF_R|PF_X
    bin.extend_from_slice(&0x1000u32.to_le_bytes());

    // .data
    bin.extend_from_slice(&1u32.to_le_bytes()); // PT_LOAD
    bin.extend_from_slice(&data_file_offset.to_le_bytes());
    bin.extend_from_slice(&data_vaddr.to_le_bytes());
    bin.extend_from_slice(&data_vaddr.to_le_bytes());
    bin.extend_from_slice(&data_size.to_le_bytes());
    bin.extend_from_slice(&data_size.to_le_bytes());
    bin.extend_from_slice(&6u32.to_le_bytes()); // PF_R|PF_W
    bin.extend_from_slice(&0x1000u32.to_le_bytes());

    bin.extend_from_slice(&code);
    bin.extend_from_slice(&result.data);

    Ok(bin)
}

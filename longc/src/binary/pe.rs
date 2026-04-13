use crate::codegen::{CodegenResult, Target, TargetArch, Subsystem, RelocKind};
use std::collections::HashMap;

const FILE_ALIGN: usize = 0x200;
const SECT_ALIGN: usize = 0x1000;
const IMAGE_BASE: u64 = 0x00400000;
const TEXT_RVA: u32 = 0x1000;

struct DllImport<'a> {
    name: &'a str,
    funcs: &'a [&'a str],
}

pub fn emit(result: &CodegenResult, target: &Target) -> Result<Vec<u8>, String> {
    if target.arch != TargetArch::X86_64 {
        return emit_stub(result);
    }

    // Dynamically build DLL import list from codegen output + builtins
    let mut dll_map: std::collections::BTreeMap<String, Vec<String>> = std::collections::BTreeMap::new();

    // Core builtins always needed
    dll_map.entry("kernel32.dll".into()).or_default().extend(
        ["ExitProcess", "GetStdHandle", "MultiByteToWideChar", "SetConsoleOutputCP",
         "WriteConsoleW", "WriteFile", "GetProcessHeap", "HeapAlloc", "HeapFree"]
            .iter().map(|s| s.to_string())
    );
    dll_map.entry("msvcrt.dll".into()).or_default().push("_snprintf".into());
    dll_map.entry("user32.dll".into()).or_default().push("MessageBoxW".into());

    // Scan relocations to find which IAT functions are actually needed
    for reloc in &result.relocations {
        if let Some(fname) = reloc.symbol.strip_prefix("__iat_") {
            let (dll, func) = match fname {
                "VirtualAlloc" | "VirtualFree" | "CreateThread" | "WaitForSingleObject" | "WaitForMultipleObjects"
                | "ConvertThreadToFiber" | "CreateFiber" | "SwitchToFiber" | "DeleteFiber"
                | "CreateFileA" | "ReadFile" | "CloseHandle" | "GetFileSize" | "Sleep"
                | "GetModuleHandleA" | "DeleteFileA" | "GetLastError" | "GetTickCount"
                    => ("kernel32.dll", fname),
                "RegisterClassExA" | "CreateWindowExA" | "ShowWindow" | "UpdateWindow"
                | "GetMessageA" | "TranslateMessage" | "DispatchMessageA" | "PostQuitMessage"
                | "DefWindowProcA" | "SendMessageA" | "SetWindowTextA" | "DestroyWindow"
                | "MessageBoxA" | "SetWindowLongPtrA" | "GetWindowLongPtrA"
                | "InvalidateRect" | "BeginPaint" | "EndPaint" | "GetClientRect"
                | "SetTimer" | "KillTimer" | "LoadCursorA" | "GetDlgItem"
                | "RegisterClassExW" | "CreateWindowExW" | "DefWindowProcW"
                | "SetWindowTextW" | "GetMessageW" | "LoadCursorW" | "DispatchMessageW"
                    => ("user32.dll", fname),
                "GetCurrentProcessId" | "GetCurrentThreadId" | "Beep" | "GetTickCount64"
                    => ("kernel32.dll", fname),
                "WSAStartup" | "WSACleanup" | "WSAGetLastError" | "socket" | "bind"
                | "listen" | "accept" | "connect" | "send" | "recv" | "closesocket"
                | "htons" | "htonl" | "inet_addr" | "setsockopt" | "getaddrinfo" | "freeaddrinfo"
                    => ("ws2_32.dll", fname),
                "WinHttpOpen" | "WinHttpConnect" | "WinHttpOpenRequest"
                | "WinHttpSendRequest" | "WinHttpReceiveResponse"
                | "WinHttpQueryDataAvailable" | "WinHttpReadData"
                | "WinHttpCloseHandle" | "WinHttpAddRequestHeaders"
                | "WinHttpSetOption" | "WinHttpQueryHeaders"
                    => ("winhttp.dll", fname),
                _ => continue,
            };
            let funcs = dll_map.entry(dll.to_string()).or_default();
            let func_str = func.to_string();
            if !funcs.contains(&func_str) {
                funcs.push(func_str);
            }
        }
    }

    // Add user-declared extern imports
    for imp in &result.imports {
        let dll = if imp.lib_name.contains('.') {
            imp.lib_name.clone()
        } else {
            format!("{}.dll", imp.lib_name)
        };
        let funcs = dll_map.entry(dll).or_default();
        if !funcs.contains(&imp.func_name) {
            funcs.push(imp.func_name.clone());
        }
    }

    // Deduplicate within each DLL
    for funcs in dll_map.values_mut() {
        funcs.sort();
        funcs.dedup();
    }

    let dll_list: Vec<(String, Vec<String>)> = dll_map.into_iter().collect();

    // Dynamic RDATA_RVA: must be after .text, section-aligned
    let rdata_rva = align(TEXT_RVA as usize + result.code.len().max(1), SECT_ALIGN) as u32;

    // --- Build .rdata with multi-DLL imports ---
    let mut rdata = Vec::<u8>::new();
    let mut iat_map: HashMap<String, u32> = HashMap::new();

    let num_dlls = dll_list.len();
    let idt_size = (num_dlls + 1) * 20;
    rdata.resize(idt_size, 0);

    struct DllLayout {
        ilt_off: usize,
        iat_off: usize,
        name_off: usize,
    }
    let mut layouts = Vec::new();
    let mut total_iat_off = 0usize;
    let mut total_iat_size = 0usize;

    for (dll_name, funcs) in &dll_list {
        let ilt_off = rdata.len();
        let ilt_size = (funcs.len() + 1) * 8;
        rdata.resize(rdata.len() + ilt_size, 0);

        let iat_off = rdata.len();
        if total_iat_off == 0 { total_iat_off = iat_off; }
        let iat_size = (funcs.len() + 1) * 8;
        rdata.resize(rdata.len() + iat_size, 0);
        total_iat_size += iat_size;

        let mut hn_offsets = Vec::new();
        for func in funcs {
            let off = rdata.len();
            hn_offsets.push(off);
            rdata.extend_from_slice(&0u16.to_le_bytes());
            rdata.extend_from_slice(func.as_bytes());
            rdata.push(0);
            if rdata.len() % 2 != 0 { rdata.push(0); }
        }

        let name_off = rdata.len();
        rdata.extend_from_slice(dll_name.as_bytes());
        rdata.push(0);
        if rdata.len() % 2 != 0 { rdata.push(0); }

        for (i, hn_off) in hn_offsets.iter().enumerate() {
            let rva = rdata_rva as u64 + *hn_off as u64;
            rdata[ilt_off + i * 8..ilt_off + i * 8 + 8].copy_from_slice(&rva.to_le_bytes());
            rdata[iat_off + i * 8..iat_off + i * 8 + 8].copy_from_slice(&rva.to_le_bytes());
        }

        for (i, func) in funcs.iter().enumerate() {
            iat_map.insert(func.to_string(), rdata_rva + iat_off as u32 + (i as u32) * 8);
        }

        layouts.push(DllLayout { ilt_off, iat_off, name_off });
    }

    for (i, layout) in layouts.iter().enumerate() {
        let pos = i * 20;
        let ilt_rva = rdata_rva + layout.ilt_off as u32;
        let name_rva = rdata_rva + layout.name_off as u32;
        let iat_rva = rdata_rva + layout.iat_off as u32;
        rdata[pos..pos + 4].copy_from_slice(&ilt_rva.to_le_bytes());
        rdata[pos + 12..pos + 16].copy_from_slice(&name_rva.to_le_bytes());
        rdata[pos + 16..pos + 20].copy_from_slice(&iat_rva.to_le_bytes());
    }

    let user_data_off = rdata.len();
    rdata.extend_from_slice(&result.data);

    // --- Patch code ---
    let mut code = result.code.clone();
    for reloc in &result.relocations {
        let next_ip_rva = TEXT_RVA as i64 + reloc.offset as i64 + 4;
        match &reloc.kind {
            RelocKind::GotPcRel => {
                if let Some(fname) = reloc.symbol.strip_prefix("__iat_") {
                    if let Some(&trva) = iat_map.get(fname) {
                        let disp = trva as i64 - next_ip_rva;
                        code[reloc.offset..reloc.offset + 4].copy_from_slice(&(disp as i32).to_le_bytes());
                    }
                }
            }
            RelocKind::Rel32 => {
                if let Some(off_str) = reloc.symbol.strip_prefix("__data_") {
                    let data_off: usize = off_str.parse().unwrap_or(0);
                    let trva = rdata_rva as i64 + user_data_off as i64 + data_off as i64;
                    let disp = trva - next_ip_rva;
                    code[reloc.offset..reloc.offset + 4].copy_from_slice(&(disp as i32).to_le_bytes());
                }
            }
            _ => {}
        }
    }

    // --- Build PE ---
    let code_file_sz = align(code.len().max(1), FILE_ALIGN);
    let rdata_file_sz = align(rdata.len().max(1), FILE_ALIGN);
    let headers_sz = align(0x80 + 4 + 20 + 240 + 2 * 40, FILE_ALIGN);
    let image_sz = align(rdata_rva as usize + rdata.len(), SECT_ALIGN);

    let mut pe = Vec::with_capacity(headers_sz + code_file_sz + rdata_file_sz);

    pe.extend_from_slice(b"MZ");
    pe.resize(0x3C, 0);
    pe.extend_from_slice(&0x80u32.to_le_bytes());
    pe.resize(0x80, 0);
    pe.extend_from_slice(b"PE\0\0");

    w16(&mut pe, 0x8664); w16(&mut pe, 2);
    w32(&mut pe, 0); w32(&mut pe, 0); w32(&mut pe, 0);
    w16(&mut pe, 240); w16(&mut pe, 0x0022);

    w16(&mut pe, 0x020B); pe.push(14); pe.push(0);
    w32(&mut pe, code_file_sz as u32);
    w32(&mut pe, rdata_file_sz as u32);
    w32(&mut pe, 0);
    let entry = TEXT_RVA + result.entry_offset.unwrap_or(0) as u32;
    w32(&mut pe, entry); w32(&mut pe, TEXT_RVA);
    w64(&mut pe, IMAGE_BASE);
    w32(&mut pe, SECT_ALIGN as u32); w32(&mut pe, FILE_ALIGN as u32);
    w16(&mut pe, 6); w16(&mut pe, 0);
    w16(&mut pe, 0); w16(&mut pe, 0);
    w16(&mut pe, 6); w16(&mut pe, 0);
    w32(&mut pe, 0);
    w32(&mut pe, image_sz as u32);
    w32(&mut pe, headers_sz as u32);
    w32(&mut pe, 0);
    let ss: u16 = if target.subsystem == Subsystem::Console { 3 } else { 2 };
    w16(&mut pe, ss); w16(&mut pe, 0x8160);
    w64(&mut pe, 0x100000); w64(&mut pe, 0x1000);
    w64(&mut pe, 0x100000); w64(&mut pe, 0x1000);
    w32(&mut pe, 0); w32(&mut pe, 16);

    // Data directories
    w32(&mut pe, 0); w32(&mut pe, 0); // [0] Export
    w32(&mut pe, rdata_rva); w32(&mut pe, idt_size as u32); // [1] Import
    for _ in 2..12 { w32(&mut pe, 0); w32(&mut pe, 0); }
    w32(&mut pe, rdata_rva + total_iat_off as u32); w32(&mut pe, total_iat_size as u32); // [12] IAT
    for _ in 13..16 { w32(&mut pe, 0); w32(&mut pe, 0); }

    // .text
    pe.extend_from_slice(b".text\0\0\0");
    w32(&mut pe, code.len() as u32); w32(&mut pe, TEXT_RVA);
    w32(&mut pe, code_file_sz as u32); w32(&mut pe, headers_sz as u32);
    w32(&mut pe, 0); w32(&mut pe, 0); w16(&mut pe, 0); w16(&mut pe, 0);
    w32(&mut pe, 0x60000020);

    // .rdata (writable for itoa buffer)
    pe.extend_from_slice(b".rdata\0\0");
    w32(&mut pe, rdata.len() as u32); w32(&mut pe, rdata_rva);
    w32(&mut pe, rdata_file_sz as u32); w32(&mut pe, (headers_sz + code_file_sz) as u32);
    w32(&mut pe, 0); w32(&mut pe, 0); w16(&mut pe, 0); w16(&mut pe, 0);
    w32(&mut pe, 0xC0000040); // READ | WRITE | INITIALIZED_DATA

    pe.resize(headers_sz, 0);
    pe.extend_from_slice(&code);
    pe.resize(headers_sz + code_file_sz, 0);
    pe.extend_from_slice(&rdata);
    pe.resize(headers_sz + code_file_sz + rdata_file_sz, 0);

    Ok(pe)
}

fn emit_stub(result: &CodegenResult) -> Result<Vec<u8>, String> {
    let mut pe = Vec::new();
    pe.extend_from_slice(b"MZ"); pe.resize(0x3C, 0);
    pe.extend_from_slice(&0x80u32.to_le_bytes()); pe.resize(0x80, 0);
    pe.extend_from_slice(b"PE\0\0");
    w16(&mut pe, 0x014C); w16(&mut pe, 1); pe.resize(pe.len() + 12, 0);
    w16(&mut pe, 224); w16(&mut pe, 0x0102);
    w16(&mut pe, 0x010B); pe.push(1); pe.push(0);
    let cs = align(result.code.len().max(1), 0x200);
    w32(&mut pe, cs as u32); pe.resize(pe.len() + 8, 0);
    w32(&mut pe, 0x1000); w32(&mut pe, 0x1000); w32(&mut pe, 0x1000);
    w32(&mut pe, 0x00400000); w32(&mut pe, 0x1000); w32(&mut pe, 0x200);
    w16(&mut pe, 6); w16(&mut pe, 0); pe.resize(pe.len() + 4, 0);
    w16(&mut pe, 6); w16(&mut pe, 0); w32(&mut pe, 0);
    w32(&mut pe, align(0x1000 + cs, 0x1000) as u32);
    let hs = align(pe.len() + 100 + 128 + 40, 0x200);
    w32(&mut pe, hs as u32);
    w32(&mut pe, 0); w16(&mut pe, 3); w16(&mut pe, 0);
    w32(&mut pe, 0x100000); w32(&mut pe, 0x1000);
    w32(&mut pe, 0x100000); w32(&mut pe, 0x1000);
    w32(&mut pe, 0); w32(&mut pe, 16);
    for _ in 0..16 { w32(&mut pe, 0); w32(&mut pe, 0); }
    pe.extend_from_slice(b".text\0\0\0");
    w32(&mut pe, result.code.len() as u32); w32(&mut pe, 0x1000);
    w32(&mut pe, cs as u32); w32(&mut pe, hs as u32);
    w32(&mut pe, 0); w32(&mut pe, 0); w16(&mut pe, 0); w16(&mut pe, 0);
    w32(&mut pe, 0x60000020);
    pe.resize(hs, 0);
    pe.extend_from_slice(&result.code);
    pe.resize(hs + cs, 0);
    Ok(pe)
}

fn align(v: usize, a: usize) -> usize { (v + a - 1) & !(a - 1) }
fn w16(v: &mut Vec<u8>, val: u16) { v.extend_from_slice(&val.to_le_bytes()); }
fn w32(v: &mut Vec<u8>, val: u32) { v.extend_from_slice(&val.to_le_bytes()); }
fn w64(v: &mut Vec<u8>, val: u64) { v.extend_from_slice(&val.to_le_bytes()); }

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

// Windows Debug API FFI
#[cfg(windows)]
mod win {
    #[link(name = "kernel32")]
    extern "system" {
        pub fn CreateProcessW(
            app: *const u16, cmd: *mut u16, pa: usize, ta: usize,
            inherit: i32, flags: u32, env: usize, dir: usize,
            si: *mut STARTUPINFOW, pi: *mut PROCESS_INFORMATION,
        ) -> i32;
        pub fn WaitForDebugEvent(event: *mut DEBUG_EVENT, ms: u32) -> i32;
        pub fn ContinueDebugEvent(pid: u32, tid: u32, status: u32) -> i32;
        pub fn ReadProcessMemory(proc: usize, addr: u64, buf: *mut u8, size: usize, read: *mut usize) -> i32;
        pub fn WriteProcessMemory(proc: usize, addr: u64, buf: *const u8, size: usize, written: *mut usize) -> i32;
        pub fn GetThreadContext(thread: usize, ctx: *mut CONTEXT) -> i32;
        pub fn SetThreadContext(thread: usize, ctx: *const CONTEXT) -> i32;
        pub fn TerminateProcess(proc: usize, code: u32) -> i32;
        pub fn CloseHandle(h: usize) -> i32;
        pub fn CreateFileW(
            name: *const u16,
            access: u32,
            share_mode: u32,
            security_attributes: *mut SECURITY_ATTRIBUTES,
            creation_disposition: u32,
            flags_and_attributes: u32,
            template_file: usize,
        ) -> usize;
    }

    pub const DEBUG_PROCESS: u32 = 0x00000001;
    pub const DEBUG_ONLY_THIS_PROCESS: u32 = 0x00000002;
    pub const CREATE_NEW_CONSOLE: u32 = 0x00000010;
    pub const CREATE_NO_WINDOW: u32 = 0x08000000;
    pub const DBG_CONTINUE: u32 = 0x00010002;
    pub const DBG_EXCEPTION_NOT_HANDLED: u32 = 0x80010001;
    pub const EXCEPTION_BREAKPOINT: u32 = 0x80000003;
    pub const EXCEPTION_SINGLE_STEP: u32 = 0x80000004;
    pub const EXCEPTION_ACCESS_VIOLATION: u32 = 0xC0000005;
    pub const EXCEPTION_INT_DIVIDE_BY_ZERO: u32 = 0xC0000094;
    pub const EXCEPTION_STACK_OVERFLOW: u32 = 0xC00000FD;
    pub const EXCEPTION_ILLEGAL_INSTRUCTION: u32 = 0xC000001D;
    pub const CONTEXT_FULL: u32 = 0x10000B;
    pub const STARTF_USESTDHANDLES: u32 = 0x00000100;
    pub const STARTF_USESHOWWINDOW: u32 = 0x00000001;
    pub const SW_HIDE: u16 = 0;
    pub const GENERIC_WRITE: u32 = 0x40000000;
    pub const FILE_SHARE_READ: u32 = 0x00000001;
    pub const FILE_SHARE_WRITE: u32 = 0x00000002;
    pub const CREATE_ALWAYS: u32 = 2;
    pub const FILE_ATTRIBUTE_NORMAL: u32 = 0x00000080;

    #[repr(C)]
    pub struct STARTUPINFOW {
        pub cb: u32, pub reserved: usize, pub desktop: usize, pub title: usize,
        pub x: u32, pub y: u32, pub w: u32, pub h: u32,
        pub xcnt: u32, pub ycnt: u32, pub fill_attr: u32, pub flags: u32,
        pub show_window: u16, pub reserved2: u16, pub reserved3: usize,
        pub stdin: usize, pub stdout: usize, pub stderr: usize,
    }

    #[repr(C)]
    pub struct PROCESS_INFORMATION {
        pub process: usize,
        pub thread: usize,
        pub pid: u32,
        pub tid: u32,
    }

    #[repr(C)]
    pub struct SECURITY_ATTRIBUTES {
        pub n_length: u32,
        pub lp_security_descriptor: usize,
        pub b_inherit_handle: i32,
    }

    #[repr(C)]
    pub struct DEBUG_EVENT {
        pub event_code: u32,
        pub pid: u32,
        pub tid: u32,
        pub _padding: u32,
        pub u: [u8; 160],
    }

    #[repr(C, align(16))]
    pub struct CONTEXT {
        pub p1home: u64, pub p2home: u64, pub p3home: u64, pub p4home: u64,
        pub p5home: u64, pub p6home: u64,
        pub context_flags: u32, pub mxcsr: u32,
        pub seg_cs: u16, pub seg_ds: u16, pub seg_es: u16, pub seg_fs: u16, pub seg_gs: u16, pub seg_ss: u16,
        pub eflags: u32, pub dr0: u64, pub dr1: u64, pub dr2: u64, pub dr3: u64, pub dr6: u64, pub dr7: u64,
        pub rax: u64, pub rcx: u64, pub rdx: u64, pub rbx: u64, pub rsp: u64, pub rbp: u64,
        pub rsi: u64, pub rdi: u64, pub r8: u64, pub r9: u64, pub r10: u64, pub r11: u64,
        pub r12: u64, pub r13: u64, pub r14: u64, pub r15: u64,
        pub rip: u64,
        pub flt_save: [u8; 512],
        pub vec_reg: [u8; 256],
        pub vec_ctrl: u64,
        pub debug_ctrl: u64, pub last_branch_to: u64, pub last_branch_from: u64,
        pub last_excp_to: u64, pub last_excp_from: u64,
    }
}

struct SourceMapEntry { offset: usize, line: usize }

struct VarLocationEntry {
    name: String,
    func_name: String,
    stack_offset: i32,
    struct_name: Option<String>,
    fields: Vec<StructFieldInfo>,
}

struct StructFieldInfo {
    name: String,
    index: u32,
    ty_name: String,
}

struct BreakpointInfo {
    address: u64,
    original_byte: u8,
    line: usize,
}

struct DebugSession {
    running: bool,
    paused: bool,
    current_line: usize,
    exit_code: Option<i32>,
    process_handle: usize,
    thread_handle: usize,
    pid: u32,
    tid: u32,
    image_base: u64,
    source_map: Vec<SourceMapEntry>,
    var_locations: Vec<VarLocationEntry>,
    breakpoints: HashMap<usize, BreakpointInfo>,
    pending_bp_restore: Option<u64>,
    stdout_path: String,
    stderr_path: String,
    stdout_offset: usize,
    stderr_offset: usize,
}

static SESSION: std::sync::LazyLock<Arc<Mutex<Option<DebugSession>>>> =
    std::sync::LazyLock::new(|| Arc::new(Mutex::new(None)));

static BREAKPOINT_LINES: std::sync::LazyLock<Arc<Mutex<Vec<usize>>>> =
    std::sync::LazyLock::new(|| Arc::new(Mutex::new(Vec::new())));

#[cfg(windows)]
fn create_inherited_output_file(path: &str) -> Result<usize, String> {
    let mut sa = win::SECURITY_ATTRIBUTES {
        n_length: std::mem::size_of::<win::SECURITY_ATTRIBUTES>() as u32,
        lp_security_descriptor: 0,
        b_inherit_handle: 1,
    };
    let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    let handle = unsafe {
        win::CreateFileW(
            wide.as_ptr(),
            win::GENERIC_WRITE,
            win::FILE_SHARE_READ | win::FILE_SHARE_WRITE,
            &mut sa,
            win::CREATE_ALWAYS,
            win::FILE_ATTRIBUTE_NORMAL,
            0,
        )
    };
    if handle == 0 || handle == usize::MAX {
        Err(format!("CreateFileW failed: {}", path))
    } else {
        Ok(handle)
    }
}

fn read_output_delta(path: &str, last_offset: &mut usize) -> String {
    let bytes = match std::fs::read(path) {
        Ok(v) => v,
        Err(_) => return String::new(),
    };
    if *last_offset >= bytes.len() {
        return String::new();
    }
    let slice = &bytes[*last_offset..];
    *last_offset = bytes.len();
    String::from_utf8_lossy(slice).to_string()
}

fn read_debug_output(session: &mut DebugSession) -> (String, String) {
    let stdout = read_output_delta(&session.stdout_path, &mut session.stdout_offset);
    let stderr = read_output_delta(&session.stderr_path, &mut session.stderr_offset);
    (stdout, stderr)
}

#[cfg(windows)]
fn read_u64_at(process: usize, addr: u64) -> Option<u64> {
    let mut value: u64 = 0;
    let mut read_bytes = 0usize;
    let ok = unsafe {
        win::ReadProcessMemory(process, addr, &mut value as *mut u64 as *mut u8, 8, &mut read_bytes)
    };
    if ok != 0 && read_bytes == 8 {
        Some(value)
    } else {
        None
    }
}

#[cfg(windows)]
fn read_c_string_at(process: usize, addr: u64, max_len: usize) -> Option<String> {
    if addr == 0 {
        return Some(String::new());
    }
    let mut buf = Vec::new();
    let mut offset = 0u64;
    while buf.len() < max_len {
        let mut byte = 0u8;
        let mut read_bytes = 0usize;
        let ok = unsafe {
            win::ReadProcessMemory(process, addr + offset, &mut byte as *mut u8, 1, &mut read_bytes)
        };
        if ok == 0 || read_bytes != 1 {
            break;
        }
        if byte == 0 {
            break;
        }
        buf.push(byte);
        offset += 1;
    }
    Some(String::from_utf8_lossy(&buf).to_string())
}

pub fn handle_debug_request(endpoint: &str, body: &str) -> String {
    if endpoint.contains("/api/debug/start") {
        #[derive(serde::Deserialize)]
        struct Req { exe_path: String, map_path: String, vars_path: Option<String> }
        match serde_json::from_str::<Req>(body) {
            Ok(r) => start_debug(&r.exe_path, &r.map_path, r.vars_path.as_deref()),
            Err(e) => json_resp(400, &serde_json::json!({"error": e.to_string()}).to_string()),
        }
    } else if endpoint.contains("/api/debug/stop") {
        stop_debug()
    } else if endpoint.contains("/api/debug/continue") {
        continue_debug()
    } else if endpoint.contains("/api/debug/step_asm") {
        step_asm()
    } else if endpoint.contains("/api/debug/step") {
        step_debug()
    } else if endpoint.contains("/api/debug/breakpoint") {
        #[derive(serde::Deserialize)]
        struct Req { line: usize, enabled: bool }
        match serde_json::from_str::<Req>(body) {
            Ok(r) => set_breakpoint(r.line, r.enabled),
            Err(e) => json_resp(400, &serde_json::json!({"error": e.to_string()}).to_string()),
        }
    } else if endpoint.contains("/api/debug/state") {
        get_state()
    } else {
        json_resp(404, "{\"error\":\"unknown debug endpoint\"}")
    }
}

fn start_debug(exe_path: &str, map_path: &str, vars_path: Option<&str>) -> String {
    #[cfg(not(windows))]
    return json_resp(500, "{\"error\":\"debug only on windows\"}");

    #[cfg(windows)]
    {
        // Load source map (skip line=0 entries from global init code)
        let mut source_map = Vec::new();
        if let Ok(content) = std::fs::read_to_string(map_path) {
            if let Ok(entries) = serde_json::from_str::<Vec<serde_json::Value>>(&content) {
                for e in entries {
                    if let (Some(off), Some(line)) = (e["offset"].as_u64(), e["line"].as_u64()) {
                        if line > 0 {
                            source_map.push(SourceMapEntry { offset: off as usize, line: line as usize });
                        }
                    }
                }
            }
        }
        source_map.sort_by_key(|e| e.offset);

        // Load variable locations
        let mut var_locations = Vec::new();
        let vp = vars_path.unwrap_or_else(|| {
            // Default: same directory as map, with .vars extension
            ""
        });
        let vars_file = if vp.is_empty() {
            map_path.replace(".map", ".vars")
        } else {
            vp.to_string()
        };
        if let Ok(content) = std::fs::read_to_string(&vars_file) {
            if let Ok(entries) = serde_json::from_str::<Vec<serde_json::Value>>(&content) {
                for e in entries {
                    if let (Some(name), Some(func), Some(offset)) =
                        (e["name"].as_str(), e["func"].as_str(), e["offset"].as_i64())
                    {
                        var_locations.push(VarLocationEntry {
                            name: name.to_string(),
                            func_name: func.to_string(),
                            stack_offset: offset as i32,
                            struct_name: e["struct_name"].as_str().map(|s| s.to_string()),
                            fields: e["fields"]
                                .as_array()
                                .map(|arr| {
                                    arr.iter()
                                        .filter_map(|f| {
                                            Some(StructFieldInfo {
                                                name: f["name"].as_str()?.to_string(),
                                                index: f["index"].as_u64()? as u32,
                                                ty_name: f["ty"].as_str()?.to_string(),
                                            })
                                        })
                                        .collect()
                                })
                                .unwrap_or_default(),
                        });
                    }
                }
            }
        }

        // Redirect stdout/stderr to temp files so the IDE can stream output while debugging.
        let base = std::env::temp_dir().join("longc_output");
        let _ = std::fs::create_dir_all(&base);
        let name = std::path::Path::new(exe_path)
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "debuggee".to_string());
        let stdout_path = base.join(format!("{}.debug.stdout.log", name));
        let stderr_path = base.join(format!("{}.debug.stderr.log", name));
        let _ = std::fs::write(&stdout_path, []);
        let _ = std::fs::write(&stderr_path, []);
        let stdout_handle = match create_inherited_output_file(&stdout_path.to_string_lossy()) {
            Ok(h) => h,
            Err(e) => return json_resp(500, &serde_json::json!({"error": e}).to_string()),
        };
        let stderr_handle = match create_inherited_output_file(&stderr_path.to_string_lossy()) {
            Ok(h) => h,
            Err(e) => {
                unsafe { win::CloseHandle(stdout_handle); }
                return json_resp(500, &serde_json::json!({"error": e}).to_string());
            }
        };

        // Create process with debugger attached.
        let wide_path: Vec<u16> = exe_path.encode_utf16().chain(std::iter::once(0)).collect();
        let mut si: win::STARTUPINFOW = unsafe { std::mem::zeroed() };
        si.cb = std::mem::size_of::<win::STARTUPINFOW>() as u32;
        si.flags = win::STARTF_USESTDHANDLES | win::STARTF_USESHOWWINDOW;
        si.show_window = win::SW_HIDE;
        si.stdout = stdout_handle;
        si.stderr = stderr_handle;
        let mut pi: win::PROCESS_INFORMATION = unsafe { std::mem::zeroed() };

        let ok = unsafe {
            win::CreateProcessW(
                wide_path.as_ptr(), std::ptr::null_mut(), 0, 0, 1,
                win::DEBUG_ONLY_THIS_PROCESS | win::CREATE_NO_WINDOW,
                0, 0, &mut si, &mut pi,
            )
        };
        unsafe {
            win::CloseHandle(stdout_handle);
            win::CloseHandle(stderr_handle);
        }

        if ok == 0 {
            return json_resp(500, &serde_json::json!({"error": "CreateProcess failed"}).to_string());
        }

        // Wait for initial debug events to get image base
        let mut image_base: u64 = 0x140000000; // default for Win64 PE
        let mut initial_bp_hit = false;

        loop {
            let mut event: win::DEBUG_EVENT = unsafe { std::mem::zeroed() };
            let got = unsafe { win::WaitForDebugEvent(&mut event, 1000) };
            if got == 0 { break; }

            match event.event_code {
                3 => { // CREATE_PROCESS_DEBUG_EVENT
                    // lpBaseOfImage is at offset 24 in CREATE_PROCESS_DEBUG_INFO
                    // (after hFile[8] + hProcess[8] + hThread[8])
                    image_base = u64::from_le_bytes(event.u[24..32].try_into().unwrap_or([0;8]));
                    if image_base == 0 { image_base = 0x140000000; }
                }
                1 => { // EXCEPTION_DEBUG_EVENT
                    let code = u32::from_le_bytes(event.u[0..4].try_into().unwrap_or([0;4]));
                    if code == win::EXCEPTION_BREAKPOINT {
                        initial_bp_hit = true;
                        unsafe { win::ContinueDebugEvent(event.pid, event.tid, win::DBG_CONTINUE); }
                        break;
                    }
                }
                _ => {}
            }
            unsafe { win::ContinueDebugEvent(event.pid, event.tid, win::DBG_CONTINUE); }
        }

        let text_rva: u64 = 0x1000;

        // Set breakpoints
        let bp_lines = BREAKPOINT_LINES.lock().unwrap().clone();
        let mut breakpoints = HashMap::new();
        let mut bp_info = Vec::new();
        eprintln!("[DEBUG] image_base=0x{:X}, text_rva=0x{:X}", image_base, text_rva);
        eprintln!("[DEBUG] source_map has {} entries", source_map.len());
        for e in &source_map {
            eprintln!("[DEBUG]   offset={} line={}", e.offset, e.line);
        }
        for &line in &bp_lines {
            if let Some(entry) = source_map.iter().find(|e| e.line == line) {
                let addr = image_base + text_rva + entry.offset as u64;
                let mut orig: u8 = 0;
                let mut rw = 0usize;
                let read_ok = unsafe {
                    win::ReadProcessMemory(pi.process, addr, &mut orig, 1, &mut rw)
                };
                let int3: u8 = 0xCC;
                let write_ok = unsafe {
                    win::WriteProcessMemory(pi.process, addr, &int3, 1, &mut rw)
                };
                eprintln!("[DEBUG] BP line={} addr=0x{:X} orig=0x{:02X} read={} write={}", line, addr, orig, read_ok, write_ok);
                bp_info.push(format!("line={} addr=0x{:X} orig=0x{:02X} ok={}/{}", line, addr, orig, read_ok, write_ok));
                breakpoints.insert(line, BreakpointInfo { address: addr, original_byte: orig, line });
            } else {
                eprintln!("[DEBUG] BP line={} NOT FOUND in source map!", line);
                bp_info.push(format!("line={} NOT_IN_MAP", line));
            }
        }

        let first_line = source_map.first().map(|e| e.line).unwrap_or(1);
        let session = DebugSession {
            running: true, paused: !bp_lines.is_empty(),
            current_line: first_line, exit_code: None,
            process_handle: pi.process, thread_handle: pi.thread,
            pid: pi.pid, tid: pi.tid, image_base,
            source_map, var_locations, breakpoints, pending_bp_restore: None,
            stdout_path: stdout_path.to_string_lossy().to_string(),
            stderr_path: stderr_path.to_string_lossy().to_string(),
            stdout_offset: 0,
            stderr_offset: 0,
        };

        *SESSION.lock().unwrap() = Some(session);

        // If no breakpoints, just let it run
        if bp_lines.is_empty() {
            return json_resp(200, &serde_json::json!({
                "success": true, "paused": false, "message": "running (no breakpoints set)",
                "image_base": format!("0x{:X}", image_base), "bp_info": bp_info,
            }).to_string());
        }

        // Continue to first breakpoint
        let result = wait_for_breakpoint();
        // Inject bp_info into the response
        if let Ok(mut val) = serde_json::from_str::<serde_json::Value>(&result) {
            val["bp_info"] = serde_json::json!(bp_info);
            val["image_base"] = serde_json::json!(format!("0x{:X}", image_base));
            return json_resp(200, &val.to_string());
        }
        json_resp(200, &result)
    }
}

#[cfg(windows)]
fn wait_for_breakpoint() -> String {
    let mut session_guard = SESSION.lock().unwrap();
    let session = match session_guard.as_mut() {
        Some(s) => s,
        None => return serde_json::json!({"error": "no session"}).to_string(),
    };

    // Continue the process
    unsafe { win::ContinueDebugEvent(session.pid, session.tid, win::DBG_CONTINUE); }

    loop {
        let mut event: win::DEBUG_EVENT = unsafe { std::mem::zeroed() };
        let got = unsafe { win::WaitForDebugEvent(&mut event, 3000) };
        if got == 0 {
            session.paused = false;
            return serde_json::json!({"running": true, "paused": false, "timeout": true}).to_string();
        }

        session.tid = event.tid;

        match event.event_code {
            1 => { // EXCEPTION_DEBUG_EVENT
                let code = u32::from_le_bytes(event.u[0..4].try_into().unwrap_or([0;4]));
                // Read RIP from thread context (most reliable way to get exception address)
                let mut dbg_ctx: win::CONTEXT = unsafe { std::mem::zeroed() };
                dbg_ctx.context_flags = win::CONTEXT_FULL;
                unsafe { win::GetThreadContext(session.thread_handle, &mut dbg_ctx); }
                let addr = if code == win::EXCEPTION_BREAKPOINT {
                    dbg_ctx.rip - 1 // INT3 advances RIP by 1
                } else {
                    dbg_ctx.rip
                };
                eprintln!("[DEBUG] exception code=0x{:X} addr=0x{:X} RIP=0x{:X}", code, addr, dbg_ctx.rip);

                if code == win::EXCEPTION_BREAKPOINT {
                    // Check if this is one of OUR breakpoints
                    let is_our_bp = session.breakpoints.values().any(|bp| bp.address == addr);
                    if !is_our_bp {
                        // System breakpoint (DLL load, ntdll, etc.) — skip it
                        eprintln!("[DEBUG] system breakpoint at 0x{:X}, skipping", addr);
                        unsafe { win::ContinueDebugEvent(event.pid, event.tid, win::DBG_CONTINUE); }
                        continue;
                    }

                    let text_rva: u64 = 0x1000;
                    let offset = addr.wrapping_sub(session.image_base + text_rva) as usize;
                    let mut best_line = 0;
                    for entry in &session.source_map {
                        if entry.offset <= offset { best_line = entry.line; }
                    }

                    // Restore original byte and rewind RIP
                    for (_, bp) in &session.breakpoints {
                        if bp.address == addr {
                            let mut written = 0usize;
                            unsafe {
                                win::WriteProcessMemory(session.process_handle, addr, &bp.original_byte, 1, &mut written);
                            }
                            let mut ctx: win::CONTEXT = unsafe { std::mem::zeroed() };
                            ctx.context_flags = win::CONTEXT_FULL;
                            unsafe {
                                win::GetThreadContext(session.thread_handle, &mut ctx);
                                ctx.rip = addr;
                                win::SetThreadContext(session.thread_handle, &ctx);
                            }
                            session.pending_bp_restore = Some(addr);
                            break;
                        }
                    }

                    session.paused = true;
                    session.current_line = if best_line > 0 { best_line } else { session.current_line };

                    let variables = read_variables(session);
                    let stack_trace = get_call_stack(session);
                    let (stdout, stderr) = read_debug_output(session);
                    return serde_json::json!({
                        "paused": true, "line": session.current_line, "offset": offset,
                        "variables": variables, "stack_trace": stack_trace,
                        "stdout": stdout, "stderr": stderr,
                    }).to_string();
                } else if code == win::EXCEPTION_SINGLE_STEP {
                    let text_rva: u64 = 0x1000;
                    let offset = addr.wrapping_sub(session.image_base + text_rva) as usize;
                    let mut best_line = 0;
                    for entry in &session.source_map {
                        if entry.offset <= offset { best_line = entry.line; }
                    }

                    session.paused = true;
                    session.current_line = if best_line > 0 { best_line } else { session.current_line };

                    let variables = read_variables(session);
                    let stack_trace = get_call_stack(session);
                    let (stdout, stderr) = read_debug_output(session);
                    return serde_json::json!({
                        "paused": true, "line": session.current_line, "offset": offset,
                        "variables": variables, "stack_trace": stack_trace,
                        "stdout": stdout, "stderr": stderr,
                    }).to_string();
                } else {
                    // Crash exception — report to frontend
                    let exc_name = match code {
                        win::EXCEPTION_ACCESS_VIOLATION => "访问违规 (Access Violation)",
                        win::EXCEPTION_INT_DIVIDE_BY_ZERO => "除零错误 (Divide by Zero)",
                        win::EXCEPTION_STACK_OVERFLOW => "栈溢出 (Stack Overflow)",
                        win::EXCEPTION_ILLEGAL_INSTRUCTION => "非法指令 (Illegal Instruction)",
                        _ => "未知异常",
                    };
                    let is_fatal = code == win::EXCEPTION_ACCESS_VIOLATION
                        || code == win::EXCEPTION_INT_DIVIDE_BY_ZERO
                        || code == win::EXCEPTION_STACK_OVERFLOW
                        || code == win::EXCEPTION_ILLEGAL_INSTRUCTION;

                    if is_fatal {
                        let text_rva: u64 = 0x1000;
                        let offset = addr.wrapping_sub(session.image_base + text_rva) as usize;
                        let mut crash_line = session.current_line;
                        for entry in &session.source_map {
                            if entry.offset <= offset { crash_line = entry.line; }
                        }

                        // Read registers
                        let mut ctx: win::CONTEXT = unsafe { std::mem::zeroed() };
                        ctx.context_flags = win::CONTEXT_FULL;
                        unsafe { win::GetThreadContext(session.thread_handle, &mut ctx); }

                        // Walk stack for call trace (simple: read return addresses from stack)
                        let mut stack_trace = Vec::new();
                        let mut rbp = ctx.rbp;
                        for _ in 0..10 {
                            if rbp == 0 { break; }
                            let mut ret_addr: u64 = 0;
                            let mut read_bytes = 0usize;
                            let ok = unsafe {
                                win::ReadProcessMemory(session.process_handle, rbp + 8,
                                    &mut ret_addr as *mut u64 as *mut u8, 8, &mut read_bytes)
                            };
                            if ok == 0 || ret_addr == 0 { break; }
                            let frame_off = ret_addr.wrapping_sub(session.image_base + text_rva) as usize;
                            let mut frame_line = 0;
                            for entry in &session.source_map {
                                if entry.offset <= frame_off { frame_line = entry.line; }
                            }
                            if frame_line > 0 {
                                stack_trace.push(serde_json::json!({
                                    "line": frame_line,
                                    "address": format!("0x{:X}", ret_addr),
                                }));
                            }
                            // Read next rbp
                            let mut next_rbp: u64 = 0;
                            let ok2 = unsafe {
                                win::ReadProcessMemory(session.process_handle, rbp,
                                    &mut next_rbp as *mut u64 as *mut u8, 8, &mut read_bytes)
                            };
                            if ok2 == 0 || next_rbp == 0 || next_rbp == rbp { break; }
                            rbp = next_rbp;
                        }

                        session.paused = true;
                        session.current_line = crash_line;

                        let (stdout, stderr) = read_debug_output(session);
                        return serde_json::json!({
                            "exception": true,
                            "exception_name": exc_name,
                            "exception_code": format!("0x{:08X}", code),
                            "line": crash_line,
                            "address": format!("0x{:X}", addr),
                            "rip": format!("0x{:X}", ctx.rip),
                            "rax": ctx.rax, "rcx": ctx.rcx, "rdx": ctx.rdx,
                            "rsp": format!("0x{:X}", ctx.rsp),
                            "rbp": format!("0x{:X}", ctx.rbp),
                            "stack_trace": stack_trace,
                            "stdout": stdout, "stderr": stderr,
                        }).to_string();
                    }

                    unsafe { win::ContinueDebugEvent(event.pid, event.tid, win::DBG_EXCEPTION_NOT_HANDLED); }
                    continue;
                }
            }
            5 => { // EXIT_PROCESS_DEBUG_EVENT
                let code = u32::from_le_bytes(event.u[0..4].try_into().unwrap_or([0;4]));
                session.running = false;
                session.paused = false;
                session.exit_code = Some(code as i32);
                unsafe { win::ContinueDebugEvent(event.pid, event.tid, win::DBG_CONTINUE); }
                let (stdout, stderr) = read_debug_output(session);
                return serde_json::json!({
                    "finished": true, "code": code, "stdout": stdout, "stderr": stderr,
                }).to_string();
            }
            _ => {
                unsafe { win::ContinueDebugEvent(event.pid, event.tid, win::DBG_CONTINUE); }
            }
        }
    }
}

fn continue_debug() -> String {
    #[cfg(not(windows))]
    return json_resp(200, "{\"error\":\"not windows\"}");

    #[cfg(windows)]
    {
        let mut session_guard = SESSION.lock().unwrap();
        let session = match session_guard.as_mut() {
            Some(s) => s,
            None => return json_resp(400, "{\"error\":\"no debug session\"}"),
        };

        if !session.running {
            return json_resp(200, &serde_json::json!({"finished": true, "code": session.exit_code}).to_string());
        }

        // Re-set breakpoint if we restored one (using single-step trap)
        if let Some(bp_addr) = session.pending_bp_restore.take() {
            // Enable single-step (TF flag) to re-inject breakpoint after one instruction
            let mut ctx: win::CONTEXT = unsafe { std::mem::zeroed() };
            ctx.context_flags = win::CONTEXT_FULL;
            unsafe {
                win::GetThreadContext(session.thread_handle, &mut ctx);
                ctx.eflags |= 0x100; // TF = Trap Flag
                win::SetThreadContext(session.thread_handle, &ctx);
            }

            // Continue single step
            unsafe { win::ContinueDebugEvent(session.pid, session.tid, win::DBG_CONTINUE); }

            // Wait for single-step exception
            let mut event: win::DEBUG_EVENT = unsafe { std::mem::zeroed() };
            let got = unsafe { win::WaitForDebugEvent(&mut event, 2000) };
            if got != 0 && event.event_code == 1 {
                // Re-inject INT3 at the breakpoint
                for (_, bp) in &session.breakpoints {
                    if bp.address == bp_addr {
                        let int3: u8 = 0xCC;
                        let mut written = 0usize;
                        unsafe {
                            win::WriteProcessMemory(session.process_handle, bp_addr, &int3, 1, &mut written);
                        }
                        break;
                    }
                }
                session.tid = event.tid;
            }
        }

        drop(session_guard);

        let result = wait_for_breakpoint();
        json_resp(200, &result)
    }
}

#[cfg(windows)]
fn resolve_current_func(source_map: &[SourceMapEntry], func_offsets: &[(String, usize)], image_base: u64, rip: u64) -> String {
    let text_rva: u64 = 0x1000;
    let offset = rip.wrapping_sub(image_base + text_rva) as usize;
    let mut best_func = String::new();
    for (name, off) in func_offsets {
        if *off <= offset { best_func = name.clone(); }
    }
    let _ = source_map; // used only for signature consistency
    best_func
}

#[cfg(windows)]
fn read_variables(session: &DebugSession) -> Vec<serde_json::Value> {
    let mut ctx: win::CONTEXT = unsafe { std::mem::zeroed() };
    ctx.context_flags = win::CONTEXT_FULL;
    unsafe { win::GetThreadContext(session.thread_handle, &mut ctx); }

    let mut vars = Vec::new();
    for vloc in &session.var_locations {
        let addr = (ctx.rbp as i64 + vloc.stack_offset as i64) as u64;
        let mut value: i64 = 0;
        let mut read_bytes = 0usize;
        let ok = unsafe {
            win::ReadProcessMemory(
                session.process_handle, addr,
                &mut value as *mut i64 as *mut u8, 8, &mut read_bytes,
            )
        };
        if ok != 0 {
            if let Some(struct_name) = &vloc.struct_name {
                let ptr = value as u64;
                let mut fields = serde_json::Map::new();
                if ptr != 0 {
                    for field in &vloc.fields {
                        let field_addr = ptr + ((field.index as u64) * 8);
                        if let Some(raw) = read_u64_at(session.process_handle, field_addr) {
                            let display = if field.ty_name == "字符串" {
                                match read_c_string_at(session.process_handle, raw, 4096) {
                                    Some(s) => serde_json::json!({
                                        "value": s,
                                        "hex": format!("0x{:X}", raw),
                                        "kind": "string",
                                    }),
                                    None => serde_json::json!({
                                        "value": format!("0x{:X}", raw),
                                        "hex": format!("0x{:X}", raw),
                                        "kind": "string_ptr",
                                    }),
                                }
                            } else {
                                serde_json::json!({
                                    "value": raw as i64,
                                    "hex": format!("0x{:X}", raw),
                                    "kind": "number",
                                })
                            };
                            fields.insert(field.name.clone(), display);
                        }
                    }
                }
                vars.push(serde_json::json!({
                    "name": vloc.name,
                    "func": vloc.func_name,
                    "value": value,
                    "hex": format!("0x{:X}", value),
                    "struct_name": struct_name,
                    "fields": fields,
                }));
            } else {
                vars.push(serde_json::json!({
                    "name": vloc.name,
                    "func": vloc.func_name,
                    "value": value,
                    "hex": format!("0x{:X}", value),
                }));
            }
        }
    }
    vars
}

#[cfg(windows)]
fn get_call_stack(session: &DebugSession) -> Vec<serde_json::Value> {
    let mut ctx: win::CONTEXT = unsafe { std::mem::zeroed() };
    ctx.context_flags = win::CONTEXT_FULL;
    unsafe { win::GetThreadContext(session.thread_handle, &mut ctx); }

    let text_rva: u64 = 0x1000;
    let mut stack_trace = Vec::new();

    // Current frame
    let current_line = resolve_line(&session.source_map, session.image_base, ctx.rip);
    if current_line > 0 {
        stack_trace.push(serde_json::json!({
            "line": current_line,
            "address": format!("0x{:X}", ctx.rip),
        }));
    }

    // Walk RBP chain
    let mut rbp = ctx.rbp;
    for _ in 0..10 {
        if rbp == 0 { break; }
        let mut ret_addr: u64 = 0;
        let mut read_bytes = 0usize;
        let ok = unsafe {
            win::ReadProcessMemory(session.process_handle, rbp + 8,
                &mut ret_addr as *mut u64 as *mut u8, 8, &mut read_bytes)
        };
        if ok == 0 || ret_addr == 0 { break; }
        let frame_line = resolve_line(&session.source_map, session.image_base, ret_addr);
        if frame_line > 0 {
            stack_trace.push(serde_json::json!({
                "line": frame_line,
                "address": format!("0x{:X}", ret_addr),
            }));
        }
        let mut next_rbp: u64 = 0;
        let ok2 = unsafe {
            win::ReadProcessMemory(session.process_handle, rbp,
                &mut next_rbp as *mut u64 as *mut u8, 8, &mut read_bytes)
        };
        if ok2 == 0 || next_rbp == 0 || next_rbp == rbp { break; }
        rbp = next_rbp;
    }
    stack_trace
}

fn resolve_line(source_map: &[SourceMapEntry], image_base: u64, rip: u64) -> usize {
    let text_rva: u64 = 0x1000;
    let code_start = image_base + text_rva;
    // RIP must be within our code section
    if rip < code_start {
        return 0;
    }
    let offset = (rip - code_start) as usize;
    // Must be within reasonable range of our code (last source map entry + margin)
    let max_offset = source_map.last().map(|e| e.offset).unwrap_or(0) + 0x10000;
    if offset > max_offset {
        return 0;
    }
    let mut best_line = 0;
    for entry in source_map {
        if entry.offset <= offset { best_line = entry.line; }
    }
    best_line
}

fn step_debug() -> String {
    #[cfg(not(windows))]
    return json_resp(200, "{\"error\":\"not windows\"}");

    #[cfg(windows)]
    {
        let mut session_guard = SESSION.lock().unwrap();
        let session = match session_guard.as_mut() {
            Some(s) if s.running => s,
            _ => return json_resp(400, "{\"error\":\"no running session\"}"),
        };

        let start_line = session.current_line;
        let mut temp_breakpoints: Vec<(u64, u8, usize)> = Vec::new();
        let text_rva: u64 = 0x1000;

        // 真正的源码级 Step Over:
        // 给“当前行之后的源码行”打临时断点，然后直接继续运行。
        // 这样不会钻进 HTTP/WinHTTP/运行时内部实现里。
        for entry in &session.source_map {
            if entry.line <= start_line {
                continue;
            }
            let addr = session.image_base + text_rva + entry.offset as u64;
            if session.breakpoints.values().any(|bp| bp.address == addr) {
                continue;
            }
            let mut orig: u8 = 0;
            let mut rw = 0usize;
            let read_ok = unsafe {
                win::ReadProcessMemory(session.process_handle, addr, &mut orig, 1, &mut rw)
            };
            if read_ok != 0 {
                let int3: u8 = 0xCC;
                let write_ok = unsafe {
                    win::WriteProcessMemory(session.process_handle, addr, &int3, 1, &mut rw)
                };
                if write_ok != 0 {
                    temp_breakpoints.push((addr, orig, entry.line));
                }
            }
        }

        if temp_breakpoints.is_empty() {
            drop(session_guard);
            return continue_debug();
        }

        // 如果当前停在用户断点上，先恢复原字节，这样继续执行时不会立刻再次断回自己。
        let restored_bp_addr = session.pending_bp_restore.take();
        if let Some(bp_addr) = restored_bp_addr {
            for bp in session.breakpoints.values() {
                if bp.address == bp_addr {
                    let mut rw = 0usize;
                    unsafe {
                        win::WriteProcessMemory(session.process_handle, bp_addr, &bp.original_byte, 1, &mut rw);
                    }
                    break;
                }
            }
        }

        unsafe { win::ContinueDebugEvent(session.pid, session.tid, win::DBG_CONTINUE); }

        loop {
            let mut event: win::DEBUG_EVENT = unsafe { std::mem::zeroed() };
            let got = unsafe { win::WaitForDebugEvent(&mut event, 5000) };
            if got == 0 {
                // 超时前恢复所有临时断点和原断点
                for (addr, orig, _) in &temp_breakpoints {
                    let mut rw = 0usize;
                    unsafe {
                        win::WriteProcessMemory(session.process_handle, *addr, orig, 1, &mut rw);
                    }
                }
                if let Some(bp_addr) = restored_bp_addr {
                    for bp in session.breakpoints.values() {
                        if bp.address == bp_addr {
                            let int3: u8 = 0xCC;
                            let mut rw = 0usize;
                            unsafe {
                                win::WriteProcessMemory(session.process_handle, bp_addr, &int3, 1, &mut rw);
                            }
                            break;
                        }
                    }
                }
                return json_resp(200, &serde_json::json!({"timeout": true}).to_string());
            }

            session.tid = event.tid;

            match event.event_code {
                5 => {
                    for (addr, orig, _) in &temp_breakpoints {
                        let mut rw = 0usize;
                        unsafe {
                            win::WriteProcessMemory(session.process_handle, *addr, orig, 1, &mut rw);
                        }
                    }
                    let code = u32::from_le_bytes(event.u[0..4].try_into().unwrap_or([0;4]));
                    session.running = false;
                    session.paused = false;
                    session.exit_code = Some(code as i32);
                    unsafe { win::ContinueDebugEvent(event.pid, event.tid, win::DBG_CONTINUE); }
                    return json_resp(200, &serde_json::json!({"finished": true, "code": code}).to_string());
                }
                1 => {
                    let exc_code = u32::from_le_bytes(event.u[0..4].try_into().unwrap_or([0;4]));
                    let mut ctx: win::CONTEXT = unsafe { std::mem::zeroed() };
                    ctx.context_flags = win::CONTEXT_FULL;
                    unsafe { win::GetThreadContext(session.thread_handle, &mut ctx); }

                    if exc_code == win::EXCEPTION_BREAKPOINT {
                        let addr = ctx.rip - 1;

                        if let Some((_, orig, line)) = temp_breakpoints.iter().find(|(a, _, _)| *a == addr) {
                            // 命中临时断点：恢复全部临时断点，并把当前 RIP 回退到断点位置
                            for (bp_addr, bp_orig, _) in &temp_breakpoints {
                                let mut rw = 0usize;
                                unsafe {
                                    win::WriteProcessMemory(session.process_handle, *bp_addr, bp_orig, 1, &mut rw);
                                }
                            }
                            if let Some(bp_addr) = restored_bp_addr {
                                for bp in session.breakpoints.values() {
                                    if bp.address == bp_addr {
                                        let int3: u8 = 0xCC;
                                        let mut rw = 0usize;
                                        unsafe {
                                            win::WriteProcessMemory(session.process_handle, bp_addr, &int3, 1, &mut rw);
                                        }
                                        break;
                                    }
                                }
                            }
                            let mut rw = 0usize;
                            unsafe {
                                win::WriteProcessMemory(session.process_handle, addr, orig, 1, &mut rw);
                                ctx.rip = addr;
                                win::SetThreadContext(session.thread_handle, &ctx);
                            }
                            session.paused = true;
                            session.current_line = *line;
                            let variables = read_variables(session);
                            let stack_trace = get_call_stack(session);
                            let (stdout, stderr) = read_debug_output(session);
                            return json_resp(200, &serde_json::json!({
                                "paused": true,
                                "line": session.current_line,
                                "rip": format!("0x{:X}", addr),
                                "rax": ctx.rax, "rcx": ctx.rcx, "rdx": ctx.rdx,
                                "rsp": format!("0x{:X}", ctx.rsp),
                                "variables": variables, "stack_trace": stack_trace,
                                "stdout": stdout, "stderr": stderr,
                            }).to_string());
                        }

                        if let Some(bp) = session.breakpoints.values().find(|bp| bp.address == addr) {
                            // 命中其他用户断点
                            for (bp_addr, bp_orig, _) in &temp_breakpoints {
                                let mut rw = 0usize;
                                unsafe {
                                    win::WriteProcessMemory(session.process_handle, *bp_addr, bp_orig, 1, &mut rw);
                                }
                            }
                            let mut rw = 0usize;
                            unsafe {
                                win::WriteProcessMemory(session.process_handle, addr, &bp.original_byte, 1, &mut rw);
                                ctx.rip = addr;
                                win::SetThreadContext(session.thread_handle, &ctx);
                            }
                            session.pending_bp_restore = Some(addr);
                            let line = resolve_line(&session.source_map, session.image_base, addr);
                            if line > 0 {
                                session.current_line = line;
                            }
                            session.paused = true;
                            let variables = read_variables(session);
                            let stack_trace = get_call_stack(session);
                            let (stdout, stderr) = read_debug_output(session);
                            return json_resp(200, &serde_json::json!({
                                "paused": true,
                                "line": session.current_line,
                                "rip": format!("0x{:X}", addr),
                                "rax": ctx.rax, "rcx": ctx.rcx, "rdx": ctx.rdx,
                                "rsp": format!("0x{:X}", ctx.rsp),
                                "variables": variables, "stack_trace": stack_trace,
                                "stdout": stdout, "stderr": stderr,
                            }).to_string());
                        }

                        // 系统断点，继续
                        unsafe { win::ContinueDebugEvent(event.pid, event.tid, win::DBG_CONTINUE); }
                        continue;
                    }

                    // 其他异常让程序自己处理；如果它最终跳到了下一行，后面的临时断点会接住
                    unsafe { win::ContinueDebugEvent(event.pid, event.tid, win::DBG_EXCEPTION_NOT_HANDLED); }
                    continue;
                }
                _ => {
                    unsafe { win::ContinueDebugEvent(event.pid, event.tid, win::DBG_CONTINUE); }
                    continue;
                }
            }
        }
    }
}

fn step_asm() -> String {
    #[cfg(not(windows))]
    return json_resp(200, "{\"error\":\"not windows\"}");

    #[cfg(windows)]
    {
        let mut session_guard = SESSION.lock().unwrap();
        let session = match session_guard.as_mut() {
            Some(s) if s.running => s,
            _ => return json_resp(400, "{\"error\":\"no running session\"}"),
        };

        let mut ctx: win::CONTEXT = unsafe { std::mem::zeroed() };
        ctx.context_flags = win::CONTEXT_FULL;
        unsafe {
            win::GetThreadContext(session.thread_handle, &mut ctx);
            ctx.eflags |= 0x100;
            win::SetThreadContext(session.thread_handle, &ctx);
        }

        unsafe { win::ContinueDebugEvent(session.pid, session.tid, win::DBG_CONTINUE); }

        let mut event: win::DEBUG_EVENT = unsafe { std::mem::zeroed() };
        let got = unsafe { win::WaitForDebugEvent(&mut event, 3000) };
        if got == 0 {
            return json_resp(200, &serde_json::json!({"timeout": true}).to_string());
        }

        session.tid = event.tid;

        if event.event_code == 5 {
            let code = u32::from_le_bytes(event.u[0..4].try_into().unwrap_or([0;4]));
            session.running = false;
            session.exit_code = Some(code as i32);
            unsafe { win::ContinueDebugEvent(event.pid, event.tid, win::DBG_CONTINUE); }
                    let (stdout, stderr) = read_debug_output(session);
                    return json_resp(200, &serde_json::json!({"finished": true, "code": code, "stdout": stdout, "stderr": stderr}).to_string());
        }

        let mut ctx2: win::CONTEXT = unsafe { std::mem::zeroed() };
        ctx2.context_flags = win::CONTEXT_FULL;
        unsafe { win::GetThreadContext(session.thread_handle, &mut ctx2); }

        let best_line = resolve_line(&session.source_map, session.image_base, ctx2.rip);
        if best_line > 0 { session.current_line = best_line; }
        session.paused = true;

        let variables = read_variables(session);
        let stack_trace = get_call_stack(session);
        json_resp(200, &serde_json::json!({
            "paused": true, "line": session.current_line, "rip": format!("0x{:X}", ctx2.rip),
            "rax": ctx2.rax, "rcx": ctx2.rcx, "rdx": ctx2.rdx, "rsp": format!("0x{:X}", ctx2.rsp),
            "variables": variables, "stack_trace": stack_trace,
        }).to_string())
    }
}

fn stop_debug() -> String {
    let mut session_guard = SESSION.lock().unwrap();
    if let Some(session) = session_guard.take() {
        #[cfg(windows)]
        unsafe {
            win::TerminateProcess(session.process_handle, 1);
            win::CloseHandle(session.process_handle);
            win::CloseHandle(session.thread_handle);
        }
    }
    json_resp(200, "{\"success\":true}")
}

fn set_breakpoint(line: usize, enabled: bool) -> String {
    let mut lines = BREAKPOINT_LINES.lock().unwrap();
    if enabled {
        if !lines.contains(&line) { lines.push(line); }
    } else {
        lines.retain(|&l| l != line);
    }

    // If there's an active session, inject/remove breakpoint live
    #[cfg(windows)]
    {
        let mut session_guard = SESSION.lock().unwrap();
        if let Some(session) = session_guard.as_mut() {
            if enabled {
                if let Some(entry) = session.source_map.iter().find(|e| e.line == line) {
                    let text_rva: u64 = 0x1000;
                    let addr = session.image_base + text_rva + entry.offset as u64;
                    let mut orig: u8 = 0;
                    let mut rw = 0usize;
                    unsafe {
                        win::ReadProcessMemory(session.process_handle, addr, &mut orig, 1, &mut rw);
                        let int3: u8 = 0xCC;
                        win::WriteProcessMemory(session.process_handle, addr, &int3, 1, &mut rw);
                    }
                    session.breakpoints.insert(line, BreakpointInfo { address: addr, original_byte: orig, line });
                }
            } else {
                if let Some(bp) = session.breakpoints.remove(&line) {
                    let mut rw = 0usize;
                    unsafe {
                        win::WriteProcessMemory(session.process_handle, bp.address, &bp.original_byte, 1, &mut rw);
                    }
                }
            }
        }
    }

    let count = lines.len();
    json_resp(200, &serde_json::json!({"success": true, "breakpoints": count}).to_string())
}

fn get_state() -> String {
    let session_guard = SESSION.lock().unwrap();
    let bp_lines = BREAKPOINT_LINES.lock().unwrap();

    if let Some(ref session) = *session_guard {
        json_resp(200, &serde_json::json!({
            "running": session.running, "paused": session.paused,
            "current_line": session.current_line, "exit_code": session.exit_code,
            "breakpoints": *bp_lines,
            "source_lines": session.source_map.iter().map(|e| e.line).collect::<Vec<_>>(),
        }).to_string())
    } else {
        json_resp(200, &serde_json::json!({
            "running": false, "paused": false, "current_line": 0,
            "breakpoints": *bp_lines,
        }).to_string())
    }
}

fn json_resp(status: u16, body: &str) -> String {
    let st = match status { 200 => "OK", 400 => "Bad Request", 404 => "Not Found", 500 => "Internal Server Error", _ => "Unknown" };
    format!("HTTP/1.1 {} {}\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type\r\nContent-Length: {}\r\n\r\n{}", status, st, body.len(), body)
}

use std::env;
use std::fs;
use std::path::Path;
use std::process;

use longc::codegen::{Target, OutputType, Subsystem};
use longc::Compiler;

fn main() {
    let args: Vec<String> = env::args().collect();

    if args.len() < 2 {
        print_usage();
        process::exit(1);
    }

    let mut source_file = None;
    let mut target_str = default_target();
    let mut output_file = None;
    let mut output_type = "exe".to_string();
    let mut subsystem = "console".to_string();
    let mut _debug = false;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--目标" | "--target" => {
                i += 1;
                if i < args.len() {
                    target_str = args[i].clone();
                }
            }
            "-o" | "--output" => {
                i += 1;
                if i < args.len() {
                    output_file = Some(args[i].clone());
                }
            }
            "--类型" | "--type" => {
                i += 1;
                if i < args.len() {
                    output_type = args[i].clone();
                }
            }
            "--帮助" | "--help" | "-h" => {
                print_usage();
                process::exit(0);
            }
            "--版本" | "--version" | "-v" => {
                println!("龙语言编译器 longc 版本 0.1.0");
                process::exit(0);
            }
            "--窗口" | "--gui" => {
                subsystem = "windows".to_string();
            }
            "--调试" | "--debug" => {
                _debug = true;
            }
            arg => {
                if source_file.is_none() {
                    source_file = Some(arg.to_string());
                } else {
                    eprintln!("错误：未知参数 '{}'", arg);
                    process::exit(1);
                }
            }
        }
        i += 1;
    }

    let source_file = match source_file {
        Some(f) => f,
        None => {
            eprintln!("错误：请指定源文件");
            print_usage();
            process::exit(1);
        }
    };

    let mut target = match Target::parse(&target_str) {
        Some(t) => t,
        None => {
            eprintln!("错误：不支持的目标平台 '{}'", target_str);
            eprintln!("支持的目标：x86_64-windows, x86-windows, x86_64-linux, x86-linux, arm64-android");
            process::exit(1);
        }
    };

    target.subsystem = match subsystem.as_str() {
        "windows" | "gui" => Subsystem::Windows,
        _ => Subsystem::Console,
    };

    target.output = match output_type.as_str() {
        "exe" => OutputType::Exe,
        "dll" => OutputType::Dll,
        "so" => OutputType::So,
        "lib" => OutputType::Lib,
        "a" => OutputType::StaticLib,
        "apk" => OutputType::Apk,
        other => {
            eprintln!("错误：不支持的输出类型 '{}'", other);
            process::exit(1);
        }
    };

    let source = match fs::read_to_string(&source_file) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("错误：无法读取文件 '{}': {}", source_file, e);
            process::exit(1);
        }
    };

    let compiler = Compiler::new(target.clone());
    match compiler.compile_source(&source, &source_file) {
        Ok(binary) => {
            let out_path = output_file.unwrap_or_else(|| {
                let stem = Path::new(&source_file)
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string();
                match target.output {
                    OutputType::Exe => {
                        if target.os == longc::codegen::TargetOS::Windows {
                            format!("{}.exe", stem)
                        } else {
                            stem
                        }
                    }
                    OutputType::Dll => format!("{}.dll", stem),
                    OutputType::So => format!("lib{}.so", stem),
                    OutputType::Lib => format!("{}.lib", stem),
                    OutputType::StaticLib => format!("lib{}.a", stem),
                    OutputType::Apk => format!("{}.apk", stem),
                }
            });

            if let Err(e) = fs::write(&out_path, &binary) {
                eprintln!("错误：无法写入文件 '{}': {}", out_path, e);
                process::exit(1);
            }

            println!("编译成功：{} ({} 字节)", out_path, binary.len());
        }
        Err(e) => {
            eprintln!("编译失败：{}", e);
            process::exit(1);
        }
    }
}

fn default_target() -> String {
    if cfg!(target_os = "windows") {
        if cfg!(target_arch = "x86_64") {
            "x86_64-windows".into()
        } else {
            "x86-windows".into()
        }
    } else if cfg!(target_os = "linux") {
        if cfg!(target_arch = "x86_64") {
            "x86_64-linux".into()
        } else if cfg!(target_arch = "aarch64") {
            "arm64-android".into()
        } else {
            "x86-linux".into()
        }
    } else {
        "x86_64-linux".into()
    }
}

fn print_usage() {
    println!("龙语言编译器 longc 版本 0.1.0");
    println!();
    println!("用法：longc <源文件.long> [选项]");
    println!();
    println!("选项：");
    println!("  --目标 <平台>      目标平台 (默认：当前平台)");
    println!("  --类型 <类型>      输出类型：exe, dll, so, lib, a, apk");
    println!("  -o <文件>          输出文件名");
    println!("  --帮助             显示帮助信息");
    println!("  --版本             显示版本号");
    println!();
    println!("支持的目标平台：");
    println!("  x86_64-windows    Windows 64位");
    println!("  x86-windows       Windows 32位");
    println!("  x86_64-linux      Linux 64位");
    println!("  x86-linux         Linux 32位");
    println!("  arm64-android     Android ARM64");
    println!();
    println!("示例：");
    println!("  longc 你好世界.long");
    println!("  longc 程序.long --目标 x86_64-windows -o hello.exe");
    println!("  longc 库.long --目标 x86_64-linux --类型 so");
}

use serde::{Deserialize, Serialize};
use std::path::Path;
use std::fs;

#[derive(Serialize, Deserialize, Clone)]
pub struct ProjectTemplate {
    pub id: String,
    pub name: String,
    pub description: String,
    pub platform: String,
}

pub fn get_templates() -> Vec<ProjectTemplate> {
    vec![
        ProjectTemplate { id: "win-控制台-x64".into(), name: "Windows 控制台 x64".into(), description: "64位控制台程序".into(), platform: "x86_64-windows".into() },
        ProjectTemplate { id: "win-控制台-x86".into(), name: "Windows 控制台 x86".into(), description: "32位控制台程序".into(), platform: "x86-windows".into() },
        ProjectTemplate { id: "win-窗口-x64".into(), name: "Windows 窗口 x64".into(), description: "64位GUI窗口程序(龙界面)".into(), platform: "x86_64-windows".into() },
        ProjectTemplate { id: "win-窗口-x86".into(), name: "Windows 窗口 x86".into(), description: "32位GUI窗口程序(龙界面)".into(), platform: "x86-windows".into() },
        ProjectTemplate { id: "win-动态库-x64".into(), name: "Windows DLL x64".into(), description: "64位动态链接库".into(), platform: "x86_64-windows".into() },
        ProjectTemplate { id: "win-动态库-x86".into(), name: "Windows DLL x86".into(), description: "32位动态链接库".into(), platform: "x86-windows".into() },
        ProjectTemplate { id: "win-静态库-x64".into(), name: "Windows 静态库 x64".into(), description: "64位静态库 (.lib)".into(), platform: "x86_64-windows".into() },
        ProjectTemplate { id: "linux-控制台-x64".into(), name: "Linux 控制台 x64".into(), description: "64位控制台程序".into(), platform: "x86_64-linux".into() },
        ProjectTemplate { id: "linux-控制台-x86".into(), name: "Linux 控制台 x86".into(), description: "32位控制台程序".into(), platform: "x86-linux".into() },
        ProjectTemplate { id: "linux-窗口-x64".into(), name: "Linux 窗口 x64".into(), description: "Linux GUI程序(龙界面)".into(), platform: "x86_64-linux".into() },
        ProjectTemplate { id: "linux-共享库-x64".into(), name: "Linux SO x64".into(), description: "64位共享库".into(), platform: "x86_64-linux".into() },
        ProjectTemplate { id: "android-应用".into(), name: "Android 应用".into(), description: "Android APK".into(), platform: "arm64-android".into() },
        ProjectTemplate { id: "android-共享库".into(), name: "Android SO".into(), description: "Android 共享库".into(), platform: "arm64-android".into() },
        ProjectTemplate { id: "跨平台-控制台".into(), name: "跨平台控制台".into(), description: "自适应目标平台".into(), platform: "auto".into() },
        ProjectTemplate { id: "跨平台-库".into(), name: "跨平台库".into(), description: "按目标平台输出".into(), platform: "auto".into() },
    ]
}

fn is_gui_template(template_id: &str) -> bool {
    template_id.contains("窗口")
}

fn is_dll_template(template_id: &str) -> bool {
    template_id.contains("动态库") || template_id.contains("共享库") || template_id.contains("静态库")
}

fn get_main_code(template_id: &str, name: &str) -> String {
    if is_gui_template(template_id) {
        format!(
            r#"// {} — 龙界面窗口程序
引入 龙界面

函数 主函数() {{
    变量 应用 = 界面_创建("{}", 800, 600)
    界面_主题(应用, 暗色主题)
    界面_字体(应用, "C:\\Windows\\Fonts\\msyh.ttc", 14.0)

    界面_标题栏(应用, "{}")

    变量 主面 = 界面_面板(应用, 0)
    界面_内边距(应用, 主面, 20.0, 20.0, 20.0, 20.0)
    界面_间距(应用, 主面, 12.0)

    界面_标题(应用, 主面, "欢迎使用{}")
    界面_文字(应用, 主面, "在此开始构建你的界面", 14.0)

    变量 btn = 界面_按钮(应用, 主面, "点击我", 样式_主要)
    界面_大小(应用, btn, 120.0, 36.0)

    界面_运行(应用)
}}
"#,
            name, name, name, name
        )
    } else if is_dll_template(template_id) {
        format!(
            r#"// {} — 动态库
模块 {}

公开 函数 初始化() -> 整数 {{
    返回 0
}}

公开 函数 版本() -> 字符串 {{
    返回 "0.1.0"
}}
"#,
            name, name
        )
    } else {
        "函数 主函数() {\n    输出行(\"你好，龙语言！\")\n}\n".to_string()
    }
}

fn get_dll_refs(template_id: &str) -> &str {
    if is_gui_template(template_id) {
        "动态库 = [\"longui.dll\"]"
    } else {
        "动态库 = []"
    }
}

fn find_runtime_dll(dll_name: &str) -> Option<std::path::PathBuf> {
    let mut search_dirs: Vec<std::path::PathBuf> = Vec::new();

    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            search_dirs.push(exe_dir.to_path_buf());
            let mut ancestor = exe_dir.to_path_buf();
            for _ in 0..5 {
                search_dirs.push(ancestor.join("runtime_c").join("longui"));
                search_dirs.push(ancestor.join("examples").join("完整项目"));
                search_dirs.push(ancestor.clone());
                if !ancestor.pop() { break; }
            }
        }
    }

    search_dirs.iter()
        .map(|d| d.join(dll_name))
        .find(|p| p.exists())
}

pub fn create_project(name: &str, template_id: &str, path: &str) -> Result<String, String> {
    let project_dir = Path::new(path).join(name);

    fs::create_dir_all(project_dir.join("源码"))
        .map_err(|e| format!("创建目录失败: {}", e))?;

    let dll_refs = get_dll_refs(template_id);
    let config = format!(
        "[项目]\n名称 = \"{}\"\n版本 = \"0.1.0\"\n类型 = \"{}\"\n入口 = \"源码/主程序.long\"\n\n[构建]\n优化等级 = 0\n调试信息 = true\n输出目录 = \"build\"\n\n[引用]\n{}\n",
        name, template_id, dll_refs
    );
    fs::write(project_dir.join("龙项目.toml"), config)
        .map_err(|e| format!("写入配置失败: {}", e))?;

    let main_code = get_main_code(template_id, name);
    fs::write(project_dir.join("源码").join("主程序.long"), main_code)
        .map_err(|e| format!("写入源码失败: {}", e))?;

    if is_gui_template(template_id) {
        let build_dir = project_dir.join("build");
        fs::create_dir_all(&build_dir).ok();

        if let Some(dll_src) = find_runtime_dll("longui.dll") {
            let _ = fs::copy(&dll_src, project_dir.join("longui.dll"));
            let _ = fs::copy(&dll_src, build_dir.join("longui.dll"));
        }
    }

    Ok(project_dir.to_string_lossy().to_string())
}

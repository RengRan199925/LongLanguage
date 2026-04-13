# LongStudio EXE 打包

在 `d:\r语言\dragon\long-studio` 目录下：

1. 运行 `build-ide.bat`
2. 或运行 `powershell -ExecutionPolicy Bypass -File .\build-ide.ps1`

脚本会执行：

- `npm install`
- `npm run build`
- `npm run tauri:build`

生成产物默认位于：

- `src-tauri\target\release\bundle\`

常见前置要求：

- 已安装 `Node.js`
- 已安装 `Rust / cargo`
- Windows 上已具备 Tauri 打包所需的 WebView2 / Visual Studio C++ 构建环境

如果已经装过前端依赖，可用：

- `powershell -ExecutionPolicy Bypass -File .\build-ide.ps1 -SkipNpmInstall`

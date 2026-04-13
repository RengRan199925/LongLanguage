# 龙界面 (LongUI) — 龙语言高性能自绘GUI库

## 概述

龙界面是龙语言的原生图形界面库，采用 **OpenGL GPU加速全自绘** 方式渲染所有控件。
不使用任何操作系统原生控件，实现跨平台一致的现代化界面体验。

## 特性

- **GPU加速**: OpenGL 3.3 Core / GLES 3.0，60fps流畅渲染
- **全自绘**: 圆角矩形、阴影、渐变、动画全部 GPU SDF 计算
- **CJK文字**: stb_truetype 矢量字体渲染，2048x2048 字形缓存图集
- **现代主题**: 内置暗色/亮色/紫韵三套主题
- **丰富控件**: 标题栏、按钮、输入框、开关、滑块、进度条、卡片、对话框、通知
- **弹性布局**: 垂直/水平布局，自动拉伸、对齐、间距
- **跨平台**: Windows (Win32+WGL) / Linux (X11+GLX) / Android (EGL)

## 构建

### 前置条件

1. 下载 stb 头文件（放入本目录）:

```bash
curl -o stb_truetype.h https://raw.githubusercontent.com/nothings/stb/master/stb_truetype.h
curl -o stb_image.h https://raw.githubusercontent.com/nothings/stb/master/stb_image.h
```

2. C 编译器: MSVC (Windows) / GCC (Linux)

### Windows (MSVC)

```bash
# 在 Visual Studio Developer Command Prompt 中:
build.bat
```

### Windows (CMake)

```bash
mkdir build && cd build
cmake .. -G "Visual Studio 17 2022"
cmake --build . --config Release
```

### Linux

```bash
mkdir build && cd build
cmake ..
make
```

## 文件结构

| 文件 | 说明 |
|------|------|
| `longui.h` | 公共头文件 (API定义) |
| `longui_internal.h` | 内部共享定义 |
| `longui_gl.h/c` | OpenGL 函数加载器 |
| `longui_renderer.c` | 2D渲染引擎 (SDF着色器) |
| `longui_text.c` | 文字引擎 (stb_truetype) |
| `longui_image.c` | 图片加载 (stb_image) |
| `longui_anim.c` | 动画引擎 (缓动函数) |
| `longui_app.c` | 应用层 (控件/布局/主题/事件) |
| `longui_platform_win32.c` | Windows 平台层 |
| `longui_platform_x11.c` | Linux 平台层 |
| `longui_platform_android.c` | Android 平台层 (桩) |

## 在龙语言中使用

```
引入 龙界面.核心
引入 龙界面.应用
引入 龙界面.控件.标题栏
引入 龙界面.控件.面板
引入 龙界面.控件.按钮
引入 龙界面.控件.通知
引入 龙界面.控件属性

函数 主函数() {
    变量 app = 创建应用("我的程序", 800, 600)
    设置主题(app, 暗色主题)
    加载字体(app, "字体.ttf", 14.0)

    标题栏(app, "我的程序")
    变量 主面 = 面板(app)

    变量 btn = 按钮(app, 主面, "点击我")
    btn.绑定点击(我的回调)

    运行(app)
}
```

## 渲染架构

所有形状通过 SDF (Signed Distance Field) 在 GPU fragment shader 中计算:
- 圆角矩形: `roundedBoxSDF()` 距离函数
- 阴影: 高斯衰减 `exp(-d²/2σ²)`
- 渐变: UV 坐标线性插值
- 文字: 纹理图集 + alpha 采样
- 抗锯齿: `smoothstep()` 边缘平滑

每帧批量提交所有四边形 (最多8192个)，单次 draw call 渲染。

@echo off
REM LongUI Build Script (Windows, MSVC)
REM
REM Prerequisites:
REM   1. Visual Studio or Build Tools with cl.exe in PATH
REM   2. Download stb headers:
REM      curl -o stb_truetype.h https://raw.githubusercontent.com/nothings/stb/master/stb_truetype.h
REM      curl -o stb_image.h https://raw.githubusercontent.com/nothings/stb/master/stb_image.h

echo === Building LongUI (longui.dll) ===

cl /nologo /O2 /W3 /DLONGUI_BUILD /DUNICODE /D_UNICODE ^
   /LD ^
   longui_gl.c ^
   longui_renderer.c ^
   longui_text.c ^
   longui_image.c ^
   longui_anim.c ^
   longui_app.c ^
   longui_platform_win32.c ^
   /Fe:longui.dll ^
   /link opengl32.lib gdi32.lib user32.lib dwmapi.lib kernel32.lib

if %ERRORLEVEL% EQU 0 (
    echo === Build successful: longui.dll ===
) else (
    echo === Build FAILED ===
    exit /b 1
)

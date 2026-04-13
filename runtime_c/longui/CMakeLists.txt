cmake_minimum_required(VERSION 3.15)
project(LongUI C)

set(CMAKE_C_STANDARD 11)

# Sources
set(LONGUI_SOURCES
    longui_gl.c
    longui_renderer.c
    longui_text.c
    longui_image.c
    longui_anim.c
    longui_app.c
)

if(WIN32)
    list(APPEND LONGUI_SOURCES longui_platform_win32.c)
elseif(UNIX AND NOT APPLE)
    list(APPEND LONGUI_SOURCES longui_platform_x11.c)
endif()

# Shared library
add_library(longui SHARED ${LONGUI_SOURCES})

target_compile_definitions(longui PRIVATE LONGUI_BUILD)

if(WIN32)
    target_compile_definitions(longui PRIVATE UNICODE _UNICODE)
    target_link_libraries(longui PRIVATE opengl32 gdi32 user32 dwmapi kernel32)
elseif(UNIX AND NOT APPLE)
    target_link_libraries(longui PRIVATE GL X11 m dl)
endif()

# Install
install(TARGETS longui
    LIBRARY DESTINATION lib
    RUNTIME DESTINATION bin
)
install(FILES longui.h DESTINATION include)

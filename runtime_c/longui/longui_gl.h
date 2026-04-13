/*
 * longui_gl.h - Minimal OpenGL 3.3 Core function loader
 * Only loads the functions actually needed by LongUI.
 */
#ifndef LONGUI_GL_H
#define LONGUI_GL_H

#include <stdint.h>
#include <stddef.h>

#ifndef APIENTRY
  #ifdef _WIN32
    #define APIENTRY __stdcall
  #else
    #define APIENTRY
  #endif
#endif

/* GL types */
typedef unsigned int   GLenum;
typedef unsigned char  GLboolean;
typedef unsigned int   GLbitfield;
typedef int            GLint;
typedef unsigned int   GLuint;
typedef int            GLsizei;
typedef float          GLfloat;
typedef char           GLchar;
typedef ptrdiff_t      GLsizeiptr;
typedef intptr_t       GLintptr;

/* GL constants */
#define GL_FALSE                          0
#define GL_TRUE                           1
#define GL_NO_ERROR                       0
#define GL_TRIANGLES                      0x0004
#define GL_TRIANGLE_STRIP                 0x0005
#define GL_TRIANGLE_FAN                   0x0006
#define GL_SRC_ALPHA                      0x0302
#define GL_ONE_MINUS_SRC_ALPHA            0x0303
#define GL_BLEND                          0x0BE2
#define GL_TEXTURE_2D                     0x0DE1
#define GL_UNSIGNED_BYTE                  0x1401
#define GL_FLOAT                          0x1406
#define GL_RGBA                           0x1908
#define GL_RED                            0x1903
#define GL_COLOR_BUFFER_BIT               0x00004000
#define GL_DEPTH_BUFFER_BIT               0x00000100
#define GL_STENCIL_BUFFER_BIT             0x00000400
#define GL_LINEAR                         0x2601
#define GL_TEXTURE_MAG_FILTER             0x2800
#define GL_TEXTURE_MIN_FILTER             0x2801
#define GL_TEXTURE_WRAP_S                 0x2802
#define GL_TEXTURE_WRAP_T                 0x2803
#define GL_CLAMP_TO_EDGE                  0x812F
#define GL_FRAGMENT_SHADER                0x8B30
#define GL_VERTEX_SHADER                  0x8B31
#define GL_COMPILE_STATUS                 0x8B81
#define GL_LINK_STATUS                    0x8B82
#define GL_INFO_LOG_LENGTH                0x8B84
#define GL_ARRAY_BUFFER                   0x8892
#define GL_ELEMENT_ARRAY_BUFFER           0x8893
#define GL_STATIC_DRAW                    0x88E4
#define GL_DYNAMIC_DRAW                   0x88E8
#define GL_STREAM_DRAW                    0x88E0
#define GL_SCISSOR_TEST                   0x0C11
#define GL_UNPACK_ALIGNMENT               0x0CF5
#define GL_TEXTURE0                       0x84C0
#define GL_R8                             0x8229
#define GL_RGBA8                          0x8058
#define GL_LINEAR_MIPMAP_LINEAR           0x2703

/* GL function declarations */
#define LUI_GL_FUNCS \
    X(void,    glEnable,            (GLenum cap)) \
    X(void,    glDisable,           (GLenum cap)) \
    X(void,    glBlendFunc,         (GLenum sfactor, GLenum dfactor)) \
    X(void,    glClearColor,        (GLfloat r, GLfloat g, GLfloat b, GLfloat a)) \
    X(void,    glClear,             (GLbitfield mask)) \
    X(void,    glViewport,          (GLint x, GLint y, GLsizei w, GLsizei h)) \
    X(void,    glScissor,           (GLint x, GLint y, GLsizei w, GLsizei h)) \
    X(void,    glPixelStorei,       (GLenum pname, GLint param)) \
    X(GLenum,  glGetError,          (void)) \
    X(void,    glGenTextures,       (GLsizei n, GLuint* textures)) \
    X(void,    glDeleteTextures,    (GLsizei n, const GLuint* textures)) \
    X(void,    glBindTexture,       (GLenum target, GLuint texture)) \
    X(void,    glTexImage2D,        (GLenum target, GLint level, GLint internal, GLsizei w, GLsizei h, GLint border, GLenum format, GLenum type, const void* data)) \
    X(void,    glTexSubImage2D,     (GLenum target, GLint level, GLint x, GLint y, GLsizei w, GLsizei h, GLenum format, GLenum type, const void* data)) \
    X(void,    glTexParameteri,     (GLenum target, GLenum pname, GLint param)) \
    X(void,    glActiveTexture,     (GLenum texture)) \
    X(GLuint,  glCreateShader,      (GLenum type)) \
    X(void,    glDeleteShader,      (GLuint shader)) \
    X(void,    glShaderSource,      (GLuint shader, GLsizei count, const GLchar** string, const GLint* length)) \
    X(void,    glCompileShader,     (GLuint shader)) \
    X(void,    glGetShaderiv,       (GLuint shader, GLenum pname, GLint* params)) \
    X(void,    glGetShaderInfoLog,  (GLuint shader, GLsizei max, GLsizei* length, GLchar* log)) \
    X(GLuint,  glCreateProgram,     (void)) \
    X(void,    glDeleteProgram,     (GLuint program)) \
    X(void,    glAttachShader,      (GLuint program, GLuint shader)) \
    X(void,    glLinkProgram,       (GLuint program)) \
    X(void,    glGetProgramiv,      (GLuint program, GLenum pname, GLint* params)) \
    X(void,    glGetProgramInfoLog, (GLuint program, GLsizei max, GLsizei* length, GLchar* log)) \
    X(void,    glUseProgram,        (GLuint program)) \
    X(GLint,   glGetUniformLocation,(GLuint program, const GLchar* name)) \
    X(void,    glUniform1i,         (GLint location, GLint v0)) \
    X(void,    glUniform1f,         (GLint location, GLfloat v0)) \
    X(void,    glUniform2f,         (GLint location, GLfloat v0, GLfloat v1)) \
    X(void,    glUniform4f,         (GLint location, GLfloat v0, GLfloat v1, GLfloat v2, GLfloat v3)) \
    X(void,    glUniformMatrix4fv,  (GLint location, GLsizei count, GLboolean transpose, const GLfloat* value)) \
    X(void,    glGenVertexArrays,   (GLsizei n, GLuint* arrays)) \
    X(void,    glDeleteVertexArrays,(GLsizei n, const GLuint* arrays)) \
    X(void,    glBindVertexArray,   (GLuint array)) \
    X(void,    glGenBuffers,        (GLsizei n, GLuint* buffers)) \
    X(void,    glDeleteBuffers,     (GLsizei n, const GLuint* buffers)) \
    X(void,    glBindBuffer,        (GLenum target, GLuint buffer)) \
    X(void,    glBufferData,        (GLenum target, GLsizeiptr size, const void* data, GLenum usage)) \
    X(void,    glBufferSubData,     (GLenum target, GLintptr offset, GLsizeiptr size, const void* data)) \
    X(void,    glEnableVertexAttribArray, (GLuint index)) \
    X(void,    glVertexAttribPointer,(GLuint index, GLint size, GLenum type, GLboolean normalized, GLsizei stride, const void* pointer)) \
    X(void,    glDrawArrays,        (GLenum mode, GLint first, GLsizei count)) \
    X(void,    glDrawElements,      (GLenum mode, GLsizei count, GLenum type, const void* indices))

/* Declare function pointers */
#define X(ret, name, params) extern ret (APIENTRY *name##_) params;
LUI_GL_FUNCS
#undef X

/* Load all GL functions (call after context creation) */
int lui_gl_load(void);

#endif /* LONGUI_GL_H */

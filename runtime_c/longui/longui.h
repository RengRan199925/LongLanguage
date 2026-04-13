/*
 * longui.h - LongUI: High-performance self-drawing GUI library for Dragon Language
 *
 * All widgets are GPU-rendered via OpenGL. No native OS controls used.
 * Platform window serves only as an OpenGL context host.
 */
#ifndef LONGUI_H
#define LONGUI_H

#include <stdint.h>
#include <stddef.h>

#ifdef _WIN32
  #ifdef LONGUI_BUILD
    #define LUI_API __declspec(dllexport)
  #else
    #define LUI_API __declspec(dllimport)
  #endif
#else
  #define LUI_API __attribute__((visibility("default")))
#endif

#ifdef __cplusplus
extern "C" {
#endif

/* ========== Color ========== */

typedef struct {
    uint8_t r, g, b, a;
} LuiColor;

static inline LuiColor lui_color(uint8_t r, uint8_t g, uint8_t b, uint8_t a) {
    LuiColor c = { r, g, b, a };
    return c;
}

static inline LuiColor lui_color_rgb(uint8_t r, uint8_t g, uint8_t b) {
    LuiColor c = { r, g, b, 255 };
    return c;
}

static inline LuiColor lui_color_hex(uint32_t hex) {
    LuiColor c;
    c.r = (hex >> 16) & 0xFF;
    c.g = (hex >> 8) & 0xFF;
    c.b = hex & 0xFF;
    c.a = 255;
    return c;
}

static inline LuiColor lui_color_lerp(LuiColor a, LuiColor b, float t) {
    LuiColor c;
    c.r = (uint8_t)(a.r + (b.r - a.r) * t);
    c.g = (uint8_t)(a.g + (b.g - a.g) * t);
    c.b = (uint8_t)(a.b + (b.b - a.b) * t);
    c.a = (uint8_t)(a.a + (b.a - a.a) * t);
    return c;
}

/* ========== Rect ========== */

typedef struct {
    float x, y, w, h;
} LuiRect;

static inline int lui_rect_contains(LuiRect r, float px, float py) {
    return px >= r.x && px <= r.x + r.w && py >= r.y && py <= r.y + r.h;
}

/* ========== Events ========== */

typedef enum {
    LUI_EVENT_NONE = 0,
    LUI_EVENT_MOUSE_MOVE,
    LUI_EVENT_MOUSE_DOWN,
    LUI_EVENT_MOUSE_UP,
    LUI_EVENT_MOUSE_SCROLL,
    LUI_EVENT_KEY_DOWN,
    LUI_EVENT_KEY_UP,
    LUI_EVENT_TEXT_INPUT,
    LUI_EVENT_RESIZE,
    LUI_EVENT_CLOSE,
    LUI_EVENT_FOCUS,
    LUI_EVENT_BLUR,
    LUI_EVENT_DPI_CHANGE
} LuiEventType;

typedef enum {
    LUI_MOUSE_LEFT = 0,
    LUI_MOUSE_RIGHT = 1,
    LUI_MOUSE_MIDDLE = 2
} LuiMouseButton;

typedef struct {
    LuiEventType type;
    union {
        struct { float x, y; int button; }       mouse;
        struct { int key; int mods; }             key;
        struct { uint32_t codepoint; }            text;
        struct { int width, height; }             resize;
        struct { float x_offset, y_offset; }      scroll;
        struct { float scale; }                   dpi;
    };
} LuiEvent;

/* ========== Window ========== */

typedef struct LuiWindow LuiWindow;

#define LUI_WINDOW_BORDERLESS  0x01
#define LUI_WINDOW_RESIZABLE   0x02
#define LUI_WINDOW_CENTERED    0x04
#define LUI_WINDOW_VSYNC       0x08
#define LUI_WINDOW_DEFAULT     (LUI_WINDOW_BORDERLESS | LUI_WINDOW_RESIZABLE | LUI_WINDOW_CENTERED | LUI_WINDOW_VSYNC)

typedef void (*LuiEventCallback)(LuiWindow* win, const LuiEvent* event, void* userdata);

LUI_API LuiWindow* lui_window_create(const char* title, int w, int h, int flags);
LUI_API void        lui_window_destroy(LuiWindow* win);
LUI_API void        lui_window_set_title(LuiWindow* win, const char* title);
LUI_API void        lui_window_set_size(LuiWindow* win, int w, int h);
LUI_API void        lui_window_get_size(LuiWindow* win, int* w, int* h);
LUI_API int         lui_window_should_close(LuiWindow* win);
LUI_API void        lui_window_set_should_close(LuiWindow* win, int close);
LUI_API void        lui_window_poll_events(LuiWindow* win);
LUI_API void        lui_window_swap_buffers(LuiWindow* win);
LUI_API void        lui_window_set_callback(LuiWindow* win, LuiEventCallback cb, void* userdata);
LUI_API float       lui_window_get_dpi_scale(LuiWindow* win);
LUI_API double      lui_get_time(void);
LUI_API void        lui_window_set_drag_region(LuiWindow* win, float x, float y, float w, float h);

/* Win32-specific: window move/resize from custom titlebar */
LUI_API void        lui_window_begin_drag(LuiWindow* win);
LUI_API void        lui_window_minimize(LuiWindow* win);
LUI_API void        lui_window_maximize(LuiWindow* win);
LUI_API void        lui_window_close(LuiWindow* win);
LUI_API int         lui_window_is_maximized(LuiWindow* win);

/* ========== Draw Context ========== */

typedef struct LuiDrawContext LuiDrawContext;

LUI_API LuiDrawContext* lui_draw_create(void);
LUI_API void            lui_draw_destroy(LuiDrawContext* ctx);
LUI_API void            lui_draw_begin(LuiDrawContext* ctx, int width, int height, float dpi_scale);
LUI_API void            lui_draw_end(LuiDrawContext* ctx);

/* State stack */
LUI_API void lui_draw_save(LuiDrawContext* ctx);
LUI_API void lui_draw_restore(LuiDrawContext* ctx);
LUI_API void lui_draw_translate(LuiDrawContext* ctx, float x, float y);
LUI_API void lui_draw_set_clip(LuiDrawContext* ctx, float x, float y, float w, float h);
LUI_API void lui_draw_reset_clip(LuiDrawContext* ctx);
LUI_API void lui_draw_set_alpha(LuiDrawContext* ctx, float alpha);

/* Shapes */
LUI_API void lui_draw_rect(LuiDrawContext* ctx, float x, float y, float w, float h, float radius, LuiColor color);
LUI_API void lui_draw_rect_outline(LuiDrawContext* ctx, float x, float y, float w, float h, float radius, float thickness, LuiColor color);
LUI_API void lui_draw_rect_gradient_v(LuiDrawContext* ctx, float x, float y, float w, float h, float radius, LuiColor top, LuiColor bottom);
LUI_API void lui_draw_rect_gradient_h(LuiDrawContext* ctx, float x, float y, float w, float h, float radius, LuiColor left, LuiColor right);
LUI_API void lui_draw_circle(LuiDrawContext* ctx, float cx, float cy, float r, LuiColor color);
LUI_API void lui_draw_circle_outline(LuiDrawContext* ctx, float cx, float cy, float r, float thickness, LuiColor color);
LUI_API void lui_draw_line(LuiDrawContext* ctx, float x1, float y1, float x2, float y2, float thickness, LuiColor color);
LUI_API void lui_draw_shadow(LuiDrawContext* ctx, float x, float y, float w, float h, float radius, float blur, float spread, LuiColor color);

/* Text */
LUI_API int   lui_font_load(LuiDrawContext* ctx, const char* path, float default_size);
LUI_API int   lui_font_load_memory(LuiDrawContext* ctx, const unsigned char* data, int size, float default_size);
LUI_API void  lui_draw_text(LuiDrawContext* ctx, const char* text, float x, float y, float size, LuiColor color, int font_id);
LUI_API float lui_text_width(LuiDrawContext* ctx, const char* text, float size, int font_id);
LUI_API float lui_text_height(LuiDrawContext* ctx, float size, int font_id);

/* Images */
LUI_API int   lui_image_load(LuiDrawContext* ctx, const char* path);
LUI_API int   lui_image_load_memory(LuiDrawContext* ctx, const unsigned char* data, int size);
LUI_API void  lui_image_free(LuiDrawContext* ctx, int img);
LUI_API void  lui_draw_image(LuiDrawContext* ctx, int img, float x, float y, float w, float h, float radius);
LUI_API void  lui_image_get_size(LuiDrawContext* ctx, int img, int* w, int* h);

/* ========== Animation ========== */

typedef enum {
    LUI_EASE_LINEAR = 0,
    LUI_EASE_IN_QUAD,
    LUI_EASE_OUT_QUAD,
    LUI_EASE_IN_OUT_QUAD,
    LUI_EASE_IN_CUBIC,
    LUI_EASE_OUT_CUBIC,
    LUI_EASE_IN_OUT_CUBIC,
    LUI_EASE_OUT_BACK,
    LUI_EASE_OUT_BOUNCE,
    LUI_EASE_OUT_ELASTIC,
    LUI_EASE_SPRING
} LuiEasing;

LUI_API float lui_ease(float t, LuiEasing easing);

typedef struct {
    float from, to, current;
    float duration_ms, elapsed_ms;
    LuiEasing easing;
    int done;
} LuiAnim;

LUI_API void  lui_anim_init(LuiAnim* anim, float from, float to, float duration_ms, LuiEasing easing);
LUI_API void  lui_anim_update(LuiAnim* anim, float dt_ms);
LUI_API void  lui_anim_reset(LuiAnim* anim, float from, float to);
LUI_API float lui_anim_value(const LuiAnim* anim);

/* ========== Widget System ========== */

#define LUI_MAX_CHILDREN   256
#define LUI_MAX_WIDGETS    4096
#define LUI_MAX_TEXT_LEN   1024

typedef enum {
    LUI_WIDGET_NONE = 0,
    LUI_WIDGET_PANEL,
    LUI_WIDGET_TITLEBAR,
    LUI_WIDGET_LABEL,
    LUI_WIDGET_BUTTON,
    LUI_WIDGET_INPUT,
    LUI_WIDGET_TOGGLE,
    LUI_WIDGET_SLIDER,
    LUI_WIDGET_PROGRESS,
    LUI_WIDGET_CARD,
    LUI_WIDGET_DROPDOWN,
    LUI_WIDGET_LIST,
    LUI_WIDGET_IMAGE,
    LUI_WIDGET_DIVIDER,
    LUI_WIDGET_DIALOG,
    LUI_WIDGET_TOAST,
    LUI_WIDGET_SCROLL_VIEW,
    LUI_WIDGET_LISTVIEW,
    LUI_WIDGET_GRIDVIEW,
    LUI_WIDGET_TABLE
} LuiWidgetType;

typedef enum {
    LUI_LAYOUT_NONE = 0,
    LUI_LAYOUT_VERTICAL,
    LUI_LAYOUT_HORIZONTAL
} LuiLayoutMode;

typedef enum {
    LUI_ALIGN_START = 0,
    LUI_ALIGN_CENTER,
    LUI_ALIGN_END,
    LUI_ALIGN_STRETCH
} LuiAlignment;

typedef enum {
    LUI_TEXT_ALIGN_LEFT = 0,
    LUI_TEXT_ALIGN_CENTER,
    LUI_TEXT_ALIGN_RIGHT
} LuiTextAlign;

typedef enum {
    LUI_BTN_PRIMARY = 0,
    LUI_BTN_SECONDARY,
    LUI_BTN_OUTLINE,
    LUI_BTN_TEXT
} LuiButtonStyle;

typedef enum {
    LUI_STATE_NORMAL = 0,
    LUI_STATE_HOVER,
    LUI_STATE_PRESSED,
    LUI_STATE_FOCUSED,
    LUI_STATE_DISABLED
} LuiWidgetState;

typedef void (*LuiClickCallback)(int widget_id, void* userdata);
typedef void (*LuiValueCallback)(int widget_id, float value, void* userdata);
typedef void (*LuiTextCallback)(int widget_id, const char* text, void* userdata);

typedef struct LuiWidget {
    int                id;
    LuiWidgetType      type;
    LuiWidgetState     state;
    int                parent_id;
    int                children[LUI_MAX_CHILDREN];
    int                child_count;

    /* geometry */
    float              x, y, w, h;
    float              content_x, content_y;

    /* style - normal state */
    LuiColor           bg_color;
    LuiColor           fg_color;
    LuiColor           border_color;
    float              border_width;
    float              corner_radius;
    float              shadow_blur;
    LuiColor           shadow_color;
    float              opacity;
    int                visible;
    int                enabled;

    /* style - hover state (zero alpha = use theme default) */
    LuiColor           hover_bg;
    LuiColor           hover_fg;
    LuiColor           hover_border_color;

    /* style - active/pressed state */
    LuiColor           active_bg;
    LuiColor           active_fg;

    /* style - focused state */
    LuiColor           focus_border_color;

    /* style - disabled state */
    LuiColor           disabled_bg;
    LuiColor           disabled_fg;

    /* layout */
    LuiLayoutMode      layout;
    LuiAlignment       align;
    float              padding_top, padding_right, padding_bottom, padding_left;
    float              margin_top, margin_right, margin_bottom, margin_left;
    float              spacing;
    int                stretch;
    float              min_width, min_height;
    float              max_width, max_height;

    /* text (label, button, input) */
    char               text[LUI_MAX_TEXT_LEN];
    char               placeholder[LUI_MAX_TEXT_LEN];
    float              font_size;
    LuiColor           text_color;
    LuiColor           hover_text_color;
    int                font_id;
    LuiTextAlign       text_align;

    /* button */
    LuiButtonStyle     btn_style;

    /* toggle */
    int                toggled;

    /* slider / progress */
    float              value;
    float              min_value, max_value;

    /* input */
    int                cursor_pos;
    int                select_start, select_end;
    int                input_active;

    /* scroll */
    float              scroll_x, scroll_y;
    float              content_w, content_h;

    /* animations */
    LuiAnim            anim_bg;
    LuiAnim            anim_scale;
    LuiAnim            anim_opacity;
    LuiAnim            anim_value;

    /* callbacks */
    LuiClickCallback   on_click;
    void*              click_userdata;
    LuiValueCallback   on_value_change;
    void*              value_userdata;
    LuiTextCallback    on_text_change;
    void*              text_userdata;

    /* list/grid/table data */
    char**             items;
    int                item_count;
    int                item_capacity;
    int                grid_columns;
    float              item_height;
    int                selected_item;

    /* table */
    char**             table_headers;
    int                table_col_count;
    float*             table_col_widths;

    /* toggle animation */
    float              _toggle_t;

    /* internal */
    float              _hover_t;
    float              _press_t;
    float              _focus_t;
    double             _cursor_blink_time;
    int                _drag_active;
} LuiWidget;

/* ========== Application ========== */

typedef struct {
    LuiColor bg;
    LuiColor surface;
    LuiColor card;
    LuiColor hover;
    LuiColor border;
    LuiColor text_primary;
    LuiColor text_secondary;
    LuiColor accent;
    LuiColor success;
    LuiColor warning;
    LuiColor error;
    float    corner_radius;
    float    shadow_blur;
    float    font_size;
} LuiTheme;

typedef struct LuiApp LuiApp;

LUI_API LuiApp* lui_app_create(const char* title, int width, int height);
LUI_API void    lui_app_destroy(LuiApp* app);
LUI_API void    lui_app_set_theme(LuiApp* app, const LuiTheme* theme);
LUI_API const LuiTheme* lui_app_get_theme(const LuiApp* app);
LUI_API void    lui_app_run(LuiApp* app);
LUI_API void    lui_app_quit(LuiApp* app);
LUI_API LuiWindow*      lui_app_get_window(LuiApp* app);
LUI_API LuiDrawContext* lui_app_get_draw(LuiApp* app);

/* Built-in themes */
LUI_API void lui_theme_dark(LuiTheme* out);
LUI_API void lui_theme_light(LuiTheme* out);
LUI_API void lui_theme_purple(LuiTheme* out);

/* ========== Widget Management ========== */

LUI_API int  lui_widget_create(LuiApp* app, LuiWidgetType type, int parent_id);
LUI_API LuiWidget* lui_widget_get(LuiApp* app, int id);
LUI_API void lui_widget_destroy(LuiApp* app, int id);

/* Convenience widget creators */
LUI_API int lui_titlebar(LuiApp* app, const char* title);
LUI_API int lui_panel(LuiApp* app, int parent_id);
LUI_API int lui_label(LuiApp* app, int parent_id, const char* text, float font_size);
LUI_API int lui_button(LuiApp* app, int parent_id, const char* text, LuiButtonStyle style);
LUI_API int lui_input(LuiApp* app, int parent_id, const char* placeholder);
LUI_API int lui_toggle(LuiApp* app, int parent_id, const char* label);
LUI_API int lui_slider(LuiApp* app, int parent_id, float min_val, float max_val, float initial);
LUI_API int lui_progress(LuiApp* app, int parent_id, float value);
LUI_API int lui_card(LuiApp* app, int parent_id);
LUI_API int lui_divider(LuiApp* app, int parent_id, int horizontal);
LUI_API int lui_image_widget(LuiApp* app, int parent_id, const char* path, float w, float h);
LUI_API int lui_scroll_view(LuiApp* app, int parent_id, float w, float h);

/* ListView / GridView / Table */
LUI_API int  lui_listview(LuiApp* app, int parent_id, float w, float h, float item_height);
LUI_API int  lui_gridview(LuiApp* app, int parent_id, float w, float h, int columns);
LUI_API int  lui_table(LuiApp* app, int parent_id, float w, float h);
LUI_API void lui_list_add_item(LuiApp* app, int id, const char* text);
LUI_API void lui_list_clear(LuiApp* app, int id);
LUI_API int  lui_list_get_selected(LuiApp* app, int id);
LUI_API void lui_table_set_headers(LuiApp* app, int id, const char** headers, const float* widths, int count);
LUI_API void lui_table_add_row(LuiApp* app, int id, const char** cells, int count);
LUI_API void lui_table_clear(LuiApp* app, int id);

/* Animated progress update (called each frame by timer) */
LUI_API void lui_progress_animate_to(LuiApp* app, int id, float target, float speed);

/* Toast notifications */
LUI_API void lui_toast(LuiApp* app, const char* message, LuiColor color, float duration_ms);

/* Dialog */
LUI_API int lui_dialog(LuiApp* app, const char* title, const char* message);
LUI_API void lui_dialog_show(LuiApp* app, int dialog_id);
LUI_API void lui_dialog_hide(LuiApp* app, int dialog_id);

/* Widget property setters */
LUI_API void lui_widget_set_pos(LuiApp* app, int id, float x, float y);
LUI_API void lui_widget_set_size(LuiApp* app, int id, float w, float h);
LUI_API void lui_widget_set_bg(LuiApp* app, int id, LuiColor color);
LUI_API void lui_widget_set_fg(LuiApp* app, int id, LuiColor color);
LUI_API void lui_widget_set_text(LuiApp* app, int id, const char* text);
LUI_API const char* lui_widget_get_text(LuiApp* app, int id);
LUI_API void lui_widget_set_font_size(LuiApp* app, int id, float size);
LUI_API void lui_widget_set_corner_radius(LuiApp* app, int id, float radius);
LUI_API void lui_widget_set_padding(LuiApp* app, int id, float top, float right, float bottom, float left);
LUI_API void lui_widget_set_spacing(LuiApp* app, int id, float spacing);
LUI_API void lui_widget_set_layout(LuiApp* app, int id, LuiLayoutMode mode);
LUI_API void lui_widget_set_align(LuiApp* app, int id, LuiAlignment align);
LUI_API void lui_widget_set_visible(LuiApp* app, int id, int visible);
LUI_API void lui_widget_set_enabled(LuiApp* app, int id, int enabled);
LUI_API void lui_widget_set_value(LuiApp* app, int id, float value);
LUI_API float lui_widget_get_value(LuiApp* app, int id);
LUI_API void lui_widget_set_shadow(LuiApp* app, int id, float blur, LuiColor color);
LUI_API void lui_widget_set_border(LuiApp* app, int id, float width, LuiColor color);
LUI_API void lui_widget_set_opacity(LuiApp* app, int id, float opacity);
LUI_API void lui_widget_set_stretch(LuiApp* app, int id, int stretch);
LUI_API void lui_widget_set_toggled(LuiApp* app, int id, int toggled);
LUI_API int  lui_widget_get_toggled(LuiApp* app, int id);

/* State-aware style setters */
LUI_API void lui_widget_set_hover_bg(LuiApp* app, int id, LuiColor color);
LUI_API void lui_widget_set_hover_fg(LuiApp* app, int id, LuiColor color);
LUI_API void lui_widget_set_hover_border(LuiApp* app, int id, LuiColor color);
LUI_API void lui_widget_set_active_bg(LuiApp* app, int id, LuiColor color);
LUI_API void lui_widget_set_active_fg(LuiApp* app, int id, LuiColor color);
LUI_API void lui_widget_set_focus_border(LuiApp* app, int id, LuiColor color);
LUI_API void lui_widget_set_disabled_bg(LuiApp* app, int id, LuiColor color);
LUI_API void lui_widget_set_disabled_fg(LuiApp* app, int id, LuiColor color);
LUI_API void lui_widget_set_hover_text_color(LuiApp* app, int id, LuiColor color);
LUI_API void lui_widget_set_text_color(LuiApp* app, int id, LuiColor color);
LUI_API void lui_widget_set_text_align(LuiApp* app, int id, LuiTextAlign align);

/* Margin */
LUI_API void lui_widget_set_margin(LuiApp* app, int id, float top, float right, float bottom, float left);

/* Min/Max constraints */
LUI_API void lui_widget_set_min_size(LuiApp* app, int id, float min_w, float min_h);
LUI_API void lui_widget_set_max_size(LuiApp* app, int id, float max_w, float max_h);

/* Batch style application: applies all non-zero fields from a style struct */
LUI_API void lui_widget_apply_style(LuiApp* app, int id,
    LuiColor bg, LuiColor fg, LuiColor text_color,
    LuiColor border_color, float border_width,
    LuiColor hover_bg, LuiColor active_bg, LuiColor focus_border,
    LuiColor hover_text_color,
    float corner_radius, float shadow_blur, LuiColor shadow_color,
    float font_size, LuiTextAlign text_align,
    float padding_top, float padding_right, float padding_bottom, float padding_left,
    float margin_top, float margin_right, float margin_bottom, float margin_left,
    float opacity);

/* Theme refresh: reapply theme defaults to all widgets */
LUI_API void lui_app_refresh_theme(LuiApp* app);

/* Callbacks */
LUI_API void lui_widget_on_click(LuiApp* app, int id, LuiClickCallback cb, void* userdata);
LUI_API void lui_widget_on_value_change(LuiApp* app, int id, LuiValueCallback cb, void* userdata);
LUI_API void lui_widget_on_text_change(LuiApp* app, int id, LuiTextCallback cb, void* userdata);

#ifdef __cplusplus
}
#endif

#endif /* LONGUI_H */

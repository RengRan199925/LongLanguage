/*
 * longui_ffi.c - Flat FFI wrappers for Dragon Language
 *
 * CRITICAL: Dragon Language passes ALL arguments via integer registers (rcx, rdx, r8, r9, stack).
 * Float/double values are passed as their raw 64-bit representation (IEEE 754 bits in int64).
 * We must bit-cast int64 -> double for all float parameters.
 */
#define LONGUI_BUILD
#include "longui.h"
#include <stdint.h>
#include <string.h>

#ifdef _WIN32
#define FFI_EXPORT __declspec(dllexport)
#else
#define FFI_EXPORT __attribute__((visibility("default")))
#endif

static double bits_to_double(int64_t bits) {
    double d;
    memcpy(&d, &bits, sizeof(d));
    return d;
}

/* ===== App ===== */

FFI_EXPORT void* long_ui_create(const char* title, int64_t w, int64_t h) {
    return lui_app_create(title, (int)w, (int)h);
}

FFI_EXPORT void long_ui_run(void* app) {
    lui_app_run((LuiApp*)app);
}

FFI_EXPORT void long_ui_quit(void* app) {
    lui_app_quit((LuiApp*)app);
}

FFI_EXPORT void long_ui_set_theme_dark(void* app) {
    LuiTheme t;
    lui_theme_dark(&t);
    lui_app_set_theme((LuiApp*)app, &t);
}

FFI_EXPORT void long_ui_set_theme_light(void* app) {
    LuiTheme t;
    lui_theme_light(&t);
    lui_app_set_theme((LuiApp*)app, &t);
}

FFI_EXPORT void long_ui_set_theme_purple(void* app) {
    LuiTheme t;
    lui_theme_purple(&t);
    lui_app_set_theme((LuiApp*)app, &t);
}

extern void lui_app_set_font(LuiApp* a, int font_id);

FFI_EXPORT int64_t long_ui_load_font(void* app, const char* path, int64_t size_bits) {
    double size = bits_to_double(size_bits);
    int id = lui_font_load(lui_app_get_draw((LuiApp*)app), path, (float)size);
    if (id >= 0) {
        lui_app_set_font((LuiApp*)app, id);
    }
    return (int64_t)id;
}

/* ===== Widgets ===== */

FFI_EXPORT int64_t long_ui_titlebar(void* app, const char* title) {
    return (int64_t)lui_titlebar((LuiApp*)app, title);
}

FFI_EXPORT int64_t long_ui_panel(void* app, int64_t parent) {
    return (int64_t)lui_panel((LuiApp*)app, (int)parent);
}

FFI_EXPORT int64_t long_ui_label(void* app, int64_t parent, const char* text, int64_t font_size_bits) {
    double fs = bits_to_double(font_size_bits);
    return (int64_t)lui_label((LuiApp*)app, (int)parent, text, (float)fs);
}

FFI_EXPORT int64_t long_ui_button(void* app, int64_t parent, const char* text, int64_t style) {
    return (int64_t)lui_button((LuiApp*)app, (int)parent, text, (LuiButtonStyle)(int)style);
}

FFI_EXPORT int64_t long_ui_input(void* app, int64_t parent, const char* placeholder) {
    return (int64_t)lui_input((LuiApp*)app, (int)parent, placeholder);
}

FFI_EXPORT int64_t long_ui_toggle(void* app, int64_t parent, const char* label) {
    return (int64_t)lui_toggle((LuiApp*)app, (int)parent, label);
}

FFI_EXPORT int64_t long_ui_slider(void* app, int64_t parent, int64_t min_bits, int64_t max_bits, int64_t init_bits) {
    return (int64_t)lui_slider((LuiApp*)app, (int)parent,
        (float)bits_to_double(min_bits), (float)bits_to_double(max_bits), (float)bits_to_double(init_bits));
}

FFI_EXPORT int64_t long_ui_progress(void* app, int64_t parent, int64_t value_bits) {
    return (int64_t)lui_progress((LuiApp*)app, (int)parent, (float)bits_to_double(value_bits));
}

FFI_EXPORT int64_t long_ui_card(void* app, int64_t parent) {
    return (int64_t)lui_card((LuiApp*)app, (int)parent);
}

FFI_EXPORT int64_t long_ui_divider(void* app, int64_t parent, int64_t horizontal) {
    return (int64_t)lui_divider((LuiApp*)app, (int)parent, (int)horizontal);
}

FFI_EXPORT int64_t long_ui_scroll_view(void* app, int64_t parent, int64_t w_bits, int64_t h_bits) {
    return (int64_t)lui_scroll_view((LuiApp*)app, (int)parent,
        (float)bits_to_double(w_bits), (float)bits_to_double(h_bits));
}

/* ===== ListView / GridView / Table ===== */

FFI_EXPORT int64_t long_ui_listview(void* app, int64_t parent, int64_t w_bits, int64_t h_bits, int64_t ih_bits) {
    return (int64_t)lui_listview((LuiApp*)app, (int)parent,
        (float)bits_to_double(w_bits), (float)bits_to_double(h_bits), (float)bits_to_double(ih_bits));
}

FFI_EXPORT int64_t long_ui_gridview(void* app, int64_t parent, int64_t w_bits, int64_t h_bits, int64_t cols) {
    return (int64_t)lui_gridview((LuiApp*)app, (int)parent,
        (float)bits_to_double(w_bits), (float)bits_to_double(h_bits), (int)cols);
}

FFI_EXPORT int64_t long_ui_table(void* app, int64_t parent, int64_t w_bits, int64_t h_bits) {
    return (int64_t)lui_table((LuiApp*)app, (int)parent,
        (float)bits_to_double(w_bits), (float)bits_to_double(h_bits));
}

FFI_EXPORT void long_ui_list_add_item(void* app, int64_t id, const char* text) {
    lui_list_add_item((LuiApp*)app, (int)id, text);
}

FFI_EXPORT void long_ui_list_clear(void* app, int64_t id) {
    lui_list_clear((LuiApp*)app, (int)id);
}

FFI_EXPORT int64_t long_ui_list_get_selected(void* app, int64_t id) {
    return (int64_t)lui_list_get_selected((LuiApp*)app, (int)id);
}

FFI_EXPORT void long_ui_table_add_column(void* app, int64_t id, const char* header, int64_t width_bits) {
    LuiWidget* w = lui_widget_get((LuiApp*)app, (int)id);
    if (!w) return;
    int c = w->table_col_count;
    w->table_col_count = c + 1;
    w->table_headers = (char**)realloc(w->table_headers, (c + 1) * sizeof(char*));
    w->table_col_widths = (float*)realloc(w->table_col_widths, (c + 1) * sizeof(float));
    w->table_headers[c] = _strdup(header);
    w->table_col_widths[c] = (float)bits_to_double(width_bits);
}

FFI_EXPORT void long_ui_table_add_cell(void* app, int64_t id, const char* text) {
    lui_list_add_item((LuiApp*)app, (int)id, text);
}

FFI_EXPORT void long_ui_progress_animate(void* app, int64_t id, int64_t target_bits, int64_t speed_bits) {
    lui_progress_animate_to((LuiApp*)app, (int)id, (float)bits_to_double(target_bits), (float)bits_to_double(speed_bits));
}

/* ===== Widget Properties ===== */

FFI_EXPORT void long_ui_set_size(void* app, int64_t id, int64_t w_bits, int64_t h_bits) {
    lui_widget_set_size((LuiApp*)app, (int)id,
        (float)bits_to_double(w_bits), (float)bits_to_double(h_bits));
}

FFI_EXPORT void long_ui_set_text(void* app, int64_t id, const char* text) {
    lui_widget_set_text((LuiApp*)app, (int)id, text);
}

FFI_EXPORT const char* long_ui_get_text(void* app, int64_t id) {
    return lui_widget_get_text((LuiApp*)app, (int)id);
}

FFI_EXPORT void long_ui_set_font_size(void* app, int64_t id, int64_t size_bits) {
    lui_widget_set_font_size((LuiApp*)app, (int)id, (float)bits_to_double(size_bits));
}

FFI_EXPORT void long_ui_set_corner_radius(void* app, int64_t id, int64_t r_bits) {
    lui_widget_set_corner_radius((LuiApp*)app, (int)id, (float)bits_to_double(r_bits));
}

FFI_EXPORT void long_ui_set_padding(void* app, int64_t id, int64_t t_bits, int64_t r_bits, int64_t b_bits, int64_t l_bits) {
    lui_widget_set_padding((LuiApp*)app, (int)id,
        (float)bits_to_double(t_bits), (float)bits_to_double(r_bits),
        (float)bits_to_double(b_bits), (float)bits_to_double(l_bits));
}

FFI_EXPORT void long_ui_set_spacing(void* app, int64_t id, int64_t spacing_bits) {
    lui_widget_set_spacing((LuiApp*)app, (int)id, (float)bits_to_double(spacing_bits));
}

FFI_EXPORT void long_ui_set_layout(void* app, int64_t id, int64_t mode) {
    lui_widget_set_layout((LuiApp*)app, (int)id, (LuiLayoutMode)(int)mode);
}

FFI_EXPORT void long_ui_set_visible(void* app, int64_t id, int64_t visible) {
    lui_widget_set_visible((LuiApp*)app, (int)id, (int)visible);
}

FFI_EXPORT void long_ui_set_value(void* app, int64_t id, int64_t value_bits) {
    lui_widget_set_value((LuiApp*)app, (int)id, (float)bits_to_double(value_bits));
}

FFI_EXPORT void long_ui_set_toggled(void* app, int64_t id, int64_t toggled) {
    lui_widget_set_toggled((LuiApp*)app, (int)id, (int)toggled);
}

FFI_EXPORT void long_ui_set_stretch(void* app, int64_t id, int64_t stretch) {
    lui_widget_set_stretch((LuiApp*)app, (int)id, (int)stretch);
}

FFI_EXPORT void long_ui_set_bg_rgba(void* app, int64_t id, int64_t r, int64_t g, int64_t b, int64_t a) {
    lui_widget_set_bg((LuiApp*)app, (int)id, lui_color((uint8_t)r, (uint8_t)g, (uint8_t)b, (uint8_t)a));
}

FFI_EXPORT void long_ui_set_fg_rgba(void* app, int64_t id, int64_t r, int64_t g, int64_t b, int64_t a) {
    lui_widget_set_fg((LuiApp*)app, (int)id, lui_color((uint8_t)r, (uint8_t)g, (uint8_t)b, (uint8_t)a));
}

FFI_EXPORT void long_ui_set_text_color(void* app, int64_t id, int64_t r, int64_t g, int64_t b, int64_t a) {
    lui_widget_set_text_color((LuiApp*)app, (int)id, lui_color((uint8_t)r, (uint8_t)g, (uint8_t)b, (uint8_t)a));
}

FFI_EXPORT void long_ui_set_opacity(void* app, int64_t id, int64_t opacity_bits) {
    lui_widget_set_opacity((LuiApp*)app, (int)id, (float)bits_to_double(opacity_bits));
}

FFI_EXPORT void long_ui_set_border(void* app, int64_t id, int64_t w_bits, int64_t r, int64_t g, int64_t b, int64_t a) {
    lui_widget_set_border((LuiApp*)app, (int)id, (float)bits_to_double(w_bits),
        lui_color((uint8_t)r, (uint8_t)g, (uint8_t)b, (uint8_t)a));
}

FFI_EXPORT void long_ui_set_shadow(void* app, int64_t id, int64_t blur_bits, int64_t r, int64_t g, int64_t b, int64_t a) {
    lui_widget_set_shadow((LuiApp*)app, (int)id, (float)bits_to_double(blur_bits),
        lui_color((uint8_t)r, (uint8_t)g, (uint8_t)b, (uint8_t)a));
}

FFI_EXPORT void long_ui_set_hover_bg(void* app, int64_t id, int64_t r, int64_t g, int64_t b, int64_t a) {
    lui_widget_set_hover_bg((LuiApp*)app, (int)id, lui_color((uint8_t)r, (uint8_t)g, (uint8_t)b, (uint8_t)a));
}

FFI_EXPORT void long_ui_set_active_bg(void* app, int64_t id, int64_t r, int64_t g, int64_t b, int64_t a) {
    lui_widget_set_active_bg((LuiApp*)app, (int)id, lui_color((uint8_t)r, (uint8_t)g, (uint8_t)b, (uint8_t)a));
}

FFI_EXPORT void long_ui_set_focus_border(void* app, int64_t id, int64_t r, int64_t g, int64_t b, int64_t a) {
    lui_widget_set_focus_border((LuiApp*)app, (int)id, lui_color((uint8_t)r, (uint8_t)g, (uint8_t)b, (uint8_t)a));
}

FFI_EXPORT void long_ui_set_hover_text_color(void* app, int64_t id, int64_t r, int64_t g, int64_t b, int64_t a) {
    lui_widget_set_hover_text_color((LuiApp*)app, (int)id, lui_color((uint8_t)r, (uint8_t)g, (uint8_t)b, (uint8_t)a));
}

FFI_EXPORT void long_ui_set_disabled_bg(void* app, int64_t id, int64_t r, int64_t g, int64_t b, int64_t a) {
    lui_widget_set_disabled_bg((LuiApp*)app, (int)id, lui_color((uint8_t)r, (uint8_t)g, (uint8_t)b, (uint8_t)a));
}

FFI_EXPORT void long_ui_set_disabled_fg(void* app, int64_t id, int64_t r, int64_t g, int64_t b, int64_t a) {
    lui_widget_set_disabled_fg((LuiApp*)app, (int)id, lui_color((uint8_t)r, (uint8_t)g, (uint8_t)b, (uint8_t)a));
}

FFI_EXPORT void long_ui_set_margin(void* app, int64_t id, int64_t t_bits, int64_t r_bits, int64_t b_bits, int64_t l_bits) {
    lui_widget_set_margin((LuiApp*)app, (int)id,
        (float)bits_to_double(t_bits), (float)bits_to_double(r_bits),
        (float)bits_to_double(b_bits), (float)bits_to_double(l_bits));
}

FFI_EXPORT void long_ui_set_text_align(void* app, int64_t id, int64_t align) {
    lui_widget_set_text_align((LuiApp*)app, (int)id, (LuiTextAlign)(int)align);
}

FFI_EXPORT void long_ui_set_min_size(void* app, int64_t id, int64_t w_bits, int64_t h_bits) {
    lui_widget_set_min_size((LuiApp*)app, (int)id, (float)bits_to_double(w_bits), (float)bits_to_double(h_bits));
}

FFI_EXPORT void long_ui_set_max_size(void* app, int64_t id, int64_t w_bits, int64_t h_bits) {
    lui_widget_set_max_size((LuiApp*)app, (int)id, (float)bits_to_double(w_bits), (float)bits_to_double(h_bits));
}

FFI_EXPORT void long_ui_set_align(void* app, int64_t id, int64_t align) {
    lui_widget_set_align((LuiApp*)app, (int)id, (LuiAlignment)(int)align);
}

FFI_EXPORT void long_ui_set_enabled(void* app, int64_t id, int64_t enabled) {
    lui_widget_set_enabled((LuiApp*)app, (int)id, (int)enabled);
}

FFI_EXPORT void long_ui_refresh_theme(void* app) {
    lui_app_refresh_theme((LuiApp*)app);
}

FFI_EXPORT void long_ui_apply_style(void* app, int64_t id,
    int64_t bg_r, int64_t bg_g, int64_t bg_b, int64_t bg_a,
    int64_t fg_r, int64_t fg_g, int64_t fg_b, int64_t fg_a,
    int64_t tc_r, int64_t tc_g, int64_t tc_b, int64_t tc_a,
    int64_t bc_r, int64_t bc_g, int64_t bc_b, int64_t bc_a,
    int64_t bw_bits,
    int64_t hbg_r, int64_t hbg_g, int64_t hbg_b, int64_t hbg_a,
    int64_t abg_r, int64_t abg_g, int64_t abg_b, int64_t abg_a,
    int64_t fb_r, int64_t fb_g, int64_t fb_b, int64_t fb_a,
    int64_t htc_r, int64_t htc_g, int64_t htc_b, int64_t htc_a,
    int64_t cr_bits, int64_t sb_bits,
    int64_t sc_r, int64_t sc_g, int64_t sc_b, int64_t sc_a,
    int64_t fs_bits, int64_t ta,
    int64_t pt_bits, int64_t pr_bits, int64_t pb_bits, int64_t pl_bits,
    int64_t mt_bits, int64_t mr_bits, int64_t mb_bits, int64_t ml_bits,
    int64_t op_bits)
{
    lui_widget_apply_style((LuiApp*)app, (int)id,
        lui_color((uint8_t)bg_r, (uint8_t)bg_g, (uint8_t)bg_b, (uint8_t)bg_a),
        lui_color((uint8_t)fg_r, (uint8_t)fg_g, (uint8_t)fg_b, (uint8_t)fg_a),
        lui_color((uint8_t)tc_r, (uint8_t)tc_g, (uint8_t)tc_b, (uint8_t)tc_a),
        lui_color((uint8_t)bc_r, (uint8_t)bc_g, (uint8_t)bc_b, (uint8_t)bc_a),
        (float)bits_to_double(bw_bits),
        lui_color((uint8_t)hbg_r, (uint8_t)hbg_g, (uint8_t)hbg_b, (uint8_t)hbg_a),
        lui_color((uint8_t)abg_r, (uint8_t)abg_g, (uint8_t)abg_b, (uint8_t)abg_a),
        lui_color((uint8_t)fb_r, (uint8_t)fb_g, (uint8_t)fb_b, (uint8_t)fb_a),
        lui_color((uint8_t)htc_r, (uint8_t)htc_g, (uint8_t)htc_b, (uint8_t)htc_a),
        (float)bits_to_double(cr_bits), (float)bits_to_double(sb_bits),
        lui_color((uint8_t)sc_r, (uint8_t)sc_g, (uint8_t)sc_b, (uint8_t)sc_a),
        (float)bits_to_double(fs_bits), (LuiTextAlign)(int)ta,
        (float)bits_to_double(pt_bits), (float)bits_to_double(pr_bits),
        (float)bits_to_double(pb_bits), (float)bits_to_double(pl_bits),
        (float)bits_to_double(mt_bits), (float)bits_to_double(mr_bits),
        (float)bits_to_double(mb_bits), (float)bits_to_double(ml_bits),
        (float)bits_to_double(op_bits));
}

/* ===== Callbacks ===== */

/* Click wrapper that passes app pointer as userdata to Dragon callback */
static void dragon_click_wrapper(int widget_id, void* userdata) {
    void** data = (void**)userdata;
    void (*dragon_func)(int64_t, void*) = (void (*)(int64_t, void*))data[0];
    void* app = data[1];
    if (dragon_func) {
        dragon_func((int64_t)widget_id, app);
    }
}

#define MAX_CLICK_SLOTS 128
static void* s_click_slots[MAX_CLICK_SLOTS][2];
static int s_click_slot_idx = 0;

FFI_EXPORT void long_ui_on_click(void* app, int64_t id, void* callback) {
    if (s_click_slot_idx < MAX_CLICK_SLOTS) {
        s_click_slots[s_click_slot_idx][0] = callback;
        s_click_slots[s_click_slot_idx][1] = app;
        lui_widget_on_click((LuiApp*)app, (int)id, dragon_click_wrapper, s_click_slots[s_click_slot_idx]);
        s_click_slot_idx++;
    }
}

/* Toast-based click binding: button click directly shows a toast */
typedef struct {
    LuiApp* app;
    char    message[256];
    uint8_t r, g, b;
} LuiToastClickData;

static LuiToastClickData s_toast_click_pool[64];
static int s_toast_click_idx = 0;

static void toast_click_handler(int widget_id, void* userdata) {
    LuiToastClickData* d = (LuiToastClickData*)userdata;
    lui_toast(d->app, d->message, lui_color(d->r, d->g, d->b, 255), 3000.0f);
}

FFI_EXPORT void long_ui_on_click_toast(void* app, int64_t id, const char* message, int64_t r, int64_t g, int64_t b) {
    if (s_toast_click_idx >= 64) return;
    LuiToastClickData* d = &s_toast_click_pool[s_toast_click_idx++];
    d->app = (LuiApp*)app;
    strncpy(d->message, message, 255);
    d->message[255] = '\0';
    d->r = (uint8_t)r;
    d->g = (uint8_t)g;
    d->b = (uint8_t)b;
    lui_widget_on_click((LuiApp*)app, (int)id, toast_click_handler, d);
}

/* ===== Toast ===== */

FFI_EXPORT void long_ui_toast(void* app, const char* msg, int64_t r, int64_t g, int64_t b) {
    lui_toast((LuiApp*)app, msg, lui_color((uint8_t)r, (uint8_t)g, (uint8_t)b, 255), 3000.0f);
}

/*
 * longui_app.c - Application lifecycle, widget management, themes, layout, rendering loop
 */
#define LONGUI_BUILD
#include "longui_internal.h"
#include <stdlib.h>
#include <string.h>
#include <stdio.h>
#include <math.h>

/* ========== Themes ========== */

void lui_theme_dark(LuiTheme* t) {
    t->bg            = lui_color(18, 18, 28, 255);
    t->surface       = lui_color(30, 30, 46, 255);
    t->card          = lui_color(42, 42, 60, 255);
    t->hover         = lui_color(51, 51, 74, 255);
    t->border        = lui_color(58, 58, 80, 255);
    t->text_primary  = lui_color(238, 238, 240, 255);
    t->text_secondary= lui_color(136, 136, 170, 255);
    t->accent        = lui_color(64, 128, 255, 255);
    t->success       = lui_color(46, 204, 113, 255);
    t->warning       = lui_color(255, 165, 0, 255);
    t->error         = lui_color(231, 76, 60, 255);
    t->corner_radius = 8.0f;
    t->shadow_blur   = 12.0f;
    t->font_size     = 14.0f;
}

void lui_theme_light(LuiTheme* t) {
    t->bg            = lui_color(245, 245, 248, 255);
    t->surface       = lui_color(255, 255, 255, 255);
    t->card          = lui_color(255, 255, 255, 255);
    t->hover         = lui_color(235, 235, 240, 255);
    t->border        = lui_color(218, 218, 225, 255);
    t->text_primary  = lui_color(28, 28, 38, 255);
    t->text_secondary= lui_color(108, 108, 128, 255);
    t->accent        = lui_color(50, 110, 240, 255);
    t->success       = lui_color(40, 180, 100, 255);
    t->warning       = lui_color(230, 150, 0, 255);
    t->error         = lui_color(220, 60, 50, 255);
    t->corner_radius = 8.0f;
    t->shadow_blur   = 8.0f;
    t->font_size     = 14.0f;
}

void lui_theme_purple(LuiTheme* t) {
    t->bg            = lui_color(20, 14, 30, 255);
    t->surface       = lui_color(32, 24, 48, 255);
    t->card          = lui_color(45, 35, 65, 255);
    t->hover         = lui_color(58, 45, 82, 255);
    t->border        = lui_color(70, 55, 95, 255);
    t->text_primary  = lui_color(235, 230, 245, 255);
    t->text_secondary= lui_color(150, 135, 175, 255);
    t->accent        = lui_color(140, 80, 255, 255);
    t->success       = lui_color(80, 210, 160, 255);
    t->warning       = lui_color(255, 180, 50, 255);
    t->error         = lui_color(255, 80, 80, 255);
    t->corner_radius = 10.0f;
    t->shadow_blur   = 16.0f;
    t->font_size     = 14.0f;
}

/* ========== Toast ========== */

#define MAX_TOASTS 8

typedef struct {
    char    text[256];
    LuiColor color;
    float   duration_ms;
    float   elapsed_ms;
    float   opacity;
    int     active;
} LuiToastEntry;

/* ========== App Structure ========== */

struct LuiApp {
    LuiWindow*      window;
    LuiDrawContext* draw;
    LuiTheme        theme;
    int             font_id;

    LuiWidget       widgets[LUI_MAX_WIDGETS];
    int             widget_count;
    int             root_id;

    int             focused_widget;
    int             hovered_widget;
    int             pressed_widget;

    float           mouse_x, mouse_y;
    int             mouse_down;

    int             running;
    double          last_time;
    float           dt_ms;

    LuiToastEntry   toasts[MAX_TOASTS];

    /* titlebar */
    int             titlebar_id;
    float           titlebar_height;
};

/* Forward declarations */
static void app_event(LuiWindow* win, const LuiEvent* ev, void* userdata);
static void app_layout(LuiApp* app, int id);
static void app_render_widget(LuiApp* app, int id);
static void app_update_anims(LuiApp* app, float dt_ms);
static int  widget_hit_test(LuiApp* app, int id, float mx, float my);

/* ========== App Lifecycle ========== */

LuiApp* lui_app_create(const char* title, int width, int height) {
    LuiApp* app = (LuiApp*)calloc(1, sizeof(LuiApp));
    if (!app) return NULL;

    app->window = lui_window_create(title, width, height, LUI_WINDOW_DEFAULT);
    if (!app->window) { free(app); return NULL; }

    app->draw = lui_draw_create();
    if (!app->draw) {
        lui_window_destroy(app->window);
        free(app);
        return NULL;
    }

    lui_theme_dark(&app->theme);
    app->focused_widget = -1;
    app->hovered_widget = -1;
    app->pressed_widget = -1;
    app->titlebar_id = -1;
    app->titlebar_height = 36.0f;
    app->font_id = -1;

    /* Create root panel */
    app->root_id = 0;
    LuiWidget* root = &app->widgets[0];
    memset(root, 0, sizeof(LuiWidget));
    root->id = 0;
    root->type = LUI_WIDGET_PANEL;
    root->parent_id = -1;
    root->visible = 1;
    root->enabled = 1;
    root->opacity = 1.0f;
    root->layout = LUI_LAYOUT_VERTICAL;
    root->bg_color = app->theme.bg;
    app->widget_count = 1;

    lui_window_set_callback(app->window, app_event, app);

    return app;
}

void lui_app_destroy(LuiApp* app) {
    if (!app) return;
    if (app->draw) lui_draw_destroy(app->draw);
    if (app->window) lui_window_destroy(app->window);
    free(app);
}

void lui_app_set_theme(LuiApp* app, const LuiTheme* theme) {
    if (app && theme) {
        app->theme = *theme;
        lui_app_refresh_theme(app);
    }
}

void lui_app_set_font(LuiApp* app, int font_id) {
    if (app) app->font_id = font_id;
}

const LuiTheme* lui_app_get_theme(const LuiApp* app) {
    return app ? &app->theme : NULL;
}

LuiWindow* lui_app_get_window(LuiApp* app) {
    return app ? app->window : NULL;
}

LuiDrawContext* lui_app_get_draw(LuiApp* app) {
    return app ? app->draw : NULL;
}

/* ========== Widget Management ========== */

static int alloc_widget(LuiApp* app) {
    if (app->widget_count >= LUI_MAX_WIDGETS) return -1;
    int id = app->widget_count++;
    LuiWidget* w = &app->widgets[id];
    memset(w, 0, sizeof(LuiWidget));
    w->id = id;
    w->visible = 1;
    w->enabled = 1;
    w->opacity = 1.0f;
    w->min_value = 0;
    w->max_value = 1.0f;
    return id;
}

static void attach_child(LuiApp* app, int parent_id, int child_id) {
    if (parent_id < 0) return;
    LuiWidget* p = &app->widgets[parent_id];
    if (p->child_count < LUI_MAX_CHILDREN) {
        p->children[p->child_count++] = child_id;
    }
    app->widgets[child_id].parent_id = parent_id;
}

int lui_widget_create(LuiApp* app, LuiWidgetType type, int parent_id) {
    int id = alloc_widget(app);
    if (id < 0) return -1;
    LuiWidget* w = &app->widgets[id];
    w->type = type;
    w->parent_id = parent_id;
    w->bg_color = app->theme.surface;
    w->fg_color = app->theme.text_primary;
    w->text_color = app->theme.text_primary;
    w->border_color = app->theme.border;
    w->corner_radius = app->theme.corner_radius;
    w->font_size = app->theme.font_size;
    w->font_id = app->font_id;
    if (parent_id >= 0) attach_child(app, parent_id, id);
    return id;
}

LuiWidget* lui_widget_get(LuiApp* app, int id) {
    if (!app || id < 0 || id >= app->widget_count) return NULL;
    return &app->widgets[id];
}

void lui_widget_destroy(LuiApp* app, int id) {
    if (!app || id < 0 || id >= app->widget_count) return;
    app->widgets[id].visible = 0;
    app->widgets[id].type = LUI_WIDGET_NONE;
}

/* ========== Convenience Creators ========== */

int lui_titlebar(LuiApp* app, const char* title) {
    int id = lui_widget_create(app, LUI_WIDGET_TITLEBAR, app->root_id);
    if (id < 0) return -1;
    LuiWidget* w = &app->widgets[id];
    if (title) strncpy(w->text, title, LUI_MAX_TEXT_LEN - 1);
    w->h = app->titlebar_height;
    w->bg_color = app->theme.surface;
    w->text_color = app->theme.text_primary;
    w->font_size = 13.0f;
    app->titlebar_id = id;
    return id;
}

int lui_panel(LuiApp* app, int parent_id) {
    int id = lui_widget_create(app, LUI_WIDGET_PANEL, parent_id);
    if (id < 0) return -1;
    LuiWidget* w = &app->widgets[id];
    w->layout = LUI_LAYOUT_VERTICAL;
    w->bg_color = (LuiColor){0, 0, 0, 0};
    w->stretch = 1;
    return id;
}

int lui_label(LuiApp* app, int parent_id, const char* text, float font_size) {
    int id = lui_widget_create(app, LUI_WIDGET_LABEL, parent_id);
    if (id < 0) return -1;
    LuiWidget* w = &app->widgets[id];
    if (text) strncpy(w->text, text, LUI_MAX_TEXT_LEN - 1);
    w->font_size = font_size > 0 ? font_size : app->theme.font_size;
    w->bg_color = (LuiColor){0, 0, 0, 0};
    w->h = w->font_size * 1.5f;
    return id;
}

int lui_button(LuiApp* app, int parent_id, const char* text, LuiButtonStyle style) {
    int id = lui_widget_create(app, LUI_WIDGET_BUTTON, parent_id);
    if (id < 0) return -1;
    LuiWidget* w = &app->widgets[id];
    if (text) strncpy(w->text, text, LUI_MAX_TEXT_LEN - 1);
    w->btn_style = style;
    w->h = 38.0f;
    w->corner_radius = 8.0f;
    w->font_size = 14.0f;

    switch (style) {
    case LUI_BTN_PRIMARY: {
        LuiColor ac = app->theme.accent;
        w->bg_color = ac;
        w->text_color = lui_color_rgb(255, 255, 255);
        w->hover_bg = lui_color(
            (uint8_t)(ac.r < 220 ? ac.r + 20 : 255),
            (uint8_t)(ac.g < 220 ? ac.g + 20 : 255),
            (uint8_t)(ac.b < 220 ? ac.b + 20 : 255), ac.a);
        w->active_bg = lui_color(
            (uint8_t)(ac.r * 0.8f), (uint8_t)(ac.g * 0.8f), (uint8_t)(ac.b * 0.85f), ac.a);
        break;
    }
    case LUI_BTN_SECONDARY:
        w->bg_color = app->theme.surface;
        w->text_color = app->theme.text_primary;
        w->hover_bg = app->theme.hover;
        break;
    case LUI_BTN_OUTLINE:
        w->bg_color = (LuiColor){0, 0, 0, 0};
        w->border_width = 1.5f;
        w->border_color = app->theme.accent;
        w->text_color = app->theme.accent;
        w->hover_bg = lui_color(app->theme.accent.r, app->theme.accent.g, app->theme.accent.b, 25);
        break;
    case LUI_BTN_TEXT:
        w->bg_color = (LuiColor){0, 0, 0, 0};
        w->text_color = app->theme.accent;
        w->hover_bg = lui_color(app->theme.accent.r, app->theme.accent.g, app->theme.accent.b, 20);
        break;
    }
    return id;
}

int lui_input(LuiApp* app, int parent_id, const char* placeholder) {
    int id = lui_widget_create(app, LUI_WIDGET_INPUT, parent_id);
    if (id < 0) return -1;
    LuiWidget* w = &app->widgets[id];
    if (placeholder) strncpy(w->placeholder, placeholder, LUI_MAX_TEXT_LEN - 1);
    w->h = 38.0f;
    w->corner_radius = 8.0f;
    w->bg_color = app->theme.surface;
    w->border_width = 1.0f;
    w->border_color = app->theme.border;
    w->font_size = 14.0f;
    w->padding_left = 12.0f;
    w->padding_right = 12.0f;
    return id;
}

int lui_toggle(LuiApp* app, int parent_id, const char* label) {
    int id = lui_widget_create(app, LUI_WIDGET_TOGGLE, parent_id);
    if (id < 0) return -1;
    LuiWidget* w = &app->widgets[id];
    if (label) strncpy(w->text, label, LUI_MAX_TEXT_LEN - 1);
    w->h = 28.0f;
    w->w = 200.0f;
    w->bg_color = (LuiColor){0, 0, 0, 0};
    return id;
}

int lui_slider(LuiApp* app, int parent_id, float min_val, float max_val, float initial) {
    int id = lui_widget_create(app, LUI_WIDGET_SLIDER, parent_id);
    if (id < 0) return -1;
    LuiWidget* w = &app->widgets[id];
    w->min_value = min_val;
    w->max_value = max_val;
    w->value = initial;
    w->h = 28.0f;
    w->bg_color = (LuiColor){0, 0, 0, 0};
    return id;
}

int lui_progress(LuiApp* app, int parent_id, float value) {
    int id = lui_widget_create(app, LUI_WIDGET_PROGRESS, parent_id);
    if (id < 0) return -1;
    LuiWidget* w = &app->widgets[id];
    w->value = value;
    w->h = 8.0f;
    w->corner_radius = 4.0f;
    w->bg_color = app->theme.surface;
    w->fg_color = app->theme.accent;
    return id;
}

int lui_card(LuiApp* app, int parent_id) {
    int id = lui_widget_create(app, LUI_WIDGET_CARD, parent_id);
    if (id < 0) return -1;
    LuiWidget* w = &app->widgets[id];
    w->layout = LUI_LAYOUT_VERTICAL;
    w->bg_color = app->theme.card;
    w->corner_radius = 12.0f;
    w->shadow_blur = app->theme.shadow_blur;
    w->shadow_color = lui_color(0, 0, 0, 60);
    w->padding_top = w->padding_right = w->padding_bottom = w->padding_left = 16.0f;
    w->spacing = 10.0f;
    return id;
}

int lui_divider(LuiApp* app, int parent_id, int horizontal) {
    int id = lui_widget_create(app, LUI_WIDGET_DIVIDER, parent_id);
    if (id < 0) return -1;
    LuiWidget* w = &app->widgets[id];
    if (horizontal) {
        w->h = 1.0f;
        w->stretch = 1;
    } else {
        w->w = 1.0f;
    }
    w->bg_color = app->theme.border;
    return id;
}

int lui_image_widget(LuiApp* app, int parent_id, const char* path, float w_size, float h_size) {
    int id = lui_widget_create(app, LUI_WIDGET_IMAGE, parent_id);
    if (id < 0) return -1;
    LuiWidget* w = &app->widgets[id];
    w->w = w_size;
    w->h = h_size;
    w->corner_radius = 0;
    if (path) {
        w->value = (float)lui_image_load(app->draw, path);
    }
    return id;
}

int lui_scroll_view(LuiApp* app, int parent_id, float w_size, float h_size) {
    int id = lui_widget_create(app, LUI_WIDGET_SCROLL_VIEW, parent_id);
    if (id < 0) return -1;
    LuiWidget* w = &app->widgets[id];
    w->w = w_size;
    w->h = h_size;
    w->layout = LUI_LAYOUT_VERTICAL;
    w->bg_color = (LuiColor){0, 0, 0, 0};
    return id;
}

/* ========== ListView / GridView / Table ========== */

static void list_ensure_capacity(LuiWidget* w, int need) {
    if (w->item_count + need > w->item_capacity) {
        int new_cap = w->item_capacity < 16 ? 16 : w->item_capacity * 2;
        while (new_cap < w->item_count + need) new_cap *= 2;
        w->items = (char**)realloc(w->items, new_cap * sizeof(char*));
        w->item_capacity = new_cap;
    }
}

int lui_listview(LuiApp* app, int parent_id, float w_size, float h_size, float item_height) {
    int id = lui_widget_create(app, LUI_WIDGET_LISTVIEW, parent_id);
    if (id < 0) return -1;
    LuiWidget* w = &app->widgets[id];
    w->w = w_size; w->h = h_size;
    w->item_height = item_height > 0 ? item_height : 32.0f;
    w->bg_color = app->theme.surface;
    w->corner_radius = 8.0f;
    w->selected_item = -1;
    w->font_size = 14.0f;
    return id;
}

int lui_gridview(LuiApp* app, int parent_id, float w_size, float h_size, int columns) {
    int id = lui_widget_create(app, LUI_WIDGET_GRIDVIEW, parent_id);
    if (id < 0) return -1;
    LuiWidget* w = &app->widgets[id];
    w->w = w_size; w->h = h_size;
    w->grid_columns = columns > 0 ? columns : 3;
    w->item_height = 80.0f;
    w->bg_color = (LuiColor){0, 0, 0, 0};
    w->corner_radius = 8.0f;
    w->selected_item = -1;
    w->font_size = 13.0f;
    return id;
}

int lui_table(LuiApp* app, int parent_id, float w_size, float h_size) {
    int id = lui_widget_create(app, LUI_WIDGET_TABLE, parent_id);
    if (id < 0) return -1;
    LuiWidget* w = &app->widgets[id];
    w->w = w_size; w->h = h_size;
    w->item_height = 36.0f;
    w->bg_color = app->theme.surface;
    w->corner_radius = 8.0f;
    w->font_size = 13.0f;
    w->selected_item = -1;
    return id;
}

void lui_list_add_item(LuiApp* app, int id, const char* text) {
    LuiWidget* w = lui_widget_get(app, id); if (!w || !text) return;
    list_ensure_capacity(w, 1);
    w->items[w->item_count] = _strdup(text);
    w->item_count++;
}

void lui_list_clear(LuiApp* app, int id) {
    LuiWidget* w = lui_widget_get(app, id); if (!w) return;
    for (int i = 0; i < w->item_count; i++) free(w->items[i]);
    w->item_count = 0;
    w->selected_item = -1;
}

int lui_list_get_selected(LuiApp* app, int id) {
    LuiWidget* w = lui_widget_get(app, id);
    return w ? w->selected_item : -1;
}

void lui_table_set_headers(LuiApp* app, int id, const char** headers, const float* widths, int count) {
    LuiWidget* w = lui_widget_get(app, id); if (!w) return;
    if (w->table_headers) { for (int i = 0; i < w->table_col_count; i++) free(w->table_headers[i]); free(w->table_headers); }
    if (w->table_col_widths) free(w->table_col_widths);
    w->table_col_count = count;
    w->table_headers = (char**)malloc(count * sizeof(char*));
    w->table_col_widths = (float*)malloc(count * sizeof(float));
    for (int i = 0; i < count; i++) {
        w->table_headers[i] = _strdup(headers[i]);
        w->table_col_widths[i] = widths ? widths[i] : (w->w / count);
    }
}

void lui_table_add_row(LuiApp* app, int id, const char** cells, int count) {
    LuiWidget* w = lui_widget_get(app, id); if (!w) return;
    list_ensure_capacity(w, count);
    for (int i = 0; i < count; i++) {
        w->items[w->item_count++] = _strdup(cells[i]);
    }
}

void lui_table_clear(LuiApp* app, int id) {
    lui_list_clear(app, id);
}

void lui_progress_animate_to(LuiApp* app, int id, float target, float speed) {
    LuiWidget* w = lui_widget_get(app, id); if (!w) return;
    w->max_value = target;
    w->min_value = speed > 0 ? speed : 0.5f;
}

/* ========== Toast ========== */

void lui_toast(LuiApp* app, const char* message, LuiColor color, float duration_ms) {
    if (!app || !message) return;
    for (int i = 0; i < MAX_TOASTS; i++) {
        if (!app->toasts[i].active) {
            LuiToastEntry* t = &app->toasts[i];
            strncpy(t->text, message, 255);
            t->color = color;
            t->duration_ms = duration_ms > 0 ? duration_ms : 3000.0f;
            t->elapsed_ms = 0;
            t->opacity = 0;
            t->active = 1;
            return;
        }
    }
}

/* ========== Dialog ========== */

int lui_dialog(LuiApp* app, const char* title, const char* message) {
    int id = lui_widget_create(app, LUI_WIDGET_DIALOG, -1);
    if (id < 0) return -1;
    LuiWidget* w = &app->widgets[id];
    if (title) strncpy(w->text, title, LUI_MAX_TEXT_LEN - 1);
    if (message) strncpy(w->placeholder, message, LUI_MAX_TEXT_LEN - 1);
    w->w = 400; w->h = 200;
    w->corner_radius = 12.0f;
    w->bg_color = app->theme.card;
    w->shadow_blur = 24.0f;
    w->shadow_color = lui_color(0, 0, 0, 100);
    w->visible = 0;
    return id;
}

void lui_dialog_show(LuiApp* app, int id) {
    LuiWidget* w = lui_widget_get(app, id);
    if (w && w->type == LUI_WIDGET_DIALOG) w->visible = 1;
}

void lui_dialog_hide(LuiApp* app, int id) {
    LuiWidget* w = lui_widget_get(app, id);
    if (w && w->type == LUI_WIDGET_DIALOG) w->visible = 0;
}

/* ========== Property Setters ========== */

void lui_widget_set_pos(LuiApp* app, int id, float x, float y) {
    LuiWidget* w = lui_widget_get(app, id); if (!w) return;
    w->x = x; w->y = y;
}
void lui_widget_set_size(LuiApp* app, int id, float w_v, float h_v) {
    LuiWidget* w = lui_widget_get(app, id); if (!w) return;
    w->w = w_v; w->h = h_v;
}
void lui_widget_set_bg(LuiApp* app, int id, LuiColor c) {
    LuiWidget* w = lui_widget_get(app, id); if (w) w->bg_color = c;
}
void lui_widget_set_fg(LuiApp* app, int id, LuiColor c) {
    LuiWidget* w = lui_widget_get(app, id); if (w) w->fg_color = c;
}
void lui_widget_set_text(LuiApp* app, int id, const char* text) {
    LuiWidget* w = lui_widget_get(app, id); if (!w || !text) return;
    strncpy(w->text, text, LUI_MAX_TEXT_LEN - 1);
}
const char* lui_widget_get_text(LuiApp* app, int id) {
    LuiWidget* w = lui_widget_get(app, id);
    return w ? w->text : "";
}
void lui_widget_set_font_size(LuiApp* app, int id, float s) {
    LuiWidget* w = lui_widget_get(app, id); if (w) w->font_size = s;
}
void lui_widget_set_corner_radius(LuiApp* app, int id, float r) {
    LuiWidget* w = lui_widget_get(app, id); if (w) w->corner_radius = r;
}
void lui_widget_set_padding(LuiApp* app, int id, float t, float r, float b, float l) {
    LuiWidget* w = lui_widget_get(app, id); if (!w) return;
    w->padding_top = t; w->padding_right = r; w->padding_bottom = b; w->padding_left = l;
}
void lui_widget_set_spacing(LuiApp* app, int id, float s) {
    LuiWidget* w = lui_widget_get(app, id); if (w) w->spacing = s;
}
void lui_widget_set_layout(LuiApp* app, int id, LuiLayoutMode m) {
    LuiWidget* w = lui_widget_get(app, id); if (w) w->layout = m;
}
void lui_widget_set_align(LuiApp* app, int id, LuiAlignment a) {
    LuiWidget* w = lui_widget_get(app, id); if (w) w->align = a;
}
void lui_widget_set_visible(LuiApp* app, int id, int v) {
    LuiWidget* w = lui_widget_get(app, id); if (w) w->visible = v;
}
void lui_widget_set_enabled(LuiApp* app, int id, int e) {
    LuiWidget* w = lui_widget_get(app, id); if (w) w->enabled = e;
}
void lui_widget_set_value(LuiApp* app, int id, float v) {
    LuiWidget* w = lui_widget_get(app, id); if (w) w->value = v;
}
float lui_widget_get_value(LuiApp* app, int id) {
    LuiWidget* w = lui_widget_get(app, id); return w ? w->value : 0;
}
void lui_widget_set_shadow(LuiApp* app, int id, float blur, LuiColor c) {
    LuiWidget* w = lui_widget_get(app, id); if (!w) return;
    w->shadow_blur = blur; w->shadow_color = c;
}
void lui_widget_set_border(LuiApp* app, int id, float width, LuiColor c) {
    LuiWidget* w = lui_widget_get(app, id); if (!w) return;
    w->border_width = width; w->border_color = c;
}
void lui_widget_set_opacity(LuiApp* app, int id, float o) {
    LuiWidget* w = lui_widget_get(app, id); if (w) w->opacity = o;
}
void lui_widget_set_stretch(LuiApp* app, int id, int s) {
    LuiWidget* w = lui_widget_get(app, id); if (w) w->stretch = s;
}
void lui_widget_set_toggled(LuiApp* app, int id, int t) {
    LuiWidget* w = lui_widget_get(app, id); if (w) w->toggled = t;
}
int lui_widget_get_toggled(LuiApp* app, int id) {
    LuiWidget* w = lui_widget_get(app, id); return w ? w->toggled : 0;
}

/* State-aware style setters */
void lui_widget_set_hover_bg(LuiApp* app, int id, LuiColor c) {
    LuiWidget* w = lui_widget_get(app, id); if (w) w->hover_bg = c;
}
void lui_widget_set_hover_fg(LuiApp* app, int id, LuiColor c) {
    LuiWidget* w = lui_widget_get(app, id); if (w) w->hover_fg = c;
}
void lui_widget_set_hover_border(LuiApp* app, int id, LuiColor c) {
    LuiWidget* w = lui_widget_get(app, id); if (w) w->hover_border_color = c;
}
void lui_widget_set_active_bg(LuiApp* app, int id, LuiColor c) {
    LuiWidget* w = lui_widget_get(app, id); if (w) w->active_bg = c;
}
void lui_widget_set_active_fg(LuiApp* app, int id, LuiColor c) {
    LuiWidget* w = lui_widget_get(app, id); if (w) w->active_fg = c;
}
void lui_widget_set_focus_border(LuiApp* app, int id, LuiColor c) {
    LuiWidget* w = lui_widget_get(app, id); if (w) w->focus_border_color = c;
}
void lui_widget_set_disabled_bg(LuiApp* app, int id, LuiColor c) {
    LuiWidget* w = lui_widget_get(app, id); if (w) w->disabled_bg = c;
}
void lui_widget_set_disabled_fg(LuiApp* app, int id, LuiColor c) {
    LuiWidget* w = lui_widget_get(app, id); if (w) w->disabled_fg = c;
}
void lui_widget_set_hover_text_color(LuiApp* app, int id, LuiColor c) {
    LuiWidget* w = lui_widget_get(app, id); if (w) w->hover_text_color = c;
}
void lui_widget_set_text_color(LuiApp* app, int id, LuiColor c) {
    LuiWidget* w = lui_widget_get(app, id); if (w) w->text_color = c;
}
void lui_widget_set_text_align(LuiApp* app, int id, LuiTextAlign a) {
    LuiWidget* w = lui_widget_get(app, id); if (w) w->text_align = a;
}
void lui_widget_set_margin(LuiApp* app, int id, float t, float r, float b, float l) {
    LuiWidget* w = lui_widget_get(app, id); if (!w) return;
    w->margin_top = t; w->margin_right = r; w->margin_bottom = b; w->margin_left = l;
}
void lui_widget_set_min_size(LuiApp* app, int id, float min_w, float min_h) {
    LuiWidget* w = lui_widget_get(app, id); if (!w) return;
    w->min_width = min_w; w->min_height = min_h;
}
void lui_widget_set_max_size(LuiApp* app, int id, float max_w, float max_h) {
    LuiWidget* w = lui_widget_get(app, id); if (!w) return;
    w->max_width = max_w; w->max_height = max_h;
}

void lui_widget_apply_style(LuiApp* app, int id,
    LuiColor bg, LuiColor fg, LuiColor text_color,
    LuiColor border_color, float border_width,
    LuiColor hover_bg, LuiColor active_bg, LuiColor focus_border,
    LuiColor hover_text_color,
    float corner_radius, float shadow_blur, LuiColor shadow_color,
    float font_size, LuiTextAlign text_align,
    float padding_top, float padding_right, float padding_bottom, float padding_left,
    float margin_top, float margin_right, float margin_bottom, float margin_left,
    float opacity)
{
    LuiWidget* w = lui_widget_get(app, id); if (!w) return;
    if (color_is_set(bg))           w->bg_color = bg;
    if (color_is_set(fg))           w->fg_color = fg;
    if (color_is_set(text_color))   w->text_color = text_color;
    if (color_is_set(border_color)) { w->border_color = border_color; }
    if (border_width >= 0)          w->border_width = border_width;
    if (color_is_set(hover_bg))     w->hover_bg = hover_bg;
    if (color_is_set(active_bg))    w->active_bg = active_bg;
    if (color_is_set(focus_border)) w->focus_border_color = focus_border;
    if (color_is_set(hover_text_color)) w->hover_text_color = hover_text_color;
    if (corner_radius >= 0)         w->corner_radius = corner_radius;
    if (shadow_blur >= 0)           { w->shadow_blur = shadow_blur; w->shadow_color = shadow_color; }
    if (font_size > 0)              w->font_size = font_size;
    w->text_align = text_align;
    if (padding_top >= 0)   w->padding_top = padding_top;
    if (padding_right >= 0) w->padding_right = padding_right;
    if (padding_bottom >= 0) w->padding_bottom = padding_bottom;
    if (padding_left >= 0)  w->padding_left = padding_left;
    w->margin_top = margin_top;
    w->margin_right = margin_right;
    w->margin_bottom = margin_bottom;
    w->margin_left = margin_left;
    if (opacity > 0)    w->opacity = opacity;
}

/* Theme refresh: walk the widget tree and reapply theme defaults */
static void refresh_widget_theme(LuiApp* app, int id) {
    LuiWidget* w = &app->widgets[id];
    if (w->type == LUI_WIDGET_NONE) return;
    const LuiTheme* t = &app->theme;

    switch (w->type) {
    case LUI_WIDGET_PANEL:
    case LUI_WIDGET_SCROLL_VIEW:
        w->text_color = t->text_primary;
        break;
    case LUI_WIDGET_LABEL:
        w->text_color = t->text_primary;
        break;
    case LUI_WIDGET_CARD:
        w->bg_color = t->card;
        w->text_color = t->text_primary;
        break;
    case LUI_WIDGET_BUTTON:
        switch (w->btn_style) {
        case LUI_BTN_PRIMARY: {
            LuiColor ac = t->accent;
            w->bg_color = ac;
            w->text_color = lui_color_rgb(255, 255, 255);
            w->hover_bg = lui_color(
                (uint8_t)(ac.r < 220 ? ac.r + 20 : 255),
                (uint8_t)(ac.g < 220 ? ac.g + 20 : 255),
                (uint8_t)(ac.b < 220 ? ac.b + 20 : 255), ac.a);
            w->active_bg = lui_color(
                (uint8_t)(ac.r * 0.8f), (uint8_t)(ac.g * 0.8f), (uint8_t)(ac.b * 0.85f), ac.a);
            break;
        }
        case LUI_BTN_SECONDARY:
            w->bg_color = t->surface;
            w->text_color = t->text_primary;
            w->hover_bg = t->hover;
            break;
        case LUI_BTN_OUTLINE:
            w->bg_color = (LuiColor){0, 0, 0, 0};
            w->border_color = t->accent;
            w->text_color = t->accent;
            w->hover_bg = lui_color(t->accent.r, t->accent.g, t->accent.b, 25);
            break;
        case LUI_BTN_TEXT:
            w->bg_color = (LuiColor){0, 0, 0, 0};
            w->text_color = t->accent;
            w->hover_bg = lui_color(t->accent.r, t->accent.g, t->accent.b, 20);
            break;
        }
        w->corner_radius = t->corner_radius;
        break;
    case LUI_WIDGET_INPUT:
        w->bg_color = t->surface;
        w->border_color = t->border;
        w->text_color = t->text_primary;
        w->corner_radius = t->corner_radius;
        break;
    case LUI_WIDGET_TITLEBAR:
        w->bg_color = t->surface;
        w->text_color = t->text_primary;
        break;
    case LUI_WIDGET_DIVIDER:
        w->bg_color = t->border;
        break;
    case LUI_WIDGET_LISTVIEW:
    case LUI_WIDGET_TABLE:
        w->bg_color = t->surface;
        w->text_color = t->text_primary;
        break;
    case LUI_WIDGET_PROGRESS:
        w->bg_color = t->surface;
        w->fg_color = t->accent;
        break;
    default:
        break;
    }
    w->font_size = w->font_size > 0 ? w->font_size : t->font_size;

    for (int i = 0; i < w->child_count; i++)
        refresh_widget_theme(app, w->children[i]);
}

void lui_app_refresh_theme(LuiApp* app) {
    if (!app) return;
    app->widgets[0].bg_color = app->theme.bg;
    for (int i = 1; i < app->widget_count; i++)
        refresh_widget_theme(app, i);
}

/* ========== Callbacks ========== */

void lui_widget_on_click(LuiApp* app, int id, LuiClickCallback cb, void* ud) {
    LuiWidget* w = lui_widget_get(app, id); if (!w) return;
    w->on_click = cb; w->click_userdata = ud;
}
void lui_widget_on_value_change(LuiApp* app, int id, LuiValueCallback cb, void* ud) {
    LuiWidget* w = lui_widget_get(app, id); if (!w) return;
    w->on_value_change = cb; w->value_userdata = ud;
}
void lui_widget_on_text_change(LuiApp* app, int id, LuiTextCallback cb, void* ud) {
    LuiWidget* w = lui_widget_get(app, id); if (!w) return;
    w->on_text_change = cb; w->text_userdata = ud;
}

/* ========== Layout Engine ========== */

/* Compute content-based size for a container (bottom-up pass) */
static float measure_content_size(LuiApp* app, int id, int axis) {
    LuiWidget* w = &app->widgets[id];
    if (!w->visible || w->type == LUI_WIDGET_NONE || w->child_count == 0)
        return 0;

    float total = 0;
    float max_cross = 0;
    int visible = 0;

    for (int i = 0; i < w->child_count; i++) {
        LuiWidget* child = &app->widgets[w->children[i]];
        if (!child->visible) continue;

        float ch = child->h;
        float cw = child->w;
        if (ch <= 0 && child->child_count > 0) {
            ch = measure_content_size(app, w->children[i], 1)
                 + child->padding_top + child->padding_bottom;
        }
        if (cw <= 0 && child->child_count > 0) {
            cw = measure_content_size(app, w->children[i], 0)
                 + child->padding_left + child->padding_right;
        }

        float m_main = (w->layout == LUI_LAYOUT_VERTICAL)
            ? (child->margin_top + child->margin_bottom)
            : (child->margin_left + child->margin_right);
        float m_cross = (w->layout == LUI_LAYOUT_VERTICAL)
            ? (child->margin_left + child->margin_right)
            : (child->margin_top + child->margin_bottom);

        if (visible > 0) total += w->spacing;
        visible++;

        if (w->layout == LUI_LAYOUT_VERTICAL) {
            total += ch + m_main;
            float full_w = cw + m_cross;
            if (full_w > max_cross) max_cross = full_w;
        } else if (w->layout == LUI_LAYOUT_HORIZONTAL) {
            total += cw + m_main;
            float full_h = ch + m_cross;
            if (full_h > max_cross) max_cross = full_h;
        }
    }

    return (axis == 0)
        ? ((w->layout == LUI_LAYOUT_HORIZONTAL) ? total : max_cross)
        : ((w->layout == LUI_LAYOUT_VERTICAL) ? total : max_cross);
}

static void apply_size_constraints(LuiWidget* w) {
    if (w->min_width > 0 && w->w < w->min_width) w->w = w->min_width;
    if (w->min_height > 0 && w->h < w->min_height) w->h = w->min_height;
    if (w->max_width > 0 && w->w > w->max_width) w->w = w->max_width;
    if (w->max_height > 0 && w->h > w->max_height) w->h = w->max_height;
}

static void app_layout(LuiApp* app, int id) {
    LuiWidget* w = &app->widgets[id];
    if (!w->visible || w->type == LUI_WIDGET_NONE) return;

    if (w->h <= 0 && w->child_count > 0 && !w->stretch) {
        w->h = measure_content_size(app, id, 1)
               + w->padding_top + w->padding_bottom;
    }
    if (w->w <= 0 && w->child_count > 0 && !w->stretch) {
        w->w = measure_content_size(app, id, 0)
               + w->padding_left + w->padding_right;
    }
    apply_size_constraints(w);

    float cx = w->x + w->padding_left;
    float cy = w->y + w->padding_top;
    float avail_w = w->w - w->padding_left - w->padding_right;
    float avail_h = w->h - w->padding_top - w->padding_bottom;
    if (avail_w < 0) avail_w = 0;
    if (avail_h < 0) avail_h = 0;

    for (int i = 0; i < w->child_count; i++) {
        LuiWidget* child = &app->widgets[w->children[i]];
        if (!child->visible) continue;
        if (child->h <= 0 && child->child_count > 0 && !child->stretch) {
            child->h = measure_content_size(app, w->children[i], 1)
                       + child->padding_top + child->padding_bottom;
        }
    }

    int stretch_count = 0;
    float fixed_size = 0;
    int visible = 0;
    for (int i = 0; i < w->child_count; i++) {
        LuiWidget* child = &app->widgets[w->children[i]];
        if (!child->visible) continue;
        if (visible > 0) fixed_size += w->spacing;
        visible++;
        if (child->stretch)
            stretch_count++;
        else {
            if (w->layout == LUI_LAYOUT_VERTICAL)
                fixed_size += child->h + child->margin_top + child->margin_bottom;
            else if (w->layout == LUI_LAYOUT_HORIZONTAL)
                fixed_size += child->w + child->margin_left + child->margin_right;
        }
    }

    float stretch_size = 0;
    if (stretch_count > 0) {
        float total = (w->layout == LUI_LAYOUT_VERTICAL) ? avail_h : avail_w;
        stretch_size = (total - fixed_size) / stretch_count;
        if (stretch_size < 0) stretch_size = 0;
    }

    float sy = w->scroll_y;

    float offset = 0;
    for (int i = 0; i < w->child_count; i++) {
        LuiWidget* child = &app->widgets[w->children[i]];
        if (!child->visible) continue;

        if (w->layout == LUI_LAYOUT_VERTICAL) {
            offset += child->margin_top;
            child->x = cx + child->margin_left;
            child->y = cy + offset - sy;
            int has_fixed_w = (child->type == LUI_WIDGET_BUTTON ||
                               child->type == LUI_WIDGET_IMAGE ||
                               child->type == LUI_WIDGET_TOGGLE);
            if (child->stretch || !has_fixed_w)
                child->w = avail_w - child->margin_left - child->margin_right;
            if (child->stretch) child->h = stretch_size;
            apply_size_constraints(child);
            offset += child->h + child->margin_bottom + w->spacing;
        } else if (w->layout == LUI_LAYOUT_HORIZONTAL) {
            offset += child->margin_left;
            child->x = cx + offset;
            child->y = cy + child->margin_top;
            if (child->stretch) child->w = stretch_size;
            int has_fixed_h = (child->type == LUI_WIDGET_DIVIDER);
            if (child->stretch || !has_fixed_h)
                child->h = avail_h - child->margin_top - child->margin_bottom;
            apply_size_constraints(child);
            offset += child->w + child->margin_right + w->spacing;
        } else {
            child->x += w->x;
            child->y += w->y;
        }

        if (w->layout == LUI_LAYOUT_VERTICAL && w->align == LUI_ALIGN_CENTER) {
            child->x = cx + (avail_w - child->w) * 0.5f;
        }
        if (w->layout == LUI_LAYOUT_HORIZONTAL && w->align == LUI_ALIGN_CENTER) {
            child->y = cy + (avail_h - child->h) * 0.5f;
        }

        app_layout(app, w->children[i]);
    }

    if (w->layout == LUI_LAYOUT_VERTICAL && w->child_count > 0) {
        w->content_h = offset - w->spacing + w->padding_top + w->padding_bottom;
    }
}

/* ========== Style Resolution Helpers ========== */

static int color_is_set(LuiColor c) {
    return c.a > 0 || c.r > 0 || c.g > 0 || c.b > 0;
}

static LuiColor resolve_bg(LuiApp* app, LuiWidget* w) {
    float ht = w->_hover_t;
    float pt = w->_press_t;
    LuiColor base = w->bg_color;

    if (!w->enabled && color_is_set(w->disabled_bg))
        return w->disabled_bg;

    LuiColor hover = color_is_set(w->hover_bg) ? w->hover_bg : app->theme.hover;
    LuiColor active = color_is_set(w->active_bg) ? w->active_bg :
        lui_color((uint8_t)(base.r * 0.85f), (uint8_t)(base.g * 0.85f), (uint8_t)(base.b * 0.85f), base.a);

    LuiColor result = base;
    result = lui_color_lerp(result, hover, ht * (1.0f - pt));
    result = lui_color_lerp(result, active, pt);
    return result;
}

static LuiColor resolve_text_color(LuiApp* app, LuiWidget* w) {
    if (!w->enabled && color_is_set(w->disabled_fg))
        return w->disabled_fg;
    float ht = w->_hover_t;
    if (ht > 0.01f && color_is_set(w->hover_text_color))
        return lui_color_lerp(w->text_color, w->hover_text_color, ht);
    return w->text_color;
}

static LuiColor resolve_border(LuiApp* app, LuiWidget* w) {
    float ft = w->_focus_t;
    float ht = w->_hover_t;
    LuiColor base = w->border_color;

    if (ft > 0.01f) {
        LuiColor fc = color_is_set(w->focus_border_color) ? w->focus_border_color : app->theme.accent;
        return lui_color_lerp(base, fc, ft);
    }
    if (ht > 0.01f && color_is_set(w->hover_border_color))
        return lui_color_lerp(base, w->hover_border_color, ht);
    return base;
}

/* ========== Widget Rendering ========== */

static void render_titlebar(LuiApp* app, LuiWidget* w) {
    LuiDrawContext* d = app->draw;
    lui_draw_rect(d, w->x, w->y, w->w, w->h, 0, w->bg_color);

    /* Title text */
    if (w->text[0] && app->font_id >= 0) {
        lui_draw_text(d, w->text, w->x + 14, w->y + (w->h - w->font_size) * 0.5f - 2,
                      w->font_size, w->text_color, app->font_id);
    }

    /* Window control buttons */
    float bw = 46, bh = w->h;
    float bx = w->x + w->w - bw * 3;

    /* Minimize */
    LuiColor btn_color = lui_color(255, 255, 255, 0);
    if (app->mouse_x >= bx && app->mouse_x < bx + bw &&
        app->mouse_y >= w->y && app->mouse_y < w->y + bh)
        btn_color = lui_color(255, 255, 255, 25);
    lui_draw_rect(d, bx, w->y, bw, bh, 0, btn_color);
    lui_draw_line(d, bx + 18, w->y + bh * 0.5f, bx + bw - 18, w->y + bh * 0.5f,
                  1.5f, app->theme.text_secondary);

    /* Maximize */
    bx += bw;
    btn_color = lui_color(255, 255, 255, 0);
    if (app->mouse_x >= bx && app->mouse_x < bx + bw &&
        app->mouse_y >= w->y && app->mouse_y < w->y + bh)
        btn_color = lui_color(255, 255, 255, 25);
    lui_draw_rect(d, bx, w->y, bw, bh, 0, btn_color);
    lui_draw_rect_outline(d, bx + 16, w->y + 10, bw - 32, bh - 20, 1.5f, 1.5f, app->theme.text_secondary);

    /* Close */
    bx += bw;
    btn_color = lui_color(255, 255, 255, 0);
    if (app->mouse_x >= bx && app->mouse_x < bx + bw &&
        app->mouse_y >= w->y && app->mouse_y < w->y + bh)
        btn_color = lui_color(232, 17, 35, 255);
    lui_draw_rect(d, bx, w->y, bw, bh, 0, btn_color);
    float cx = bx + bw * 0.5f, cy_v = w->y + bh * 0.5f;
    float cs = 5.0f;
    LuiColor xc = (btn_color.a > 0) ? lui_color_rgb(255, 255, 255) : app->theme.text_secondary;
    lui_draw_line(d, cx - cs, cy_v - cs, cx + cs, cy_v + cs, 1.5f, xc);
    lui_draw_line(d, cx + cs, cy_v - cs, cx - cs, cy_v + cs, 1.5f, xc);

    /* Set drag region */
    lui_window_set_drag_region(app->window, w->x, w->y, w->w - bw * 3, w->h);
}

static void render_button(LuiApp* app, LuiWidget* w) {
    LuiDrawContext* d = app->draw;
    LuiColor bg = resolve_bg(app, w);
    LuiColor tc = resolve_text_color(app, w);
    LuiColor bc = resolve_border(app, w);

    if (w->shadow_blur > 0)
        lui_draw_shadow(d, w->x, w->y + 2, w->w, w->h, w->corner_radius,
                        w->shadow_blur, 0, w->shadow_color);

    lui_draw_rect(d, w->x, w->y, w->w, w->h, w->corner_radius, bg);

    if (w->border_width > 0)
        lui_draw_rect_outline(d, w->x, w->y, w->w, w->h, w->corner_radius,
                              w->border_width, bc);

    if (w->text[0] && app->font_id >= 0) {
        float tw = lui_text_width(d, w->text, w->font_size, app->font_id);
        float tx;
        switch (w->text_align) {
        case LUI_TEXT_ALIGN_LEFT:   tx = w->x + w->padding_left; break;
        case LUI_TEXT_ALIGN_RIGHT:  tx = w->x + w->w - tw - w->padding_right; break;
        default:                    tx = w->x + (w->w - tw) * 0.5f; break;
        }
        float ty = w->y + (w->h - w->font_size) * 0.5f - 2;
        lui_draw_text(d, w->text, tx, ty, w->font_size, tc, app->font_id);
    }
}

static void render_label(LuiApp* app, LuiWidget* w) {
    if (w->text[0] && app->font_id >= 0) {
        LuiDrawContext* d = app->draw;
        LuiColor tc = resolve_text_color(app, w);
        float tx;
        switch (w->text_align) {
        case LUI_TEXT_ALIGN_CENTER: {
            float tw = lui_text_width(d, w->text, w->font_size, app->font_id);
            tx = w->x + (w->w - tw) * 0.5f;
            break;
        }
        case LUI_TEXT_ALIGN_RIGHT: {
            float tw = lui_text_width(d, w->text, w->font_size, app->font_id);
            tx = w->x + w->w - tw;
            break;
        }
        default: tx = w->x; break;
        }
        if (w->bg_color.a > 0)
            lui_draw_rect(d, w->x, w->y, w->w, w->h, w->corner_radius, w->bg_color);
        lui_draw_text(d, w->text, tx, w->y, w->font_size, tc, app->font_id);
    }
}

static void render_input(LuiApp* app, LuiWidget* w) {
    LuiDrawContext* d = app->draw;
    LuiColor bc = resolve_border(app, w);
    float bw = w->border_width + w->_focus_t * 0.5f;
    LuiColor cursor_color = color_is_set(w->focus_border_color) ? w->focus_border_color : app->theme.accent;

    lui_draw_rect(d, w->x, w->y, w->w, w->h, w->corner_radius, w->bg_color);
    lui_draw_rect_outline(d, w->x, w->y, w->w, w->h, w->corner_radius, bw, bc);

    float tx = w->x + w->padding_left;
    float ty = w->y + (w->h - w->font_size) * 0.5f - 2;

    if (app->font_id >= 0) {
        if (w->text[0]) {
            lui_draw_text(d, w->text, tx, ty, w->font_size, w->text_color, app->font_id);
            if (w->input_active) {
                double blink = fmod(lui_get_time() * 2.0, 2.0);
                if (blink < 1.2) {
                    float cw = lui_text_width(d, w->text, w->font_size, app->font_id);
                    lui_draw_rect(d, tx + cw + 1, w->y + 8, 1.5f, w->h - 16, 0, cursor_color);
                }
            }
        } else if (w->placeholder[0]) {
            lui_draw_text(d, w->placeholder, tx, ty, w->font_size,
                          app->theme.text_secondary, app->font_id);
            if (w->input_active) {
                double blink = fmod(lui_get_time() * 2.0, 2.0);
                if (blink < 1.2) {
                    lui_draw_rect(d, tx, w->y + 8, 1.5f, w->h - 16, 0, cursor_color);
                }
            }
        }
    }
}

static void render_toggle(LuiApp* app, LuiWidget* w) {
    LuiDrawContext* d = app->draw;
    float toggle_w = 44, toggle_h = 22;

    LuiColor label_color = resolve_text_color(app, w);
    if (!color_is_set(label_color)) label_color = app->theme.text_primary;

    if (w->text[0] && app->font_id >= 0) {
        lui_draw_text(d, w->text, w->x, w->y + (w->h - w->font_size) * 0.5f - 2,
                      w->font_size, label_color, app->font_id);
    }

    float tx = w->x + w->w - toggle_w;
    float ty = w->y + (w->h - toggle_h) * 0.5f;
    float thumb_r = toggle_h * 0.5f - 3;

    float tt = w->_toggle_t;
    LuiColor track_off = app->theme.border;
    LuiColor track_on = color_is_set(w->fg_color) ? w->fg_color : app->theme.accent;
    LuiColor track = lui_color_lerp(track_off, track_on, tt);
    lui_draw_rect(d, tx, ty, toggle_w, toggle_h, toggle_h * 0.5f, track);

    float off_x = tx + thumb_r + 3;
    float on_x = tx + toggle_w - thumb_r - 3;
    float thumb_x = off_x + (on_x - off_x) * tt;
    lui_draw_circle(d, thumb_x, ty + toggle_h * 0.5f, thumb_r, lui_color_rgb(255, 255, 255));
}

/* ========== ListView ========== */

static void render_listview(LuiApp* app, LuiWidget* w) {
    LuiDrawContext* d = app->draw;
    lui_draw_rect(d, w->x, w->y, w->w, w->h, w->corner_radius, w->bg_color);

    if (!w->items || w->item_count == 0) return;

    lui_draw_save(d);
    lui_draw_set_clip(d, w->x, w->y, w->w, w->h);

    float ih = w->item_height;
    int first = (int)(w->scroll_y / ih);
    int visible = (int)(w->h / ih) + 2;
    if (first < 0) first = 0;

    for (int i = first; i < w->item_count && i < first + visible; i++) {
        float iy = w->y + i * ih - w->scroll_y;
        if (iy + ih < w->y || iy > w->y + w->h) continue;

        if (i == w->selected_item) {
            lui_draw_rect(d, w->x + 2, iy + 1, w->w - 4, ih - 2, 4, app->theme.accent);
        } else if (i % 2 == 1) {
            lui_draw_rect(d, w->x + 2, iy + 1, w->w - 4, ih - 2, 4,
                          lui_color(255, 255, 255, 5));
        }

        if (app->font_id >= 0 && w->items[i]) {
            LuiColor tc = (i == w->selected_item) ? lui_color_rgb(255, 255, 255) : app->theme.text_primary;
            lui_draw_text(d, w->items[i], w->x + 12, iy + (ih - w->font_size) * 0.5f - 2,
                          w->font_size, tc, app->font_id);
        }
    }

    lui_draw_restore(d);
}

/* ========== GridView ========== */

static void render_gridview(LuiApp* app, LuiWidget* w) {
    LuiDrawContext* d = app->draw;

    if (!w->items || w->item_count == 0) return;

    lui_draw_save(d);
    lui_draw_set_clip(d, w->x, w->y, w->w, w->h);

    int cols = w->grid_columns > 0 ? w->grid_columns : 3;
    float gap = w->spacing > 0 ? w->spacing : 8.0f;
    float cell_w = (w->w - gap * (cols - 1)) / cols;
    float cell_h = w->item_height;

    int first_row = (int)(w->scroll_y / (cell_h + gap));
    int visible_rows = (int)(w->h / (cell_h + gap)) + 2;
    if (first_row < 0) first_row = 0;

    for (int i = 0; i < w->item_count; i++) {
        int row = i / cols;
        int col = i % cols;

        if (row < first_row || row > first_row + visible_rows) continue;

        float cx = w->x + col * (cell_w + gap);
        float cy = w->y + row * (cell_h + gap) - w->scroll_y;

        if (cy + cell_h < w->y || cy > w->y + w->h) continue;

        LuiColor bg = (i == w->selected_item) ? app->theme.accent : app->theme.card;
        lui_draw_rect(d, cx, cy, cell_w, cell_h, 8, bg);

        if (app->font_id >= 0 && w->items[i]) {
            LuiColor tc = (i == w->selected_item) ? lui_color_rgb(255, 255, 255) : app->theme.text_primary;
            float tw = lui_text_width(d, w->items[i], w->font_size, app->font_id);
            lui_draw_text(d, w->items[i], cx + (cell_w - tw) * 0.5f,
                          cy + (cell_h - w->font_size) * 0.5f - 2,
                          w->font_size, tc, app->font_id);
        }
    }

    lui_draw_restore(d);
}

/* ========== Table ========== */

static void render_table(LuiApp* app, LuiWidget* w) {
    LuiDrawContext* d = app->draw;
    lui_draw_rect(d, w->x, w->y, w->w, w->h, w->corner_radius, w->bg_color);

    if (!w->table_headers || w->table_col_count == 0) return;

    float ih = w->item_height;
    int cols = w->table_col_count;
    float header_h = ih;
    float data_y = w->y + header_h + 1;
    float data_h = w->h - header_h - 1;

    /* Data rows - clipped below header */
    lui_draw_save(d);
    lui_draw_set_clip(d, w->x, data_y, w->w, data_h);

    int rows = w->item_count / cols;
    int first = (int)(w->scroll_y / ih);
    int visible = (int)(data_h / ih) + 2;
    if (first < 0) first = 0;

    for (int r = first; r < rows && r < first + visible; r++) {
        float ry = data_y + r * ih - w->scroll_y;
        if (ry + ih < data_y || ry > data_y + data_h) continue;

        if (r == w->selected_item) {
            lui_draw_rect(d, w->x + 2, ry + 1, w->w - 4, ih - 2, 4, app->theme.accent);
        } else if (r % 2 == 1) {
            lui_draw_rect(d, w->x, ry, w->w, ih, 0, lui_color(255, 255, 255, 5));
        }

        float rx = w->x;
        for (int c = 0; c < cols; c++) {
            int idx = r * cols + c;
            if (idx < w->item_count && w->items[idx] && app->font_id >= 0) {
                LuiColor tc = (r == w->selected_item) ? lui_color_rgb(255, 255, 255) : app->theme.text_primary;
                lui_draw_text(d, w->items[idx], rx + 10, ry + (ih - w->font_size) * 0.5f - 2,
                              w->font_size, tc, app->font_id);
            }
            rx += w->table_col_widths[c];
        }
    }

    lui_draw_restore(d);

    /* Header row - drawn ON TOP after data so it's never covered */
    lui_draw_rect(d, w->x, w->y, w->w, header_h, 0, app->theme.card);
    float hx = w->x;
    for (int c = 0; c < cols; c++) {
        if (app->font_id >= 0 && w->table_headers[c]) {
            lui_draw_text(d, w->table_headers[c], hx + 10, w->y + (header_h - 13) * 0.5f - 2,
                          13, app->theme.text_secondary, app->font_id);
        }
        hx += w->table_col_widths[c];
        if (c < cols - 1) {
            lui_draw_rect(d, hx - 1, w->y + 6, 1, header_h - 12, 0, app->theme.border);
        }
    }
    lui_draw_rect(d, w->x, w->y + header_h, w->w, 1, 0, app->theme.border);
}

static void render_slider(LuiApp* app, LuiWidget* w) {
    LuiDrawContext* d = app->draw;
    float track_h = w->border_width > 0 ? w->border_width : 4;
    float ty = w->y + (w->h - track_h) * 0.5f;
    float range = w->max_value - w->min_value;
    float frac = range > 0 ? (w->value - w->min_value) / range : 0;
    if (frac < 0) frac = 0; if (frac > 1) frac = 1;

    LuiColor track_bg = color_is_set(w->border_color) ? w->border_color : app->theme.border;
    LuiColor track_fg = color_is_set(w->fg_color) ? w->fg_color : app->theme.accent;

    lui_draw_rect(d, w->x, ty, w->w, track_h, 2, track_bg);
    lui_draw_rect(d, w->x, ty, w->w * frac, track_h, 2, track_fg);

    float kx = w->x + w->w * frac;
    float ky = w->y + w->h * 0.5f;
    lui_draw_circle(d, kx, ky, 8, track_fg);
    lui_draw_circle(d, kx, ky, 4, lui_color_rgb(255, 255, 255));
}

static void render_progress(LuiApp* app, LuiWidget* w) {
    LuiDrawContext* d = app->draw;
    float frac = w->value;
    if (frac < 0) frac = 0; if (frac > 1) frac = 1;

    lui_draw_rect(d, w->x, w->y, w->w, w->h, w->corner_radius, w->bg_color);
    if (frac > 0) {
        lui_draw_rect(d, w->x, w->y, w->w * frac, w->h, w->corner_radius, w->fg_color);
    }
}

static void render_card(LuiApp* app, LuiWidget* w) {
    LuiDrawContext* d = app->draw;
    LuiColor bg = resolve_bg(app, w);
    if (w->shadow_blur > 0)
        lui_draw_shadow(d, w->x, w->y + 2, w->w, w->h, w->corner_radius,
                        w->shadow_blur, 0, w->shadow_color);
    lui_draw_rect(d, w->x, w->y, w->w, w->h, w->corner_radius, bg);
    if (w->border_width > 0) {
        LuiColor bc = resolve_border(app, w);
        lui_draw_rect_outline(d, w->x, w->y, w->w, w->h, w->corner_radius,
                              w->border_width, bc);
    }
}

static void render_divider(LuiApp* app, LuiWidget* w) {
    lui_draw_rect(app->draw, w->x, w->y, w->w, w->h, 0, w->bg_color);
}

static void render_dialog(LuiApp* app, LuiWidget* w) {
    if (!w->visible) return;
    LuiDrawContext* d = app->draw;
    int ww, wh;
    lui_window_get_size(app->window, &ww, &wh);

    /* Overlay */
    lui_draw_rect(d, 0, 0, (float)ww, (float)wh, 0, lui_color(0, 0, 0, 120));

    /* Dialog box centered */
    float dx = (ww - w->w) * 0.5f;
    float dy = (wh - w->h) * 0.5f;

    lui_draw_shadow(d, dx, dy + 4, w->w, w->h, w->corner_radius, w->shadow_blur, 0, w->shadow_color);
    lui_draw_rect(d, dx, dy, w->w, w->h, w->corner_radius, w->bg_color);

    if (app->font_id >= 0) {
        if (w->text[0])
            lui_draw_text(d, w->text, dx + 24, dy + 20, 18, app->theme.text_primary, app->font_id);
        if (w->placeholder[0])
            lui_draw_text(d, w->placeholder, dx + 24, dy + 52, 14, app->theme.text_secondary, app->font_id);
    }
}

static void render_image_widget(LuiApp* app, LuiWidget* w) {
    int img = (int)w->value;
    if (img >= 0) {
        lui_draw_image(app->draw, img, w->x, w->y, w->w, w->h, w->corner_radius);
    }
}

static void render_toasts(LuiApp* app) {
    LuiDrawContext* d = app->draw;
    int ww, wh;
    lui_window_get_size(app->window, &ww, &wh);

    float y = 16;
    for (int i = 0; i < MAX_TOASTS; i++) {
        LuiToastEntry* t = &app->toasts[i];
        if (!t->active) continue;

        float tw = 300, th = 42;
        float tx = ww - tw - 16;

        /* Fade in/out */
        float alpha;
        if (t->elapsed_ms < 200)
            alpha = t->elapsed_ms / 200.0f;
        else if (t->elapsed_ms > t->duration_ms - 200)
            alpha = (t->duration_ms - t->elapsed_ms) / 200.0f;
        else
            alpha = 1.0f;
        if (alpha < 0) alpha = 0;

        lui_draw_save(d);
        lui_draw_set_alpha(d, alpha);

        lui_draw_rect(d, tx, y, tw, th, 8, app->theme.card);
        lui_draw_rect(d, tx, y, 4, th, 2, t->color);

        if (app->font_id >= 0) {
            lui_draw_text(d, t->text, tx + 14, y + (th - 13) * 0.5f - 2,
                          13, app->theme.text_primary, app->font_id);
        }

        lui_draw_restore(d);

        y += th + 8;
    }
}

static void app_render_widget(LuiApp* app, int id) {
    LuiWidget* w = &app->widgets[id];
    if (!w->visible || w->type == LUI_WIDGET_NONE) return;

    LuiDrawContext* d = app->draw;
    if (w->opacity < 1.0f) {
        lui_draw_save(d);
        lui_draw_set_alpha(d, w->opacity);
    }

    switch (w->type) {
    case LUI_WIDGET_TITLEBAR:  render_titlebar(app, w); break;
    case LUI_WIDGET_PANEL:
    case LUI_WIDGET_SCROLL_VIEW:
        if (w->bg_color.a > 0) lui_draw_rect(d, w->x, w->y, w->w, w->h, w->corner_radius, w->bg_color);
        break;
    /* Panels with overflow get scrollbar drawn after children */
    case LUI_WIDGET_CARD:      render_card(app, w); break;
    case LUI_WIDGET_LABEL:     render_label(app, w); break;
    case LUI_WIDGET_BUTTON:    render_button(app, w); break;
    case LUI_WIDGET_INPUT:     render_input(app, w); break;
    case LUI_WIDGET_TOGGLE:    render_toggle(app, w); break;
    case LUI_WIDGET_SLIDER:    render_slider(app, w); break;
    case LUI_WIDGET_PROGRESS:  render_progress(app, w); break;
    case LUI_WIDGET_DIVIDER:   render_divider(app, w); break;
    case LUI_WIDGET_IMAGE:     render_image_widget(app, w); break;
    case LUI_WIDGET_LISTVIEW:  render_listview(app, w); break;
    case LUI_WIDGET_GRIDVIEW:  render_gridview(app, w); break;
    case LUI_WIDGET_TABLE:     render_table(app, w); break;
    default: break;
    }

    /* Render children - clip if scrollable */
    int needs_clip = (w->type == LUI_WIDGET_SCROLL_VIEW) ||
                     (w->type == LUI_WIDGET_PANEL && w->content_h > w->h && w->h > 0);
    if (needs_clip) {
        lui_draw_save(d);
        lui_draw_set_clip(d, w->x, w->y, w->w, w->h);
    }

    for (int i = 0; i < w->child_count; i++) {
        app_render_widget(app, w->children[i]);
    }

    if (needs_clip) {
        lui_draw_restore(d);

        /* Draw scrollbar */
        if (w->content_h > w->h) {
            float visible_ratio = w->h / w->content_h;
            float sb_h = w->h * visible_ratio;
            if (sb_h < 24) sb_h = 24;
            float max_scroll = w->content_h - w->h;
            float scroll_ratio = max_scroll > 0 ? w->scroll_y / max_scroll : 0;
            float sb_y = w->y + (w->h - sb_h) * scroll_ratio;
            float sb_x = w->x + w->w - 6;
            lui_draw_rect(d, sb_x, sb_y, 4, sb_h, 2, lui_color(255, 255, 255, 60));
        }
    }

    if (w->opacity < 1.0f) {
        lui_draw_restore(d);
    }
}

/* ========== Event Handling ========== */

static int widget_hit_test(LuiApp* app, int id, float mx, float my) {
    LuiWidget* w = &app->widgets[id];
    if (!w->visible || !w->enabled || w->type == LUI_WIDGET_NONE) return -1;

    /* Test children in reverse order (front-to-back) */
    for (int i = w->child_count - 1; i >= 0; i--) {
        int hit = widget_hit_test(app, w->children[i], mx, my);
        if (hit >= 0) return hit;
    }

    LuiRect r = { w->x, w->y, w->w, w->h };
    if (lui_rect_contains(r, mx, my)) {
        if (w->type == LUI_WIDGET_BUTTON || w->type == LUI_WIDGET_INPUT ||
            w->type == LUI_WIDGET_TOGGLE || w->type == LUI_WIDGET_SLIDER ||
            w->type == LUI_WIDGET_LISTVIEW || w->type == LUI_WIDGET_GRIDVIEW ||
            w->type == LUI_WIDGET_TABLE ||
            w->type == LUI_WIDGET_PANEL || w->type == LUI_WIDGET_CARD ||
            w->type == LUI_WIDGET_SCROLL_VIEW)
            return id;
    }
    return -1;
}

static void handle_titlebar_click(LuiApp* app, float mx, float my) {
    if (app->titlebar_id < 0) return;
    LuiWidget* tb = &app->widgets[app->titlebar_id];
    float bw = 46;
    float close_x = tb->x + tb->w - bw;
    float max_x = close_x - bw;
    float min_x = max_x - bw;

    if (my >= tb->y && my < tb->y + tb->h) {
        if (mx >= close_x) { lui_window_close(app->window); return; }
        if (mx >= max_x) { lui_window_maximize(app->window); return; }
        if (mx >= min_x) { lui_window_minimize(app->window); return; }
    }
}

static void app_event(LuiWindow* win, const LuiEvent* ev, void* userdata) {
    LuiApp* app = (LuiApp*)userdata;

    switch (ev->type) {
    case LUI_EVENT_MOUSE_MOVE: {
        app->mouse_x = ev->mouse.x;
        app->mouse_y = ev->mouse.y;
        int hit = widget_hit_test(app, app->root_id, ev->mouse.x, ev->mouse.y);
        if (hit != app->hovered_widget) {
            if (app->hovered_widget >= 0)
                app->widgets[app->hovered_widget].state = LUI_STATE_NORMAL;
            app->hovered_widget = hit;
            if (hit >= 0 && app->widgets[hit].state != LUI_STATE_PRESSED)
                app->widgets[hit].state = LUI_STATE_HOVER;
        }

        /* Slider drag */
        if (app->pressed_widget >= 0) {
            LuiWidget* pw = &app->widgets[app->pressed_widget];
            if (pw->type == LUI_WIDGET_SLIDER && pw->_drag_active) {
                float frac = (ev->mouse.x - pw->x) / pw->w;
                if (frac < 0) frac = 0; if (frac > 1) frac = 1;
                float old = pw->value;
                pw->value = pw->min_value + (pw->max_value - pw->min_value) * frac;
                if (pw->on_value_change && pw->value != old)
                    pw->on_value_change(pw->id, pw->value, pw->value_userdata);
            }
        }
        break;
    }

    case LUI_EVENT_MOUSE_DOWN: {
        if (ev->mouse.button == LUI_MOUSE_LEFT) {
            app->mouse_down = 1;
            handle_titlebar_click(app, ev->mouse.x, ev->mouse.y);

            int hit = widget_hit_test(app, app->root_id, ev->mouse.x, ev->mouse.y);

            /* Update focus */
            if (app->focused_widget >= 0 && app->focused_widget != hit) {
                LuiWidget* old = &app->widgets[app->focused_widget];
                old->state = LUI_STATE_NORMAL;
                old->input_active = 0;
            }

            if (hit >= 0) {
                LuiWidget* w = &app->widgets[hit];
                w->state = LUI_STATE_PRESSED;
                app->pressed_widget = hit;

                if (w->type == LUI_WIDGET_INPUT) {
                    app->focused_widget = hit;
                    w->input_active = 1;
                } else if (w->type == LUI_WIDGET_LISTVIEW) {
                    int idx = (int)((ev->mouse.y - w->y + w->scroll_y) / w->item_height);
                    if (idx >= 0 && idx < w->item_count) w->selected_item = idx;
                } else if (w->type == LUI_WIDGET_GRIDVIEW) {
                    int cols = w->grid_columns > 0 ? w->grid_columns : 3;
                    float gap = w->spacing > 0 ? w->spacing : 8.0f;
                    float cell_w = (w->w - gap * (cols - 1)) / cols;
                    int col = (int)((ev->mouse.x - w->x) / (cell_w + gap));
                    int row = (int)((ev->mouse.y - w->y + w->scroll_y) / (w->item_height + gap));
                    int idx = row * cols + col;
                    if (idx >= 0 && idx < w->item_count) w->selected_item = idx;
                } else if (w->type == LUI_WIDGET_TABLE) {
                    float header_h = w->item_height;
                    if (ev->mouse.y > w->y + header_h) {
                        int row = (int)((ev->mouse.y - w->y - header_h + w->scroll_y) / w->item_height);
                        if (row >= 0 && row < w->item_count / (w->table_col_count > 0 ? w->table_col_count : 1))
                            w->selected_item = row;
                    }
                } else if (w->type == LUI_WIDGET_SLIDER) {
                    w->_drag_active = 1;
                    float frac = (ev->mouse.x - w->x) / w->w;
                    if (frac < 0) frac = 0; if (frac > 1) frac = 1;
                    w->value = w->min_value + (w->max_value - w->min_value) * frac;
                }
            } else {
                app->focused_widget = -1;
            }
        }
        break;
    }

    case LUI_EVENT_MOUSE_UP: {
        if (ev->mouse.button == LUI_MOUSE_LEFT) {
            app->mouse_down = 0;
            if (app->pressed_widget >= 0) {
                LuiWidget* w = &app->widgets[app->pressed_widget];

                int hit = widget_hit_test(app, app->root_id, ev->mouse.x, ev->mouse.y);
                if (hit == app->pressed_widget) {
                    if (w->type == LUI_WIDGET_BUTTON && w->on_click)
                        w->on_click(w->id, w->click_userdata);
                    if (w->type == LUI_WIDGET_TOGGLE) {
                        w->toggled = !w->toggled;
                        if (w->on_value_change)
                            w->on_value_change(w->id, (float)w->toggled, w->value_userdata);
                    }
                    w->state = LUI_STATE_HOVER;
                } else {
                    w->state = LUI_STATE_NORMAL;
                }
                w->_drag_active = 0;
                app->pressed_widget = -1;
            }
        }
        break;
    }

    case LUI_EVENT_MOUSE_SCROLL: {
        /* Scroll on hovered scroll view */
        if (app->hovered_widget >= 0) {
            int id = app->hovered_widget;
            while (id >= 0) {
                LuiWidget* w = &app->widgets[id];
                if (w->type == LUI_WIDGET_SCROLL_VIEW ||
                    w->type == LUI_WIDGET_LISTVIEW ||
                    w->type == LUI_WIDGET_GRIDVIEW ||
                    w->type == LUI_WIDGET_TABLE ||
                    (w->type == LUI_WIDGET_PANEL && w->content_h > w->h)) {
                    w->scroll_y -= ev->scroll.y_offset * 40.0f;
                    if (w->scroll_y < 0) w->scroll_y = 0;
                    float max_scroll = w->content_h - w->h;
                    if (max_scroll < 0) max_scroll = 0;
                    if (w->scroll_y > max_scroll) w->scroll_y = max_scroll;
                    break;
                }
                id = w->parent_id;
            }
        }
        break;
    }

    case LUI_EVENT_TEXT_INPUT: {
        if (app->focused_widget >= 0) {
            LuiWidget* w = &app->widgets[app->focused_widget];
            if (w->type == LUI_WIDGET_INPUT && w->input_active) {
                int len = (int)strlen(w->text);
                if (len < LUI_MAX_TEXT_LEN - 4) {
                    /* Encode UTF-32 codepoint to UTF-8 */
                    uint32_t cp = ev->text.codepoint;
                    if (cp < 0x80) {
                        w->text[len++] = (char)cp;
                    } else if (cp < 0x800) {
                        w->text[len++] = (char)(0xC0 | (cp >> 6));
                        w->text[len++] = (char)(0x80 | (cp & 0x3F));
                    } else if (cp < 0x10000) {
                        w->text[len++] = (char)(0xE0 | (cp >> 12));
                        w->text[len++] = (char)(0x80 | ((cp >> 6) & 0x3F));
                        w->text[len++] = (char)(0x80 | (cp & 0x3F));
                    }
                    w->text[len] = '\0';
                    if (w->on_text_change)
                        w->on_text_change(w->id, w->text, w->text_userdata);
                }
            }
        }
        break;
    }

    case LUI_EVENT_KEY_DOWN: {
        if (app->focused_widget >= 0) {
            LuiWidget* w = &app->widgets[app->focused_widget];
            if (w->type == LUI_WIDGET_INPUT && w->input_active) {
                if (ev->key.key == 8) { /* Backspace */
                    int len = (int)strlen(w->text);
                    if (len > 0) {
                        /* Handle UTF-8 multi-byte backspace */
                        int i = len - 1;
                        while (i > 0 && (w->text[i] & 0xC0) == 0x80) i--;
                        w->text[i] = '\0';
                        if (w->on_text_change)
                            w->on_text_change(w->id, w->text, w->text_userdata);
                    }
                }
            }
        }
        break;
    }

    case LUI_EVENT_CLOSE:
        app->running = 0;
        break;

    default:
        break;
    }
}

/* ========== Animation Update ========== */

static void app_update_anims(LuiApp* app, float dt_ms) {
    for (int i = 0; i < app->widget_count; i++) {
        LuiWidget* w = &app->widgets[i];
        if (w->type == LUI_WIDGET_NONE || !w->visible) continue;

        float target_hover = (w->state == LUI_STATE_HOVER || w->state == LUI_STATE_PRESSED) ? 1.0f : 0.0f;
        float target_press = (w->state == LUI_STATE_PRESSED) ? 1.0f : 0.0f;
        float target_focus = (w->input_active) ? 1.0f : 0.0f;

        float speed_hover = dt_ms / 120.0f;
        float speed_press = dt_ms / 60.0f;
        float speed_focus = dt_ms / 150.0f;

        w->_hover_t += (target_hover - w->_hover_t) * speed_hover;
        w->_press_t += (target_press - w->_press_t) * speed_press;
        w->_focus_t += (target_focus - w->_focus_t) * speed_focus;

        if (fabsf(w->_hover_t - target_hover) < 0.001f) w->_hover_t = target_hover;
        if (fabsf(w->_press_t - target_press) < 0.001f) w->_press_t = target_press;
        if (fabsf(w->_focus_t - target_focus) < 0.001f) w->_focus_t = target_focus;

        /* Toggle slide animation */
        if (w->type == LUI_WIDGET_TOGGLE) {
            float target_t = w->toggled ? 1.0f : 0.0f;
            float speed_t = dt_ms / 180.0f;
            w->_toggle_t += (target_t - w->_toggle_t) * speed_t;
            if (fabsf(w->_toggle_t - target_t) < 0.005f) w->_toggle_t = target_t;
        }

        /* Animated progress bar */
        if (w->type == LUI_WIDGET_PROGRESS && w->min_value > 0) {
            float target = w->max_value;
            float speed = w->min_value * dt_ms * 0.001f;
            if (w->value < target) {
                w->value += speed;
                if (w->value > target) w->value = target;
            }
        }
    }

    /* Update toasts */
    for (int i = 0; i < MAX_TOASTS; i++) {
        LuiToastEntry* t = &app->toasts[i];
        if (!t->active) continue;
        t->elapsed_ms += dt_ms;
        if (t->elapsed_ms >= t->duration_ms) t->active = 0;
    }
}

/* ========== Main Loop ========== */

void lui_app_run(LuiApp* app) {
    if (!app) return;
    app->running = 1;
    app->last_time = lui_get_time();

    while (app->running && !lui_window_should_close(app->window)) {
        double now = lui_get_time();
        app->dt_ms = (float)(now - app->last_time) * 1000.0f;
        app->last_time = now;

        lui_window_poll_events(app->window);

        /* Update animations */
        app_update_anims(app, app->dt_ms);

        /* Layout */
        int ww, wh;
        lui_window_get_size(app->window, &ww, &wh);
        LuiWidget* root = &app->widgets[app->root_id];
        root->x = 0; root->y = 0;
        root->w = (float)ww; root->h = (float)wh;
        app_layout(app, app->root_id);

        /* Render */
        float dpi = lui_window_get_dpi_scale(app->window);
        lui_draw_begin(app->draw, ww, wh, dpi);

        LuiColor bg = app->theme.bg;
        glClearColor_(bg.r / 255.0f, bg.g / 255.0f, bg.b / 255.0f, 1.0f);
        glClear_(GL_COLOR_BUFFER_BIT);

        app_render_widget(app, app->root_id);

        /* Render dialogs on top */
        for (int i = 0; i < app->widget_count; i++) {
            if (app->widgets[i].type == LUI_WIDGET_DIALOG && app->widgets[i].visible)
                render_dialog(app, &app->widgets[i]);
        }

        /* Render toasts on top */
        render_toasts(app);

        lui_draw_end(app->draw);
        lui_window_swap_buffers(app->window);
    }
}

void lui_app_quit(LuiApp* app) {
    if (app) app->running = 0;
}

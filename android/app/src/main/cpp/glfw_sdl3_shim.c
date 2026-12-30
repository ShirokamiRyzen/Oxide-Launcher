#include <android/log.h>
#include <dlfcn.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#define LOG_TAG "OxideGLFW"
#define LOGI(...) __android_log_print(ANDROID_LOG_INFO, LOG_TAG, __VA_ARGS__)
#define LOGE(...) __android_log_print(ANDROID_LOG_ERROR, LOG_TAG, __VA_ARGS__)

/* ---- GLFW constants ---- */
#define GLFW_TRUE 1
#define GLFW_FALSE 0
#define GLFW_RELEASE 0
#define GLFW_PRESS 1
#define GLFW_REPEAT 2

#define GLFW_CURSOR 0x00033001
#define GLFW_STICKY_KEYS 0x00033002
#define GLFW_STICKY_MOUSE_BUTTONS 0x00033003
#define GLFW_LOCK_KEY_MODS 0x00033004
#define GLFW_RAW_MOUSE_MOTION 0x00033005

#define GLFW_CURSOR_NORMAL 0x00034001
#define GLFW_CURSOR_HIDDEN 0x00034002
#define GLFW_CURSOR_DISABLED 0x00034003

#define GLFW_FOCUSED 0x00020001
#define GLFW_ICONIFIED 0x00020002
#define GLFW_RESIZABLE 0x00020003
#define GLFW_VISIBLE 0x00020004
#define GLFW_DECORATED 0x00020005
#define GLFW_AUTO_ICONIFY 0x00020006
#define GLFW_FLOATING 0x00020007
#define GLFW_MAXIMIZED 0x00020008
#define GLFW_HOVERED 0x0002000B

#define GLFW_CLIENT_API 0x00022001
#define GLFW_CONTEXT_VERSION_MAJOR 0x00022002
#define GLFW_CONTEXT_VERSION_MINOR 0x00022003
#define GLFW_OPENGL_PROFILE 0x00022008
#define GLFW_OPENGL_API 0x00030001
#define GLFW_OPENGL_ES_API 0x00030002

#define GLFW_MOD_SHIFT 0x0001
#define GLFW_MOD_CONTROL 0x0002
#define GLFW_MOD_ALT 0x0004
#define GLFW_MOD_SUPER 0x0008
#define GLFW_MOD_CAPS_LOCK 0x0010
#define GLFW_MOD_NUM_LOCK 0x0020

#define GLFW_MOUSE_BUTTON_LEFT 0
#define GLFW_MOUSE_BUTTON_RIGHT 1
#define GLFW_MOUSE_BUTTON_MIDDLE 2

/* ---- SDL3 constants ---- */
#define SDL_INIT_VIDEO 0x00000020u
#define SDL_WINDOW_OPENGL 0x0000000000000002ULL
#define SDL_WINDOW_RESIZABLE 0x0000000000000020ULL
#define SDL_WINDOW_HIGH_PIXEL_DENSITY 0x0000000000002000ULL

#define SDL_GL_RED_SIZE 0
#define SDL_GL_GREEN_SIZE 1
#define SDL_GL_BLUE_SIZE 2
#define SDL_GL_ALPHA_SIZE 3
#define SDL_GL_DOUBLEBUFFER 5
#define SDL_GL_DEPTH_SIZE 6
#define SDL_GL_STENCIL_SIZE 7
#define SDL_GL_CONTEXT_MAJOR_VERSION 17
#define SDL_GL_CONTEXT_MINOR_VERSION 18
#define SDL_GL_CONTEXT_PROFILE_MASK 21

#define SDL_GL_CONTEXT_PROFILE_CORE 0x0001
#define SDL_GL_CONTEXT_PROFILE_COMPATIBILITY 0x0002
#define SDL_GL_CONTEXT_PROFILE_ES 0x0004

#define SDL_EVENT_QUIT 0x100u
#define SDL_EVENT_WINDOW_RESIZED 0x206u
#define SDL_EVENT_WINDOW_PIXEL_SIZE_CHANGED 0x207u
#define SDL_EVENT_WINDOW_MINIMIZED 0x209u
#define SDL_EVENT_WINDOW_MAXIMIZED 0x20Au
#define SDL_EVENT_WINDOW_RESTORED 0x20Bu
#define SDL_EVENT_WINDOW_MOUSE_ENTER 0x20Cu
#define SDL_EVENT_WINDOW_MOUSE_LEAVE 0x20Du
#define SDL_EVENT_WINDOW_FOCUS_GAINED 0x20Eu
#define SDL_EVENT_WINDOW_FOCUS_LOST 0x20Fu
#define SDL_EVENT_WINDOW_CLOSE_REQUESTED 0x210u

#define SDL_EVENT_KEY_DOWN 0x300u
#define SDL_EVENT_KEY_UP 0x301u
#define SDL_EVENT_TEXT_INPUT 0x303u
#define SDL_EVENT_MOUSE_MOTION 0x400u
#define SDL_EVENT_MOUSE_BUTTON_DOWN 0x401u
#define SDL_EVENT_MOUSE_BUTTON_UP 0x402u
#define SDL_EVENT_MOUSE_WHEEL 0x403u

typedef struct SDL_Window SDL_Window;
typedef void *SDL_GLContext;

typedef struct {
    uint32_t type;
    uint32_t reserved;
    uint64_t timestamp;
    uint32_t windowID;
    int32_t data1;
    int32_t data2;
} SDL_WindowEvent_t;

typedef struct {
    uint32_t type;
    uint32_t reserved;
    uint64_t timestamp;
    uint32_t windowID;
    uint32_t which;
    int32_t scancode;
    uint32_t key;
    uint16_t mod;
    uint16_t raw;
    uint8_t down;
    uint8_t repeat;
} SDL_KeyboardEvent_t;

typedef struct {
    uint32_t type;
    uint32_t reserved;
    uint64_t timestamp;
    uint32_t windowID;
    const char *text;
} SDL_TextInputEvent_t;

typedef struct {
    uint32_t type;
    uint32_t reserved;
    uint64_t timestamp;
    uint32_t windowID;
    uint32_t which;
    uint32_t state;
    float x;
    float y;
    float xrel;
    float yrel;
} SDL_MouseMotionEvent_t;

typedef struct {
    uint32_t type;
    uint32_t reserved;
    uint64_t timestamp;
    uint32_t windowID;
    uint32_t which;
    uint8_t button;
    uint8_t down;
    uint8_t clicks;
    uint8_t padding;
    float x;
    float y;
} SDL_MouseButtonEvent_t;

typedef struct {
    uint32_t type;
    uint32_t reserved;
    uint64_t timestamp;
    uint32_t windowID;
    uint32_t which;
    float x;
    float y;
    int32_t direction;
    float mouse_x;
    float mouse_y;
} SDL_MouseWheelEvent_t;

typedef union {
    uint32_t type;
    SDL_WindowEvent_t window;
    SDL_KeyboardEvent_t key;
    SDL_TextInputEvent_t text;
    SDL_MouseMotionEvent_t motion;
    SDL_MouseButtonEvent_t button;
    SDL_MouseWheelEvent_t wheel;
    uint8_t padding[128];
} SDL_Event_t;

typedef struct {
    int width;
    int height;
    int redBits;
    int greenBits;
    int blueBits;
    int refreshRate;
} GLFWvidmode;

typedef struct {
    unsigned short *red;
    unsigned short *green;
    unsigned short *blue;
    unsigned int size;
} GLFWgammaramp;

typedef struct {
    int width;
    int height;
    unsigned char *pixels;
} GLFWimage;

typedef struct {
    unsigned char buttons[15];
    float axes[6];
} GLFWgamepadstate;

typedef struct GLFWmonitor GLFWmonitor;
typedef struct GLFWwindow GLFWwindow;
typedef struct GLFWcursor GLFWcursor;

typedef void (*GLFWerrorfun)(int, const char *);
typedef void (*GLFWwindowposfun)(GLFWwindow *, int, int);
typedef void (*GLFWwindowsizefun)(GLFWwindow *, int, int);
typedef void (*GLFWwindowclosefun)(GLFWwindow *);
typedef void (*GLFWwindowrefreshfun)(GLFWwindow *);
typedef void (*GLFWwindowfocusfun)(GLFWwindow *, int);
typedef void (*GLFWwindowiconifyfun)(GLFWwindow *, int);
typedef void (*GLFWwindowmaximizefun)(GLFWwindow *, int);
typedef void (*GLFWframebuffersizefun)(GLFWwindow *, int, int);
typedef void (*GLFWwindowcontentscalefun)(GLFWwindow *, float, float);
typedef void (*GLFWmousebuttonfun)(GLFWwindow *, int, int, int);
typedef void (*GLFWcursorposfun)(GLFWwindow *, double, double);
typedef void (*GLFWcursorenterfun)(GLFWwindow *, int);
typedef void (*GLFWscrollfun)(GLFWwindow *, double, double);
typedef void (*GLFWkeyfun)(GLFWwindow *, int, int, int, int);
typedef void (*GLFWcharfun)(GLFWwindow *, unsigned int);
typedef void (*GLFWcharmodsfun)(GLFWwindow *, unsigned int, int);
typedef void (*GLFWdropfun)(GLFWwindow *, int, const char **);
typedef void (*GLFWmonitorfun)(GLFWmonitor *, int);
typedef void (*GLFWjoystickfun)(int, int);

/* ---- SDL3 dynamic function pointers ---- */
static uint8_t (*p_SDL_Init)(uint32_t) = NULL;
static void (*p_SDL_Quit)(void) = NULL;
static const char *(*p_SDL_GetError)(void) = NULL;
static uint8_t (*p_SDL_GL_SetAttribute)(int, int) = NULL;
static void *(*p_SDL_GL_GetProcAddress)(const char *) = NULL;
static SDL_Window *(*p_SDL_CreateWindow)(const char *, int, int, uint64_t) = NULL;
static void (*p_SDL_DestroyWindow)(SDL_Window *) = NULL;
static SDL_GLContext (*p_SDL_GL_CreateContext)(SDL_Window *) = NULL;
static uint8_t (*p_SDL_GL_MakeCurrent)(SDL_Window *, SDL_GLContext) = NULL;
static uint8_t (*p_SDL_GL_SwapWindow)(SDL_Window *) = NULL;
static uint8_t (*p_SDL_GL_SetSwapInterval)(int) = NULL;
static uint8_t (*p_SDL_GetWindowSize)(SDL_Window *, int *, int *) = NULL;
static uint8_t (*p_SDL_GetWindowSizeInPixels)(SDL_Window *, int *, int *) = NULL;
static void (*p_SDL_SetWindowTitle)(SDL_Window *, const char *) = NULL;
static void (*p_SDL_SetWindowSize)(SDL_Window *, int, int) = NULL;
static void (*p_SDL_ShowWindow)(SDL_Window *) = NULL;
static void (*p_SDL_HideWindow)(SDL_Window *) = NULL;
static uint8_t (*p_SDL_PollEvent)(SDL_Event_t *) = NULL;
static uint8_t (*p_SDL_WaitEventTimeout)(SDL_Event_t *, int32_t) = NULL;
static uint8_t (*p_SDL_SetWindowRelativeMouseMode)(SDL_Window *, uint8_t) = NULL;
static uint8_t (*p_SDL_StartTextInput)(SDL_Window *) = NULL;
static uint8_t (*p_SDL_StopTextInput)(SDL_Window *) = NULL;
static uint8_t (*p_SDL_SetClipboardText)(const char *) = NULL;
static char *(*p_SDL_GetClipboardText)(void) = NULL;
static void (*p_SDL_free)(void *) = NULL;

struct GLFWmonitor {
    int dummy;
};

struct GLFWwindow {
    SDL_Window *sdl_win;
    SDL_GLContext gl_ctx;
    int width;
    int height;
    int fb_width;
    int fb_height;
    int should_close;
    int cursor_mode;
    int focused;
    int iconified;
    int maximized;
    int visible;
    double cursor_x;
    double cursor_y;
    void *user_ptr;
    uint8_t key_states[512];
    uint8_t mouse_states[8];

    GLFWwindowposfun pos_cb;
    GLFWwindowsizefun size_cb;
    GLFWwindowclosefun close_cb;
    GLFWwindowrefreshfun refresh_cb;
    GLFWwindowfocusfun focus_cb;
    GLFWwindowiconifyfun iconify_cb;
    GLFWwindowmaximizefun maximize_cb;
    GLFWframebuffersizefun fbsize_cb;
    GLFWwindowcontentscalefun scale_cb;
    GLFWmousebuttonfun mouse_btn_cb;
    GLFWcursorposfun cursor_pos_cb;
    GLFWcursorenterfun cursor_enter_cb;
    GLFWscrollfun scroll_cb;
    GLFWkeyfun key_cb;
    GLFWcharfun char_cb;
    GLFWcharmodsfun char_mods_cb;
    GLFWdropfun drop_cb;
};

static GLFWmonitor g_primary_monitor = {1};
static GLFWvidmode g_vidmode = {1280, 720, 8, 8, 8, 60};
static GLFWwindow *g_main_window = NULL;
static GLFWwindow *g_current_ctx_win = NULL;
static GLFWerrorfun g_error_cb = NULL;
static GLFWmonitorfun g_monitor_cb = NULL;
static GLFWjoystickfun g_joystick_cb = NULL;
static int g_initialized = 0;
static double g_time_offset = 0.0;
static int g_hint_gl_major = 3;
static int g_hint_gl_minor = 2;
static int g_hint_client_api = GLFW_OPENGL_API;
static char *g_clipboard_cache = NULL;

static void *resolve_sdl_sym(const char *name) {
    void *sym = dlsym(RTLD_DEFAULT, name);
    if (!sym) {
        void *h = dlopen("libSDL3.so", RTLD_GLOBAL | RTLD_LAZY);
        if (h) sym = dlsym(h, name);
    }
    return sym;
}

#define LOAD_SDL(fn) p_##fn = resolve_sdl_sym(#fn)

static void ensure_sdl_syms(void) {
    if (p_SDL_Init) return;
    LOAD_SDL(SDL_Init);
    LOAD_SDL(SDL_Quit);
    LOAD_SDL(SDL_GetError);
    LOAD_SDL(SDL_GL_SetAttribute);
    LOAD_SDL(SDL_GL_GetProcAddress);
    LOAD_SDL(SDL_CreateWindow);
    LOAD_SDL(SDL_DestroyWindow);
    LOAD_SDL(SDL_GL_CreateContext);
    LOAD_SDL(SDL_GL_MakeCurrent);
    LOAD_SDL(SDL_GL_SwapWindow);
    LOAD_SDL(SDL_GL_SetSwapInterval);
    LOAD_SDL(SDL_GetWindowSize);
    LOAD_SDL(SDL_GetWindowSizeInPixels);
    LOAD_SDL(SDL_SetWindowTitle);
    LOAD_SDL(SDL_SetWindowSize);
    LOAD_SDL(SDL_ShowWindow);
    LOAD_SDL(SDL_HideWindow);
    LOAD_SDL(SDL_PollEvent);
    LOAD_SDL(SDL_WaitEventTimeout);
    LOAD_SDL(SDL_SetWindowRelativeMouseMode);
    LOAD_SDL(SDL_StartTextInput);
    LOAD_SDL(SDL_StopTextInput);
    LOAD_SDL(SDL_SetClipboardText);
    LOAD_SDL(SDL_GetClipboardText);
    LOAD_SDL(SDL_free);
}

static double monotonic_seconds(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (double)ts.tv_sec + (double)ts.tv_nsec / 1e9;
}

static int sdl_mod_to_glfw(uint16_t mod) {
    int out = 0;
    if (mod & 0x0003) out |= GLFW_MOD_SHIFT;
    if (mod & 0x00C0) out |= GLFW_MOD_CONTROL;
    if (mod & 0x0300) out |= GLFW_MOD_ALT;
    if (mod & 0x0C00) out |= GLFW_MOD_SUPER;
    if (mod & 0x2000) out |= GLFW_MOD_CAPS_LOCK;
    if (mod & 0x1000) out |= GLFW_MOD_NUM_LOCK;
    return out;
}

static int sdl_scancode_to_glfw(int sc) {
    if (sc >= 4 && sc <= 29) return 'A' + (sc - 4);
    if (sc >= 30 && sc <= 38) return '1' + (sc - 30);
    if (sc == 39) return '0';
    if (sc >= 58 && sc <= 69) return 290 + (sc - 58); /* F1-F12 */
    switch (sc) {
        case 40: return 257; /* ENTER */
        case 41: return 256; /* ESCAPE */
        case 42: return 259; /* BACKSPACE */
        case 43: return 258; /* TAB */
        case 44: return 32;  /* SPACE */
        case 45: return 45;  /* - */
        case 46: return 61;  /* = */
        case 47: return 91;  /* [ */
        case 48: return 93;  /* ] */
        case 49: return 92;  /* \ */
        case 51: return 59;  /* ; */
        case 52: return 39;  /* ' */
        case 53: return 96;  /* ` */
        case 54: return 44;  /* , */
        case 55: return 46;  /* . */
        case 56: return 47;  /* / */
        case 57: return 280; /* CAPS_LOCK */
        case 73: return 260; /* INSERT */
        case 74: return 268; /* HOME */
        case 75: return 266; /* PAGE_UP */
        case 76: return 261; /* DELETE */
        case 77: return 269; /* END */
        case 78: return 267; /* PAGE_DOWN */
        case 79: return 262; /* RIGHT */
        case 80: return 263; /* LEFT */
        case 81: return 264; /* DOWN */
        case 82: return 265; /* UP */
        case 224: return 341; /* LEFT_CONTROL */
        case 225: return 340; /* LEFT_SHIFT */
        case 226: return 342; /* LEFT_ALT */
        case 227: return 343; /* LEFT_SUPER */
        case 228: return 345; /* RIGHT_CONTROL */
        case 229: return 344; /* RIGHT_SHIFT */
        case 230: return 346; /* RIGHT_ALT */
        case 231: return 347; /* RIGHT_SUPER */
        default: return -1;
    }
}

static uint32_t decode_utf8(const char **p) {
    const unsigned char *s = (const unsigned char *)*p;
    if (!s || !*s) return 0;
    uint32_t cp = 0;
    if (s[0] < 0x80) {
        cp = s[0];
        *p += 1;
    } else if ((s[0] & 0xE0) == 0xC0 && s[1]) {
        cp = ((s[0] & 0x1F) << 6) | (s[1] & 0x3F);
        *p += 2;
    } else if ((s[0] & 0xF0) == 0xE0 && s[1] && s[2]) {
        cp = ((s[0] & 0x0F) << 12) | ((s[1] & 0x3F) << 6) | (s[2] & 0x3F);
        *p += 3;
    } else if ((s[0] & 0xF8) == 0xF0 && s[1] && s[2] && s[3]) {
        cp = ((s[0] & 0x07) << 18) | ((s[1] & 0x3F) << 12) | ((s[2] & 0x3F) << 6) | (s[3] & 0x3F);
        *p += 4;
    } else {
        *p += 1;
    }
    return cp;
}

static void dispatch_sdl_event(const SDL_Event_t *ev) {
    GLFWwindow *w = g_main_window;
    if (!w) return;

    switch (ev->type) {
        case SDL_EVENT_QUIT:
        case SDL_EVENT_WINDOW_CLOSE_REQUESTED:
            w->should_close = GLFW_TRUE;
            if (w->close_cb) w->close_cb(w);
            break;

        case SDL_EVENT_WINDOW_RESIZED:
            w->width = ev->window.data1;
            w->height = ev->window.data2;
            if (w->size_cb) w->size_cb(w, w->width, w->height);
            break;

        case SDL_EVENT_WINDOW_PIXEL_SIZE_CHANGED:
            w->fb_width = ev->window.data1;
            w->fb_height = ev->window.data2;
            if (w->fbsize_cb) w->fbsize_cb(w, w->fb_width, w->fb_height);
            break;

        case SDL_EVENT_WINDOW_FOCUS_GAINED:
            w->focused = GLFW_TRUE;
            if (w->focus_cb) w->focus_cb(w, GLFW_TRUE);
            break;

        case SDL_EVENT_WINDOW_FOCUS_LOST:
            w->focused = GLFW_FALSE;
            if (w->focus_cb) w->focus_cb(w, GLFW_FALSE);
            break;

        case SDL_EVENT_WINDOW_MOUSE_ENTER:
            if (w->cursor_enter_cb) w->cursor_enter_cb(w, GLFW_TRUE);
            break;

        case SDL_EVENT_WINDOW_MOUSE_LEAVE:
            if (w->cursor_enter_cb) w->cursor_enter_cb(w, GLFW_FALSE);
            break;

        case SDL_EVENT_WINDOW_MINIMIZED:
            w->iconified = GLFW_TRUE;
            if (w->iconify_cb) w->iconify_cb(w, GLFW_TRUE);
            break;

        case SDL_EVENT_WINDOW_RESTORED:
            w->iconified = GLFW_FALSE;
            w->maximized = GLFW_FALSE;
            if (w->iconify_cb) w->iconify_cb(w, GLFW_FALSE);
            break;

        case SDL_EVENT_WINDOW_MAXIMIZED:
            w->maximized = GLFW_TRUE;
            if (w->maximize_cb) w->maximize_cb(w, GLFW_TRUE);
            break;

        case SDL_EVENT_KEY_DOWN:
        case SDL_EVENT_KEY_UP: {
            int key = sdl_scancode_to_glfw(ev->key.scancode);
            int mods = sdl_mod_to_glfw(ev->key.mod);
            int action = (ev->type == SDL_EVENT_KEY_UP)
                             ? GLFW_RELEASE
                             : (ev->key.repeat ? GLFW_REPEAT : GLFW_PRESS);
            if (key >= 0 && key < 512) {
                w->key_states[key] = (action == GLFW_RELEASE) ? GLFW_RELEASE : GLFW_PRESS;
            }
            if (w->key_cb && key >= 0) {
                w->key_cb(w, key, ev->key.scancode, action, mods);
            }
            break;
        }

        case SDL_EVENT_TEXT_INPUT: {
            const char *p = ev->text.text;
            while (p && *p) {
                uint32_t cp = decode_utf8(&p);
                if (cp > 0) {
                    if (w->char_cb) w->char_cb(w, cp);
                    if (w->char_mods_cb) w->char_mods_cb(w, cp, 0);
                }
            }
            break;
        }

        case SDL_EVENT_MOUSE_MOTION:
            if (w->cursor_mode == GLFW_CURSOR_DISABLED) {
                w->cursor_x += (double)ev->motion.xrel;
                w->cursor_y += (double)ev->motion.yrel;
            } else {
                w->cursor_x = (double)ev->motion.x;
                w->cursor_y = (double)ev->motion.y;
            }
            if (w->cursor_pos_cb) w->cursor_pos_cb(w, w->cursor_x, w->cursor_y);
            break;

        case SDL_EVENT_MOUSE_BUTTON_DOWN:
        case SDL_EVENT_MOUSE_BUTTON_UP: {
            int btn = -1;
            if (ev->button.button == 1) btn = GLFW_MOUSE_BUTTON_LEFT;
            else if (ev->button.button == 3) btn = GLFW_MOUSE_BUTTON_RIGHT;
            else if (ev->button.button == 2) btn = GLFW_MOUSE_BUTTON_MIDDLE;
            int action = (ev->type == SDL_EVENT_MOUSE_BUTTON_DOWN) ? GLFW_PRESS : GLFW_RELEASE;
            if (w->cursor_mode != GLFW_CURSOR_DISABLED) {
                w->cursor_x = (double)ev->button.x;
                w->cursor_y = (double)ev->button.y;
                if (w->cursor_pos_cb) w->cursor_pos_cb(w, w->cursor_x, w->cursor_y);
            }
            if (btn >= 0 && btn < 8) {
                w->mouse_states[btn] = (uint8_t)action;
                if (w->mouse_btn_cb) w->mouse_btn_cb(w, btn, action, 0);
            }
            break;
        }

        case SDL_EVENT_MOUSE_WHEEL:
            if (w->scroll_cb) w->scroll_cb(w, (double)ev->wheel.x, (double)ev->wheel.y);
            break;
    }
}

/* ---- Exported GLFW 3.3 C API ---- */
__attribute__((visibility("default"))) int glfwInit(void) {
    ensure_sdl_syms();
    if (!p_SDL_Init) {
        LOGE("SDL_Init symbol missing!");
        return GLFW_FALSE;
    }
    if (!p_SDL_Init(SDL_INIT_VIDEO)) {
        LOGE("SDL_Init(SDL_INIT_VIDEO) failed: %s", p_SDL_GetError ? p_SDL_GetError() : "?");
        return GLFW_FALSE;
    }
    g_time_offset = monotonic_seconds();
    g_initialized = 1;
    LOGI("glfwInit -> SDL3 initialized cleanly");
    return GLFW_TRUE;
}

__attribute__((visibility("default"))) void glfwTerminate(void) {
    g_initialized = 0;
    if (p_SDL_Quit) p_SDL_Quit();
}

__attribute__((visibility("default"))) void glfwInitHint(int hint, int value) {
    (void)hint;
    (void)value;
}

__attribute__((visibility("default"))) void glfwGetVersion(int *major, int *minor, int *rev) {
    if (major) *major = 3;
    if (minor) *minor = 3;
    if (rev) *rev = 9;
}

__attribute__((visibility("default"))) const char *glfwGetVersionString(void) {
    return "3.3.9 Oxide-SDL3";
}

__attribute__((visibility("default"))) int glfwGetError(const char **description) {
    if (description) *description = NULL;
    return 0;
}

__attribute__((visibility("default"))) GLFWerrorfun glfwSetErrorCallback(GLFWerrorfun cb) {
    GLFWerrorfun old = g_error_cb;
    g_error_cb = cb;
    return old;
}

__attribute__((visibility("default"))) GLFWmonitor **glfwGetMonitors(int *count) {
    static GLFWmonitor *list[1];
    list[0] = &g_primary_monitor;
    if (count) *count = 1;
    return list;
}

__attribute__((visibility("default"))) GLFWmonitor *glfwGetPrimaryMonitor(void) {
    return &g_primary_monitor;
}

__attribute__((visibility("default"))) void glfwGetMonitorPos(GLFWmonitor *m, int *xpos, int *ypos) {
    (void)m;
    if (xpos) *xpos = 0;
    if (ypos) *ypos = 0;
}

__attribute__((visibility("default"))) void glfwGetMonitorWorkarea(GLFWmonitor *m, int *x, int *y, int *w, int *h) {
    (void)m;
    if (x) *x = 0;
    if (y) *y = 0;
    if (w) *w = g_vidmode.width;
    if (h) *h = g_vidmode.height;
}

__attribute__((visibility("default"))) void glfwGetMonitorPhysicalSize(GLFWmonitor *m, int *w, int *h) {
    (void)m;
    if (w) *w = 150;
    if (h) *h = 85;
}

__attribute__((visibility("default"))) void glfwGetMonitorContentScale(GLFWmonitor *m, float *xs, float *ys) {
    (void)m;
    if (xs) *xs = 1.0f;
    if (ys) *ys = 1.0f;
}

__attribute__((visibility("default"))) const char *glfwGetMonitorName(GLFWmonitor *m) {
    (void)m;
    return "Android Display";
}

__attribute__((visibility("default"))) GLFWmonitorfun glfwSetMonitorCallback(GLFWmonitorfun cb) {
    GLFWmonitorfun old = g_monitor_cb;
    g_monitor_cb = cb;
    return old;
}

__attribute__((visibility("default"))) const GLFWvidmode *glfwGetVideoModes(GLFWmonitor *m, int *count) {
    (void)m;
    if (count) *count = 1;
    return &g_vidmode;
}

__attribute__((visibility("default"))) const GLFWvidmode *glfwGetVideoMode(GLFWmonitor *m) {
    (void)m;
    return &g_vidmode;
}

__attribute__((visibility("default"))) void glfwSetGamma(GLFWmonitor *m, float gamma) {
    (void)m;
    (void)gamma;
}

__attribute__((visibility("default"))) const GLFWgammaramp *glfwGetGammaRamp(GLFWmonitor *m) {
    (void)m;
    return NULL;
}

__attribute__((visibility("default"))) void glfwSetGammaRamp(GLFWmonitor *m, const GLFWgammaramp *ramp) {
    (void)m;
    (void)ramp;
}

__attribute__((visibility("default"))) void glfwDefaultWindowHints(void) {
    g_hint_gl_major = 3;
    g_hint_gl_minor = 2;
    g_hint_client_api = GLFW_OPENGL_API;
}

__attribute__((visibility("default"))) void glfwWindowHint(int hint, int value) {
    if (hint == GLFW_CONTEXT_VERSION_MAJOR) g_hint_gl_major = value;
    else if (hint == GLFW_CONTEXT_VERSION_MINOR) g_hint_gl_minor = value;
    else if (hint == GLFW_CLIENT_API) g_hint_client_api = value;
}

__attribute__((visibility("default"))) void glfwWindowHintString(int hint, const char *value) {
    (void)hint;
    (void)value;
}

__attribute__((visibility("default"))) GLFWwindow *glfwCreateWindow(
    int width, int height, const char *title, GLFWmonitor *monitor, GLFWwindow *share
) {
    (void)monitor;
    (void)share;
    ensure_sdl_syms();

    if (p_SDL_GL_SetAttribute) {
        p_SDL_GL_SetAttribute(SDL_GL_RED_SIZE, 8);
        p_SDL_GL_SetAttribute(SDL_GL_GREEN_SIZE, 8);
        p_SDL_GL_SetAttribute(SDL_GL_BLUE_SIZE, 8);
        p_SDL_GL_SetAttribute(SDL_GL_ALPHA_SIZE, 8);
        p_SDL_GL_SetAttribute(SDL_GL_DEPTH_SIZE, 24);
        p_SDL_GL_SetAttribute(SDL_GL_STENCIL_SIZE, 8);
        p_SDL_GL_SetAttribute(SDL_GL_DOUBLEBUFFER, 1);
        if (g_hint_client_api == GLFW_OPENGL_ES_API) {
            p_SDL_GL_SetAttribute(SDL_GL_CONTEXT_PROFILE_MASK, SDL_GL_CONTEXT_PROFILE_ES);
        } else {
            p_SDL_GL_SetAttribute(SDL_GL_CONTEXT_MAJOR_VERSION, g_hint_gl_major);
            p_SDL_GL_SetAttribute(SDL_GL_CONTEXT_MINOR_VERSION, g_hint_gl_minor);
            p_SDL_GL_SetAttribute(SDL_GL_CONTEXT_PROFILE_MASK, SDL_GL_CONTEXT_PROFILE_CORE);
        }
    }

    SDL_Window *sdl_win = p_SDL_CreateWindow(
        title ? title : "Minecraft",
        width > 0 ? width : 1280,
        height > 0 ? height : 720,
        SDL_WINDOW_OPENGL | SDL_WINDOW_RESIZABLE | SDL_WINDOW_HIGH_PIXEL_DENSITY
    );
    if (!sdl_win) {
        LOGE("SDL_CreateWindow failed: %s", p_SDL_GetError ? p_SDL_GetError() : "?");
        return NULL;
    }

    SDL_GLContext gl_ctx = p_SDL_GL_CreateContext ? p_SDL_GL_CreateContext(sdl_win) : NULL;
    if (!gl_ctx) {
        LOGE("SDL_GL_CreateContext failed: %s", p_SDL_GetError ? p_SDL_GetError() : "?");
        p_SDL_DestroyWindow(sdl_win);
        return NULL;
    }

    GLFWwindow *w = (GLFWwindow *)calloc(1, sizeof(GLFWwindow));
    w->sdl_win = sdl_win;
    w->gl_ctx = gl_ctx;
    w->width = width;
    w->height = height;
    w->fb_width = width;
    w->fb_height = height;
    w->cursor_mode = GLFW_CURSOR_NORMAL;
    w->focused = GLFW_TRUE;
    w->visible = GLFW_TRUE;

    if (p_SDL_GetWindowSize) p_SDL_GetWindowSize(sdl_win, &w->width, &w->height);
    if (p_SDL_GetWindowSizeInPixels) p_SDL_GetWindowSizeInPixels(sdl_win, &w->fb_width, &w->fb_height);
    g_vidmode.width = w->width;
    g_vidmode.height = w->height;

    g_main_window = w;
    LOGI("glfwCreateWindow -> %dx%d (fb %dx%d)", w->width, w->height, w->fb_width, w->fb_height);
    return w;
}

__attribute__((visibility("default"))) void glfwDestroyWindow(GLFWwindow *w) {
    if (!w) return;
    if (g_main_window == w) g_main_window = NULL;
    if (g_current_ctx_win == w) g_current_ctx_win = NULL;
    if (w->sdl_win && p_SDL_DestroyWindow) p_SDL_DestroyWindow(w->sdl_win);
    free(w);
}

__attribute__((visibility("default"))) int glfwWindowShouldClose(GLFWwindow *w) {
    return w ? w->should_close : GLFW_TRUE;
}

__attribute__((visibility("default"))) void glfwSetWindowShouldClose(GLFWwindow *w, int value) {
    if (w) w->should_close = value;
}

__attribute__((visibility("default"))) void glfwSetWindowTitle(GLFWwindow *w, const char *title) {
    if (w && w->sdl_win && p_SDL_SetWindowTitle) p_SDL_SetWindowTitle(w->sdl_win, title);
}

__attribute__((visibility("default"))) void glfwSetWindowIcon(GLFWwindow *w, int count, const GLFWimage *images) {
    (void)w;
    (void)count;
    (void)images;
}

__attribute__((visibility("default"))) void glfwGetWindowPos(GLFWwindow *w, int *xpos, int *ypos) {
    (void)w;
    if (xpos) *xpos = 0;
    if (ypos) *ypos = 0;
}

__attribute__((visibility("default"))) void glfwSetWindowPos(GLFWwindow *w, int xpos, int ypos) {
    (void)w;
    (void)xpos;
    (void)ypos;
}

__attribute__((visibility("default"))) void glfwGetWindowSize(GLFWwindow *w, int *width, int *height) {
    if (!w) return;
    if (w->sdl_win && p_SDL_GetWindowSize) p_SDL_GetWindowSize(w->sdl_win, &w->width, &w->height);
    if (width) *width = w->width;
    if (height) *height = w->height;
}

__attribute__((visibility("default"))) void glfwSetWindowSize(GLFWwindow *w, int width, int height) {
    if (!w) return;
    w->width = width;
    w->height = height;
    if (w->sdl_win && p_SDL_SetWindowSize) p_SDL_SetWindowSize(w->sdl_win, width, height);
}

__attribute__((visibility("default"))) void glfwSetWindowSizeLimits(GLFWwindow *w, int a, int b, int c, int d) {
    (void)w;
    (void)a;
    (void)b;
    (void)c;
    (void)d;
}

__attribute__((visibility("default"))) void glfwSetWindowAspectRatio(GLFWwindow *w, int n, int d) {
    (void)w;
    (void)n;
    (void)d;
}

__attribute__((visibility("default"))) void glfwGetFramebufferSize(GLFWwindow *w, int *width, int *height) {
    if (!w) return;
    if (w->sdl_win && p_SDL_GetWindowSizeInPixels) {
        p_SDL_GetWindowSizeInPixels(w->sdl_win, &w->fb_width, &w->fb_height);
    }
    if (width) *width = w->fb_width;
    if (height) *height = w->fb_height;
}

__attribute__((visibility("default"))) void glfwGetWindowFrameSize(GLFWwindow *w, int *l, int *t, int *r, int *b) {
    (void)w;
    if (l) *l = 0;
    if (t) *t = 0;
    if (r) *r = 0;
    if (b) *b = 0;
}

__attribute__((visibility("default"))) void glfwGetWindowContentScale(GLFWwindow *w, float *xs, float *ys) {
    (void)w;
    if (xs) *xs = 1.0f;
    if (ys) *ys = 1.0f;
}

__attribute__((visibility("default"))) void glfwIconifyWindow(GLFWwindow *w) {
    if (w) w->iconified = GLFW_TRUE;
}

__attribute__((visibility("default"))) void glfwRestoreWindow(GLFWwindow *w) {
    if (w) {
        w->iconified = GLFW_FALSE;
        w->maximized = GLFW_FALSE;
    }
}

__attribute__((visibility("default"))) void glfwMaximizeWindow(GLFWwindow *w) {
    if (w) w->maximized = GLFW_TRUE;
}

__attribute__((visibility("default"))) void glfwShowWindow(GLFWwindow *w) {
    if (w) {
        w->visible = GLFW_TRUE;
        if (w->sdl_win && p_SDL_ShowWindow) p_SDL_ShowWindow(w->sdl_win);
    }
}

__attribute__((visibility("default"))) void glfwHideWindow(GLFWwindow *w) {
    if (w) {
        w->visible = GLFW_FALSE;
        if (w->sdl_win && p_SDL_HideWindow) p_SDL_HideWindow(w->sdl_win);
    }
}

__attribute__((visibility("default"))) void glfwFocusWindow(GLFWwindow *w) {
    if (w) w->focused = GLFW_TRUE;
}

__attribute__((visibility("default"))) void glfwRequestWindowAttention(GLFWwindow *w) {
    (void)w;
}

__attribute__((visibility("default"))) GLFWmonitor *glfwGetWindowMonitor(GLFWwindow *w) {
    (void)w;
    return NULL;
}

__attribute__((visibility("default"))) void glfwSetWindowMonitor(
    GLFWwindow *w, GLFWmonitor *m, int x, int y, int width, int height, int rate
) {
    (void)m;
    (void)x;
    (void)y;
    (void)rate;
    if (w && width > 0 && height > 0) glfwSetWindowSize(w, width, height);
}

__attribute__((visibility("default"))) int glfwGetWindowAttrib(GLFWwindow *w, int attrib) {
    if (!w) return 0;
    switch (attrib) {
        case GLFW_FOCUSED: return w->focused;
        case GLFW_ICONIFIED: return w->iconified;
        case GLFW_VISIBLE: return w->visible;
        case GLFW_MAXIMIZED: return w->maximized;
        case GLFW_RESIZABLE: return GLFW_TRUE;
        case GLFW_CLIENT_API: return g_hint_client_api;
        case GLFW_CONTEXT_VERSION_MAJOR: return g_hint_gl_major;
        case GLFW_CONTEXT_VERSION_MINOR: return g_hint_gl_minor;
        default: return 0;
    }
}

__attribute__((visibility("default"))) void glfwSetWindowAttrib(GLFWwindow *w, int attrib, int value) {
    (void)w;
    (void)attrib;
    (void)value;
}

__attribute__((visibility("default"))) void glfwSetWindowUserPointer(GLFWwindow *w, void *ptr) {
    if (w) w->user_ptr = ptr;
}

__attribute__((visibility("default"))) void *glfwGetWindowUserPointer(GLFWwindow *w) {
    return w ? w->user_ptr : NULL;
}

__attribute__((visibility("default"))) void glfwMakeContextCurrent(GLFWwindow *w) {
    g_current_ctx_win = w;
    if (w && w->sdl_win && w->gl_ctx && p_SDL_GL_MakeCurrent) {
        p_SDL_GL_MakeCurrent(w->sdl_win, w->gl_ctx);
    } else if (!w && p_SDL_GL_MakeCurrent) {
        p_SDL_GL_MakeCurrent(NULL, NULL);
    }
}

__attribute__((visibility("default"))) GLFWwindow *glfwGetCurrentContext(void) {
    return g_current_ctx_win;
}

__attribute__((visibility("default"))) void glfwSwapBuffers(GLFWwindow *w) {
    if (w && w->sdl_win && p_SDL_GL_SwapWindow) p_SDL_GL_SwapWindow(w->sdl_win);
}

__attribute__((visibility("default"))) void glfwSwapInterval(int interval) {
    if (p_SDL_GL_SetSwapInterval) p_SDL_GL_SetSwapInterval(interval);
}

__attribute__((visibility("default"))) int glfwExtensionSupported(const char *extension) {
    (void)extension;
    return GLFW_TRUE;
}

__attribute__((visibility("default"))) void *glfwGetProcAddress(const char *procname) {
    ensure_sdl_syms();
    return p_SDL_GL_GetProcAddress ? p_SDL_GL_GetProcAddress(procname) : NULL;
}

__attribute__((visibility("default"))) void glfwPollEvents(void) {
    if (!p_SDL_PollEvent) return;
    SDL_Event_t ev;
    while (p_SDL_PollEvent(&ev)) {
        dispatch_sdl_event(&ev);
    }
}

__attribute__((visibility("default"))) void glfwWaitEvents(void) {
    if (!p_SDL_WaitEventTimeout) {
        glfwPollEvents();
        return;
    }
    SDL_Event_t ev;
    if (p_SDL_WaitEventTimeout(&ev, 16)) {
        dispatch_sdl_event(&ev);
    }
    glfwPollEvents();
}

__attribute__((visibility("default"))) void glfwWaitEventsTimeout(double timeout) {
    if (!p_SDL_WaitEventTimeout) {
        glfwPollEvents();
        return;
    }
    int ms = (int)(timeout * 1000.0);
    if (ms < 0) ms = 0;
    SDL_Event_t ev;
    if (p_SDL_WaitEventTimeout(&ev, ms)) {
        dispatch_sdl_event(&ev);
    }
    glfwPollEvents();
}

__attribute__((visibility("default"))) void glfwPostEmptyEvent(void) {}

__attribute__((visibility("default"))) int glfwGetInputMode(GLFWwindow *w, int mode) {
    if (!w) return 0;
    if (mode == GLFW_CURSOR) return w->cursor_mode;
    return 0;
}

__attribute__((visibility("default"))) void glfwSetInputMode(GLFWwindow *w, int mode, int value) {
    if (!w) return;
    if (mode == GLFW_CURSOR) {
        w->cursor_mode = value;
        if (w->sdl_win && p_SDL_SetWindowRelativeMouseMode) {
            p_SDL_SetWindowRelativeMouseMode(
                w->sdl_win,
                (value == GLFW_CURSOR_DISABLED) ? 1 : 0
            );
        }
        if (w->sdl_win && p_SDL_StartTextInput && p_SDL_StopTextInput) {
            if (value == GLFW_CURSOR_DISABLED) {
                p_SDL_StopTextInput(w->sdl_win);
            } else {
                p_SDL_StartTextInput(w->sdl_win);
            }
        }
    }
}

__attribute__((visibility("default"))) int glfwRawMouseMotionSupported(void) {
    return GLFW_TRUE;
}

__attribute__((visibility("default"))) const char *glfwGetKeyName(int key, int scancode) {
    (void)key;
    (void)scancode;
    return NULL;
}

__attribute__((visibility("default"))) int glfwGetKeyScancode(int key) {
    (void)key;
    return -1;
}

__attribute__((visibility("default"))) int glfwGetKey(GLFWwindow *w, int key) {
    if (!w || key < 0 || key >= 512) return GLFW_RELEASE;
    return w->key_states[key];
}

__attribute__((visibility("default"))) int glfwGetMouseButton(GLFWwindow *w, int button) {
    if (!w || button < 0 || button >= 8) return GLFW_RELEASE;
    return w->mouse_states[button];
}

__attribute__((visibility("default"))) void glfwGetCursorPos(GLFWwindow *w, double *xpos, double *ypos) {
    if (!w) return;
    if (xpos) *xpos = w->cursor_x;
    if (ypos) *ypos = w->cursor_y;
}

__attribute__((visibility("default"))) void glfwSetCursorPos(GLFWwindow *w, double xpos, double ypos) {
    if (!w) return;
    w->cursor_x = xpos;
    w->cursor_y = ypos;
}

__attribute__((visibility("default"))) GLFWcursor *glfwCreateCursor(const GLFWimage *img, int x, int y) {
    (void)img;
    (void)x;
    (void)y;
    return NULL;
}

__attribute__((visibility("default"))) GLFWcursor *glfwCreateStandardCursor(int shape) {
    (void)shape;
    return NULL;
}

__attribute__((visibility("default"))) void glfwDestroyCursor(GLFWcursor *c) {
    (void)c;
}

__attribute__((visibility("default"))) void glfwSetCursor(GLFWwindow *w, GLFWcursor *c) {
    (void)w;
    (void)c;
}

#define DEF_CB(fn_type, name, field) \
    __attribute__((visibility("default"))) fn_type name(GLFWwindow *w, fn_type cb) { \
        if (!w) return NULL; \
        fn_type old = w->field; \
        w->field = cb; \
        return old; \
    }

DEF_CB(GLFWwindowposfun, glfwSetWindowPosCallback, pos_cb)
DEF_CB(GLFWwindowsizefun, glfwSetWindowSizeCallback, size_cb)
DEF_CB(GLFWwindowclosefun, glfwSetWindowCloseCallback, close_cb)
DEF_CB(GLFWwindowrefreshfun, glfwSetWindowRefreshCallback, refresh_cb)
DEF_CB(GLFWwindowfocusfun, glfwSetWindowFocusCallback, focus_cb)
DEF_CB(GLFWwindowiconifyfun, glfwSetWindowIconifyCallback, iconify_cb)
DEF_CB(GLFWwindowmaximizefun, glfwSetWindowMaximizeCallback, maximize_cb)
DEF_CB(GLFWframebuffersizefun, glfwSetFramebufferSizeCallback, fbsize_cb)
DEF_CB(GLFWwindowcontentscalefun, glfwSetWindowContentScaleCallback, scale_cb)
DEF_CB(GLFWmousebuttonfun, glfwSetMouseButtonCallback, mouse_btn_cb)
DEF_CB(GLFWcursorposfun, glfwSetCursorPosCallback, cursor_pos_cb)
DEF_CB(GLFWcursorenterfun, glfwSetCursorEnterCallback, cursor_enter_cb)
DEF_CB(GLFWscrollfun, glfwSetScrollCallback, scroll_cb)
DEF_CB(GLFWkeyfun, glfwSetKeyCallback, key_cb)
DEF_CB(GLFWcharfun, glfwSetCharCallback, char_cb)
DEF_CB(GLFWcharmodsfun, glfwSetCharModsCallback, char_mods_cb)
DEF_CB(GLFWdropfun, glfwSetDropCallback, drop_cb)

__attribute__((visibility("default"))) int glfwJoystickPresent(int jid) {
    (void)jid;
    return GLFW_FALSE;
}
__attribute__((visibility("default"))) const float *glfwGetJoystickAxes(int jid, int *count) {
    (void)jid;
    if (count) *count = 0;
    return NULL;
}
__attribute__((visibility("default"))) const unsigned char *glfwGetJoystickButtons(int jid, int *count) {
    (void)jid;
    if (count) *count = 0;
    return NULL;
}
__attribute__((visibility("default"))) const unsigned char *glfwGetJoystickHats(int jid, int *count) {
    (void)jid;
    if (count) *count = 0;
    return NULL;
}
__attribute__((visibility("default"))) const char *glfwGetJoystickName(int jid) {
    (void)jid;
    return NULL;
}
__attribute__((visibility("default"))) const char *glfwGetJoystickGUID(int jid) {
    (void)jid;
    return NULL;
}
__attribute__((visibility("default"))) GLFWjoystickfun glfwSetJoystickCallback(GLFWjoystickfun cb) {
    GLFWjoystickfun old = g_joystick_cb;
    g_joystick_cb = cb;
    return old;
}
__attribute__((visibility("default"))) int glfwJoystickIsGamepad(int jid) {
    (void)jid;
    return GLFW_FALSE;
}
__attribute__((visibility("default"))) int glfwGetGamepadState(int jid, GLFWgamepadstate *state) {
    (void)jid;
    if (state) memset(state, 0, sizeof(*state));
    return GLFW_FALSE;
}
__attribute__((visibility("default"))) const char *glfwGetGamepadName(int jid) {
    (void)jid;
    return NULL;
}

__attribute__((visibility("default"))) void glfwSetClipboardString(GLFWwindow *w, const char *str) {
    (void)w;
    if (p_SDL_SetClipboardText) p_SDL_SetClipboardText(str ? str : "");
}

__attribute__((visibility("default"))) const char *glfwGetClipboardString(GLFWwindow *w) {
    (void)w;
    if (!p_SDL_GetClipboardText) return "";
    free(g_clipboard_cache);
    char *txt = p_SDL_GetClipboardText();
    g_clipboard_cache = txt ? strdup(txt) : strdup("");
    if (txt && p_SDL_free) p_SDL_free(txt);
    return g_clipboard_cache;
}

__attribute__((visibility("default"))) double glfwGetTime(void) {
    return monotonic_seconds() - g_time_offset;
}

__attribute__((visibility("default"))) void glfwSetTime(double time_val) {
    g_time_offset = monotonic_seconds() - time_val;
}

__attribute__((visibility("default"))) uint64_t glfwGetTimerValue(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (uint64_t)ts.tv_sec * 1000000000ULL + (uint64_t)ts.tv_nsec;
}

__attribute__((visibility("default"))) uint64_t glfwGetTimerFrequency(void) {
    return 1000000000ULL;
}

__attribute__((visibility("default"))) int glfwVulkanSupported(void) {
    return GLFW_FALSE;
}

__attribute__((visibility("default"))) const char **glfwGetRequiredInstanceExtensions(uint32_t *count) {
    if (count) *count = 0;
    return NULL;
}

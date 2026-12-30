#include <android/log.h>
#include <android/native_window.h>
#include <android/native_window_jni.h>
#include <dirent.h>
#include <dlfcn.h>
#include <jni.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

#define LOG_TAG "OxideRuntime"
#define LOGI(...) __android_log_print(ANDROID_LOG_INFO, LOG_TAG, __VA_ARGS__)
#define LOGE(...) __android_log_print(ANDROID_LOG_ERROR, LOG_TAG, __VA_ARGS__)

static pthread_mutex_t g_surface_mutex = PTHREAD_MUTEX_INITIALIZER;
static ANativeWindow *g_native_window = NULL;
static int g_window_width = 0;
static int g_window_height = 0;

typedef enum {
    INPUT_KEY = 1,
    INPUT_MOUSE_BUTTON = 2,
    INPUT_CURSOR_POS = 3,
    INPUT_SCROLL = 4
} InputEventType;

typedef struct {
    InputEventType type;
    int a;
    int b;
    int c;
    int d;
    double x;
    double y;
} InputEvent;

#define INPUT_QUEUE_CAP 256
static pthread_mutex_t g_input_mutex = PTHREAD_MUTEX_INITIALIZER;
static InputEvent g_input_queue[INPUT_QUEUE_CAP];
static int g_input_head = 0;
static int g_input_tail = 0;
static int g_input_count = 0;

static void push_input_event(InputEvent ev) {
    pthread_mutex_lock(&g_input_mutex);
    if (g_input_count == INPUT_QUEUE_CAP) {
        g_input_head = (g_input_head + 1) % INPUT_QUEUE_CAP;
        g_input_count--;
    }
    g_input_queue[g_input_tail] = ev;
    g_input_tail = (g_input_tail + 1) % INPUT_QUEUE_CAP;
    g_input_count++;
    pthread_mutex_unlock(&g_input_mutex);
}

/* Exported symbols for Android LWJGL/EGL renderer hooks */
__attribute__((visibility("default")))
ANativeWindow *oxide_get_native_window(void) {
    pthread_mutex_lock(&g_surface_mutex);
    ANativeWindow *win = g_native_window;
    pthread_mutex_unlock(&g_surface_mutex);
    return win;
}

__attribute__((visibility("default")))
int oxide_get_window_width(void) {
    pthread_mutex_lock(&g_surface_mutex);
    int w = g_window_width;
    pthread_mutex_unlock(&g_surface_mutex);
    return w;
}

__attribute__((visibility("default")))
int oxide_get_window_height(void) {
    pthread_mutex_lock(&g_surface_mutex);
    int h = g_window_height;
    pthread_mutex_unlock(&g_surface_mutex);
    return h;
}

__attribute__((visibility("default")))
int oxide_poll_input_event(InputEvent *out_ev) {
    if (!out_ev) return 0;
    pthread_mutex_lock(&g_input_mutex);
    if (g_input_count == 0) {
        pthread_mutex_unlock(&g_input_mutex);
        return 0;
    }
    *out_ev = g_input_queue[g_input_head];
    g_input_head = (g_input_head + 1) % INPUT_QUEUE_CAP;
    g_input_count--;
    pthread_mutex_unlock(&g_input_mutex);
    return 1;
}

JNIEXPORT void JNICALL
Java_com_oxide_launcher_runtime_RuntimeBridge_nativeSetSurface(
    JNIEnv *env, jclass clazz, jobject surface
) {
    (void)clazz;
    pthread_mutex_lock(&g_surface_mutex);
    if (g_native_window != NULL) {
        ANativeWindow_release(g_native_window);
        g_native_window = NULL;
    }
    if (surface != NULL) {
        g_native_window = ANativeWindow_fromSurface(env, surface);
        if (g_native_window != NULL) {
            g_window_width = ANativeWindow_getWidth(g_native_window);
            g_window_height = ANativeWindow_getHeight(g_native_window);
            LOGI("NativeWindow bound: %dx%d", g_window_width, g_window_height);
        }
    }
    pthread_mutex_unlock(&g_surface_mutex);
}

JNIEXPORT void JNICALL
Java_com_oxide_launcher_runtime_RuntimeBridge_nativeClearSurface(
    JNIEnv *env, jclass clazz
) {
    (void)env;
    (void)clazz;
    pthread_mutex_lock(&g_surface_mutex);
    if (g_native_window != NULL) {
        ANativeWindow_release(g_native_window);
        g_native_window = NULL;
        g_window_width = 0;
        g_window_height = 0;
        LOGI("NativeWindow released");
    }
    pthread_mutex_unlock(&g_surface_mutex);
}

JNIEXPORT void JNICALL
Java_com_oxide_launcher_runtime_RuntimeBridge_nativeSendKeyEvent(
    JNIEnv *env, jclass clazz, jint key, jint scancode, jint action, jint mods
) {
    (void)env;
    (void)clazz;
    InputEvent ev = {0};
    ev.type = INPUT_KEY;
    ev.a = key;
    ev.b = scancode;
    ev.c = action;
    ev.d = mods;
    push_input_event(ev);
}

JNIEXPORT void JNICALL
Java_com_oxide_launcher_runtime_RuntimeBridge_nativeSendMouseButton(
    JNIEnv *env, jclass clazz, jint button, jint action
) {
    (void)env;
    (void)clazz;
    InputEvent ev = {0};
    ev.type = INPUT_MOUSE_BUTTON;
    ev.a = button;
    ev.b = action;
    push_input_event(ev);
}

JNIEXPORT void JNICALL
Java_com_oxide_launcher_runtime_RuntimeBridge_nativeSendCursorPos(
    JNIEnv *env, jclass clazz, jdouble x, jdouble y
) {
    (void)env;
    (void)clazz;
    InputEvent ev = {0};
    ev.type = INPUT_CURSOR_POS;
    ev.x = x;
    ev.y = y;
    push_input_event(ev);
}

JNIEXPORT void JNICALL
Java_com_oxide_launcher_runtime_RuntimeBridge_nativeSendScroll(
    JNIEnv *env, jclass clazz, jdouble dx, jdouble dy
) {
    (void)env;
    (void)clazz;
    InputEvent ev = {0};
    ev.type = INPUT_SCROLL;
    ev.x = dx;
    ev.y = dy;
    push_input_event(ev);
}

JNIEXPORT jint JNICALL
Java_com_oxide_launcher_runtime_RuntimeBridge_nativeGetQueuedInputCount(
    JNIEnv *env, jclass clazz
) {
    (void)env;
    (void)clazz;
    pthread_mutex_lock(&g_input_mutex);
    int c = g_input_count;
    pthread_mutex_unlock(&g_input_mutex);
    return c;
}

typedef jint (*JNI_CreateJavaVM_fn)(JavaVM **pvm, void **penv, void *args);

typedef struct {
    int read_fd;
    char *log_path;
} LogReaderCtx;

static void *log_reader_thread(void *arg) {
    LogReaderCtx *ctx = (LogReaderCtx *)arg;
    FILE *fp = NULL;
    if (ctx->log_path && ctx->log_path[0] != '\0') {
        fp = fopen(ctx->log_path, "w");
    }

    char buf[1024];
    ssize_t n;
    while ((n = read(ctx->read_fd, buf, sizeof(buf) - 1)) > 0) {
        buf[n] = '\0';
        __android_log_print(ANDROID_LOG_INFO, "OxideGame", "%s", buf);
        if (fp) {
            fwrite(buf, 1, (size_t)n, fp);
            fflush(fp);
        }
    }

    if (fp) fclose(fp);
    close(ctx->read_fd);
    free(ctx->log_path);
    free(ctx);
    return NULL;
}

typedef struct {
    JNI_CreateJavaVM_fn create_vm;
    int jvm_argc;
    char **jvm_argv;
    char *main_class;
    int game_argc;
    char **game_argv;
} JvmLaunchCtx;

static void *jvm_runner_thread(void *arg) {
    JvmLaunchCtx *ctx = (JvmLaunchCtx *)arg;
    LOGI("Creating JVM in-process via JNI_CreateJavaVM (%d JVM args, %d game args)...",
         ctx->jvm_argc, ctx->game_argc);

    JavaVMOption *options = (JavaVMOption *)calloc((size_t)ctx->jvm_argc, sizeof(JavaVMOption));
    for (int i = 0; i < ctx->jvm_argc; i++) {
        options[i].optionString = ctx->jvm_argv[i];
        options[i].extraInfo = NULL;
    }

    JavaVMInitArgs vm_args;
    memset(&vm_args, 0, sizeof(vm_args));
    vm_args.version = 0x00010008; // JNI_VERSION_1_8
    vm_args.nOptions = ctx->jvm_argc;
    vm_args.options = options;
    vm_args.ignoreUnrecognized = JNI_TRUE;

    JavaVM *jvm = NULL;
    JNIEnv *jenv = NULL;
    jint rc = ctx->create_vm(&jvm, (void **)&jenv, &vm_args);
    free(options);

    if (rc != JNI_OK || !jvm || !jenv) {
        LOGE("JNI_CreateJavaVM failed with code %d", rc);
        fprintf(stderr, "JNI_CreateJavaVM failed with code %d\n", rc);
        fflush(stderr);
        goto cleanup;
    }

    char *slashed = strdup(ctx->main_class);
    for (char *p = slashed; *p; p++) {
        if (*p == '.') *p = '/';
    }

    jclass main_cls = (*jenv)->FindClass(jenv, slashed);
    free(slashed);

    if (!main_cls || (*jenv)->ExceptionCheck(jenv)) {
        LOGE("Failed to find main class: %s", ctx->main_class);
        if ((*jenv)->ExceptionCheck(jenv)) {
            (*jenv)->ExceptionDescribe(jenv);
            (*jenv)->ExceptionClear(jenv);
        }
        goto cleanup;
    }

    jmethodID main_mid = (*jenv)->GetStaticMethodID(jenv, main_cls, "main", "([Ljava/lang/String;)V");
    if (!main_mid || (*jenv)->ExceptionCheck(jenv)) {
        LOGE("Failed to find static main(String[]) on %s", ctx->main_class);
        if ((*jenv)->ExceptionCheck(jenv)) {
            (*jenv)->ExceptionDescribe(jenv);
            (*jenv)->ExceptionClear(jenv);
        }
        goto cleanup;
    }

    jclass str_cls = (*jenv)->FindClass(jenv, "java/lang/String");
    jobjectArray jargs = (*jenv)->NewObjectArray(jenv, ctx->game_argc, str_cls, NULL);
    for (int i = 0; i < ctx->game_argc; i++) {
        jstring s = (*jenv)->NewStringUTF(jenv, ctx->game_argv[i]);
        (*jenv)->SetObjectArrayElement(jenv, jargs, i, s);
        (*jenv)->DeleteLocalRef(jenv, s);
    }

    LOGI("Invoking %s.main()...", ctx->main_class);
    (*jenv)->CallStaticVoidMethod(jenv, main_cls, main_mid, jargs);
    if ((*jenv)->ExceptionCheck(jenv)) {
        LOGE("Uncaught exception in %s.main():", ctx->main_class);
        (*jenv)->ExceptionDescribe(jenv);
        (*jenv)->ExceptionClear(jenv);
        fprintf(stderr, "[OxideRuntime] JVM exited with uncaught exception\n");
    } else {
        LOGI("%s.main() finished", ctx->main_class);
        fprintf(stderr, "[OxideRuntime] JVM exited normally\n");
    }
    fflush(stdout);
    fflush(stderr);

cleanup:
    for (int i = 0; i < ctx->jvm_argc; i++) free(ctx->jvm_argv[i]);
    free(ctx->jvm_argv);
    for (int i = 0; i < ctx->game_argc; i++) free(ctx->game_argv[i]);
    free(ctx->game_argv);
    free(ctx->main_class);
    free(ctx);
    return NULL;
}

static void preload_jre_libs(const char *jre_home) {
    dlopen("libc++_shared.so", RTLD_GLOBAL | RTLD_LAZY);
    const char *deps[] = {
        "%s/lib/libc++_shared.so",
        "%s/lib/libandroid-shmem.so",
        "%s/lib/libtinyiconv.so",
        "%s/lib/libffi.so",
        "%s/lib/libz.so",
        "%s/lib/libfreetype.so",
        "%s/lib/libjsig.so",
        "%s/lib/libjli.so",
        "%s/lib/jli/libjli.so",
    };
    char path[1024];
    for (size_t i = 0; i < sizeof(deps) / sizeof(deps[0]); i++) {
        snprintf(path, sizeof(path), deps[i], jre_home);
        if (access(path, R_OK) == 0) {
            void *h = dlopen(path, RTLD_GLOBAL | RTLD_LAZY);
            if (!h) {
                LOGE("Preload %s failed: %s", path, dlerror());
            } else {
                LOGI("Preloaded %s", path);
            }
        }
    }
}

static void *open_libjvm(const char *jre_home, char *err_buf, size_t err_buf_size) {
    preload_jre_libs(jre_home);

    const char *candidates[] = {
        "%s/lib/server/libjvm.so",
        "%s/lib/aarch64/server/libjvm.so",
        "%s/jre/lib/aarch64/server/libjvm.so",
    };
    char path[1024];
    int found_file = 0;
    char last_dlerror[512] = {0};

    for (size_t i = 0; i < sizeof(candidates) / sizeof(candidates[0]); i++) {
        snprintf(path, sizeof(path), candidates[i], jre_home);
        if (access(path, R_OK) == 0) {
            found_file = 1;
            void *handle = dlopen(path, RTLD_GLOBAL | RTLD_LAZY);
            if (handle != NULL) {
                LOGI("Loaded libjvm from %s", path);
                return handle;
            }
            const char *dlerr = dlerror();
            if (dlerr) {
                snprintf(last_dlerror, sizeof(last_dlerror), "%s", dlerr);
                LOGE("dlopen(%s) failed: %s", path, dlerr);
            }
        }
    }

    if (found_file) {
        snprintf(err_buf, err_buf_size, "ERR: Found libjvm.so but dlopen failed: %s", last_dlerror);
    } else {
        snprintf(err_buf, err_buf_size, "ERR: libjvm.so not found in Android JRE directory (%s)", jre_home);
    }
    return NULL;
}

static void try_dlopen_global(const char *path) {
    if (access(path, R_OK) == 0) {
        void *h = dlopen(path, RTLD_GLOBAL | RTLD_LAZY);
        if (!h) {
            LOGE("Post-JVM preload %s failed: %s", path, dlerror());
        } else {
            LOGI("Post-JVM preloaded %s", path);
        }
    }
}

static void preload_post_jvm_libs(const char *jre_home) {
    const char *ordered[] = {
        "libverify.so",
        "libjava.so",
        "libjimage.so",
        "libzip.so",
        "libnet.so",
        "libnio.so",
        "libextnet.so",
        "libmanagement.so",
        "libmanagement_agent.so",
        "libmanagement_ext.so",
        "libinstrument.so",
        "libprefs.so",
        "liblcms.so",
        "libmlib_image.so",
        "libjavajpeg.so",
        "libawt.so",
        "libawt_headless.so",
        "libfontmanager.so",
        "libsleef.so",
        "libsyslookup.so",
    };
    const char *sub_dirs[] = {"lib", "lib/aarch64", "jre/lib/aarch64"};
    char path[1024];

    for (size_t i = 0; i < sizeof(ordered) / sizeof(ordered[0]); i++) {
        for (size_t d = 0; d < sizeof(sub_dirs) / sizeof(sub_dirs[0]); d++) {
            snprintf(path, sizeof(path), "%s/%s/%s", jre_home, sub_dirs[d], ordered[i]);
            try_dlopen_global(path);
        }
    }

    for (size_t d = 0; d < sizeof(sub_dirs) / sizeof(sub_dirs[0]); d++) {
        char dir_path[1024];
        snprintf(dir_path, sizeof(dir_path), "%s/%s", jre_home, sub_dirs[d]);
        DIR *dir = opendir(dir_path);
        if (!dir) continue;
        struct dirent *ent;
        while ((ent = readdir(dir)) != NULL) {
            const char *name = ent->d_name;
            size_t len = strlen(name);
            if (len < 4 || strcmp(name + len - 3, ".so") != 0) continue;
            if (strcmp(name, "libawt_xawt.so") == 0 ||
                strcmp(name, "libjdwp.so") == 0 ||
                strcmp(name, "libdt_socket.so") == 0) {
                continue;
            }
            snprintf(path, sizeof(path), "%s/%s", dir_path, name);
            try_dlopen_global(path);
        }
        closedir(dir);
    }
}

typedef struct {
    int configured;
    char *jre_home;
    char *game_dir;
    char *natives_dir;
    char *renderer_id;
    char *renderer_lib;
    char *log_file;
    char *main_class;
    int jvm_argc;
    char **jvm_argv;
    int game_argc;
    char **game_argv;
} LaunchConfig;

static pthread_mutex_t g_cfg_mutex = PTHREAD_MUTEX_INITIALIZER;
static LaunchConfig g_launch_cfg = {0};

static void free_launch_config(LaunchConfig *cfg) {
    free(cfg->jre_home);
    free(cfg->game_dir);
    free(cfg->natives_dir);
    free(cfg->renderer_id);
    free(cfg->renderer_lib);
    free(cfg->log_file);
    free(cfg->main_class);
    for (int i = 0; i < cfg->jvm_argc; i++) free(cfg->jvm_argv[i]);
    free(cfg->jvm_argv);
    for (int i = 0; i < cfg->game_argc; i++) free(cfg->game_argv[i]);
    free(cfg->game_argv);
    memset(cfg, 0, sizeof(*cfg));
}

JNIEXPORT void JNICALL
Java_com_oxide_launcher_runtime_RuntimeBridge_nativeSetLaunchConfig(
    JNIEnv *env,
    jclass clazz,
    jstring jre_home_j,
    jstring game_dir_j,
    jstring natives_dir_j,
    jstring renderer_id_j,
    jstring renderer_lib_j,
    jstring log_file_j,
    jobjectArray jvm_args_array,
    jstring main_class_j,
    jobjectArray game_args_array
) {
    (void)clazz;
    const char *jre_home = (*env)->GetStringUTFChars(env, jre_home_j, NULL);
    const char *game_dir = (*env)->GetStringUTFChars(env, game_dir_j, NULL);
    const char *natives_dir = (*env)->GetStringUTFChars(env, natives_dir_j, NULL);
    const char *renderer_id = (*env)->GetStringUTFChars(env, renderer_id_j, NULL);
    const char *renderer_lib = (*env)->GetStringUTFChars(env, renderer_lib_j, NULL);
    const char *log_file = (*env)->GetStringUTFChars(env, log_file_j, NULL);
    const char *main_class = (*env)->GetStringUTFChars(env, main_class_j, NULL);

    jsize raw_jvm_n = (*env)->GetArrayLength(env, jvm_args_array);
    char **jvm_argv = (char **)calloc((size_t)raw_jvm_n + 16, sizeof(char *));
    int jvm_argc = 0;

    char tmp_dir[1024];
    snprintf(tmp_dir, sizeof(tmp_dir), "%s/../../tmp", jre_home);

    char prop_buf[1280];
    snprintf(prop_buf, sizeof(prop_buf), "-Djava.home=%s", jre_home);
    jvm_argv[jvm_argc++] = strdup(prop_buf);

    for (jsize i = 0; i < raw_jvm_n; i++) {
        jstring s = (jstring)(*env)->GetObjectArrayElement(env, jvm_args_array, i);
        const char *utf = (*env)->GetStringUTFChars(env, s, NULL);

        if (strcmp(utf, "-cp") == 0 && (i + 1) < raw_jvm_n) {
            (*env)->ReleaseStringUTFChars(env, s, utf);
            (*env)->DeleteLocalRef(env, s);
            i++;
            jstring cp_s = (jstring)(*env)->GetObjectArrayElement(env, jvm_args_array, i);
            const char *cp_utf = (*env)->GetStringUTFChars(env, cp_s, NULL);
            size_t len = strlen(cp_utf) + 32;
            char *cp_opt = (char *)malloc(len);
            snprintf(cp_opt, len, "-Djava.class.path=%s", cp_utf);
            jvm_argv[jvm_argc++] = cp_opt;
            (*env)->ReleaseStringUTFChars(env, cp_s, cp_utf);
            (*env)->DeleteLocalRef(env, cp_s);
            continue;
        }

        if (strcmp(utf, "-XX:+AlwaysPreTouch") != 0 &&
            strncmp(utf, "-Djava.io.tmpdir=", 17) != 0 &&
            strncmp(utf, "-Djna.tmpdir=", 13) != 0 &&
            strncmp(utf, "-Dorg.lwjgl.system.SharedLibraryExtractPath=", 44) != 0 &&
            strncmp(utf, "-Dio.netty.native.workdir=", 26) != 0) {
            jvm_argv[jvm_argc++] = strdup(utf);
        }
        (*env)->ReleaseStringUTFChars(env, s, utf);
        (*env)->DeleteLocalRef(env, s);
    }

    snprintf(prop_buf, sizeof(prop_buf), "-Djava.io.tmpdir=%s", tmp_dir);
    jvm_argv[jvm_argc++] = strdup(prop_buf);
    snprintf(prop_buf, sizeof(prop_buf), "-Djna.tmpdir=%s", tmp_dir);
    jvm_argv[jvm_argc++] = strdup(prop_buf);
    snprintf(prop_buf, sizeof(prop_buf), "-Dorg.lwjgl.system.SharedLibraryExtractPath=%s", tmp_dir);
    jvm_argv[jvm_argc++] = strdup(prop_buf);
    snprintf(prop_buf, sizeof(prop_buf), "-Dio.netty.native.workdir=%s", tmp_dir);
    jvm_argv[jvm_argc++] = strdup(prop_buf);
    snprintf(prop_buf, sizeof(prop_buf), "-Djna.boot.library.path=%s", natives_dir);
    jvm_argv[jvm_argc++] = strdup(prop_buf);
    jvm_argv[jvm_argc++] = strdup("-Djna.nosys=false");
    jvm_argv[jvm_argc++] = strdup("-Djna.nounpack=true");
    jvm_argv[jvm_argc++] = strdup("-Dorg.lwjgl.system.allocator=system");
    jvm_argv[jvm_argc++] = strdup("-Dorg.lwjgl.spvc.libname=spirv-cross-c-shared");
    jvm_argv[jvm_argc++] = strdup("-Dorg.lwjgl.glfw.libname=glfw");
    jvm_argv[jvm_argc++] = strdup("-Dorg.lwjgl.util.NoChecks=true");

    jsize game_n = (*env)->GetArrayLength(env, game_args_array);
    int game_argc = (int)game_n;
    char **game_argv = (char **)calloc((size_t)game_argc + 1, sizeof(char *));
    for (int i = 0; i < game_argc; i++) {
        jstring s = (jstring)(*env)->GetObjectArrayElement(env, game_args_array, i);
        const char *utf = (*env)->GetStringUTFChars(env, s, NULL);
        game_argv[i] = strdup(utf);
        (*env)->ReleaseStringUTFChars(env, s, utf);
        (*env)->DeleteLocalRef(env, s);
    }

    pthread_mutex_lock(&g_cfg_mutex);
    free_launch_config(&g_launch_cfg);
    g_launch_cfg.configured = 1;
    g_launch_cfg.jre_home = strdup(jre_home);
    g_launch_cfg.game_dir = strdup(game_dir);
    g_launch_cfg.natives_dir = strdup(natives_dir);
    g_launch_cfg.renderer_id = strdup(renderer_id);
    g_launch_cfg.renderer_lib = strdup(renderer_lib);
    g_launch_cfg.log_file = strdup(log_file);
    g_launch_cfg.main_class = strdup(main_class);
    g_launch_cfg.jvm_argc = jvm_argc;
    g_launch_cfg.jvm_argv = jvm_argv;
    g_launch_cfg.game_argc = game_argc;
    g_launch_cfg.game_argv = game_argv;
    pthread_mutex_unlock(&g_cfg_mutex);

    (*env)->ReleaseStringUTFChars(env, jre_home_j, jre_home);
    (*env)->ReleaseStringUTFChars(env, game_dir_j, game_dir);
    (*env)->ReleaseStringUTFChars(env, natives_dir_j, natives_dir);
    (*env)->ReleaseStringUTFChars(env, renderer_id_j, renderer_id);
    (*env)->ReleaseStringUTFChars(env, renderer_lib_j, renderer_lib);
    (*env)->ReleaseStringUTFChars(env, log_file_j, log_file);
    (*env)->ReleaseStringUTFChars(env, main_class_j, main_class);
}

__attribute__((visibility("default")))
int SDL_main(int argc, char *argv[]) {
    (void)argc;
    (void)argv;

    pthread_mutex_lock(&g_cfg_mutex);
    if (!g_launch_cfg.configured) {
        pthread_mutex_unlock(&g_cfg_mutex);
        LOGE("SDL_main entered without launch config");
        return 1;
    }
    LaunchConfig cfg = g_launch_cfg;
    memset(&g_launch_cfg, 0, sizeof(g_launch_cfg));
    pthread_mutex_unlock(&g_cfg_mutex);

    int pipe_fds[2];
    if (pipe(pipe_fds) == 0) {
        dup2(pipe_fds[1], STDOUT_FILENO);
        dup2(pipe_fds[1], STDERR_FILENO);
        close(pipe_fds[1]);

        LogReaderCtx *log_ctx = (LogReaderCtx *)malloc(sizeof(LogReaderCtx));
        log_ctx->read_fd = pipe_fds[0];
        log_ctx->log_path = strdup(cfg.log_file);
        pthread_t log_tid;
        pthread_create(&log_tid, NULL, log_reader_thread, log_ctx);
        pthread_detach(log_tid);
    }

    setenv("JAVA_HOME", cfg.jre_home, 1);
    setenv("HOME", cfg.game_dir, 1);
    setenv("OXIDE_RENDERER", cfg.renderer_id, 1);
    setenv("SDL_HINT_ANDROID_TRAP_BACK_BUTTON", "1", 1);
    setenv("SDL_HINT_ENABLE_SCREEN_KEYBOARD", "1", 1);
    setenv("SDL_HINT_RETURN_KEY_HIDES_IME", "1", 1);
    setenv("SDL_HINT_ANDROID_BLOCK_ON_PAUSE", "0", 1);
    setenv("SDL_OPENGL_FORCE_SRGB_FRAMEBUFFER", "0", 1);

    char ld_path[4096];
    snprintf(
        ld_path,
        sizeof(ld_path),
        "%s/lib:%s/lib/server:%s/lib/jli:%s/lib/aarch64:%s/lib/aarch64/server:%s/lib/aarch64/jli:%s",
        cfg.jre_home, cfg.jre_home, cfg.jre_home, cfg.jre_home, cfg.jre_home, cfg.jre_home, cfg.natives_dir
    );
    setenv("LD_LIBRARY_PATH", ld_path, 1);

    if (strcmp(cfg.renderer_id, "mobileglues") == 0 || strcmp(cfg.renderer_id, "angle") == 0) {
        int use_angle = (strcmp(cfg.renderer_id, "angle") == 0) ? 1 : 0;
        int mg_angle_mode = use_angle ? 2 : 1;
        int mg_depth_fix = use_angle ? 2 : 1;
        char mg_dir[1024];
        snprintf(mg_dir, sizeof(mg_dir), "%s/../../mg", cfg.jre_home);
        mkdir(mg_dir, 0755);
        setenv("MG_DIR_PATH", mg_dir, 1);
        setenv("FCL_VERSION_CODE", "1200", 1);

        char mg_cfg_path[1100];
        snprintf(mg_cfg_path, sizeof(mg_cfg_path), "%s/config.json", mg_dir);
        FILE *mg_fp = fopen(mg_cfg_path, "w");
        if (mg_fp) {
            fprintf(
                mg_fp,
                "{\n"
                "  \"enableANGLE\": %d,\n"
                "  \"ignoreError\": 2,\n"
                "  \"enableNoError\": 3,\n"
                "  \"maxGlslCacheSize\": 128,\n"
                "  \"enableExtTimerQuery\": 0,\n"
                "  \"enableExtComputeShader\": 0,\n"
                "  \"enableExtDirectStateAccess\": 1,\n"
                "  \"angleDepthClearFixMode\": %d,\n"
                "  \"bufferCoherentAsFlush\": 1,\n"
                "  \"customGLVersion\": 40,\n"
                "  \"fsr1Setting\": 0,\n"
                "  \"hideMGEnvLevel\": 0\n"
                "}\n",
                mg_angle_mode,
                mg_depth_fix
            );
            fclose(mg_fp);
        }

        char gl_path[1024];
        snprintf(gl_path, sizeof(gl_path), "%s/libmobileglues.so", cfg.natives_dir);
        setenv("SDL_OPENGL_LIBRARY", gl_path, 1);
        setenv("SDL_VIDEO_EGL_DRIVER", gl_path, 1);
    } else if (strcmp(cfg.renderer_id, "gl4es") == 0) {
        setenv("LIBGL_ES", "3", 1);
        setenv("LIBGL_GL", "32", 1);
        setenv("LIBGL_MIPMAP", "3", 1);
        setenv("LIBGL_NORMALIZE", "1", 1);
        setenv("LIBGL_NOERROR", "1", 1);
        setenv("LIBGL_SILENTSTUB", "1", 1);

        char gl_path[1024];
        snprintf(gl_path, sizeof(gl_path), "%s/libng_gl4es.so", cfg.natives_dir);
        setenv("SDL_OPENGL_LIBRARY", gl_path, 1);
    } else if (strcmp(cfg.renderer_id, "zink") == 0) {
        setenv("GALLIUM_DRIVER", "zink", 1);
        setenv("MESA_LOADER_DRIVER_OVERRIDE", "zink", 1);
        setenv("MESA_GL_VERSION_OVERRIDE", "4.6", 1);
        setenv("MESA_GLSL_VERSION_OVERRIDE", "460", 1);
        setenv("LIBGL_DRIVERS_PATH", cfg.natives_dir, 1);

        char egl_path[1024];
        snprintf(egl_path, sizeof(egl_path), "%s/libEGL_mesa.so", cfg.natives_dir);
        setenv("SDL_VIDEO_EGL_DRIVER", egl_path, 1);

        char gl_path[1024];
        snprintf(gl_path, sizeof(gl_path), "%s/libOSMesa_2300d.so", cfg.natives_dir);
        setenv("SDL_OPENGL_LIBRARY", gl_path, 1);
    }

    if (chdir(cfg.game_dir) != 0) {
        LOGE("Failed to chdir to %s", cfg.game_dir);
    }

    char tmp_dir[1024];
    snprintf(tmp_dir, sizeof(tmp_dir), "%s/../../tmp", cfg.jre_home);
    mkdir(tmp_dir, 0755);
    setenv("TMPDIR", tmp_dir, 1);

    char err_msg[640] = {0};
    void *jvm_handle = open_libjvm(cfg.jre_home, err_msg, sizeof(err_msg));
    if (!jvm_handle) {
        LOGE("%s", err_msg);
        fprintf(stderr, "%s\n[OxideRuntime] JVM exited with error\n", err_msg);
        fflush(stderr);
        free_launch_config(&cfg);
        return 1;
    }

    JNI_CreateJavaVM_fn create_vm = (JNI_CreateJavaVM_fn)dlsym(jvm_handle, "JNI_CreateJavaVM");
    if (!create_vm) {
        const char *msg = "ERR: JNI_CreateJavaVM symbol not found in libjvm.so";
        LOGE("%s", msg);
        fprintf(stderr, "%s\n[OxideRuntime] JVM exited with error\n", msg);
        fflush(stderr);
        free_launch_config(&cfg);
        return 1;
    }

    preload_post_jvm_libs(cfg.jre_home);

    char renderer_so[1024];
    if (strcmp(cfg.renderer_id, "angle") == 0 || strcmp(cfg.renderer_id, "mobileglues") == 0) {
        snprintf(renderer_so, sizeof(renderer_so), "%s/libmobileglues.so", cfg.natives_dir);
        try_dlopen_global(renderer_so);
    } else if (strcmp(cfg.renderer_id, "gl4es") == 0) {
        snprintf(renderer_so, sizeof(renderer_so), "%s/libng_gl4es.so", cfg.natives_dir);
        try_dlopen_global(renderer_so);
    } else if (strcmp(cfg.renderer_id, "zink") == 0) {
        snprintf(renderer_so, sizeof(renderer_so), "%s/libglapi.so", cfg.natives_dir);
        try_dlopen_global(renderer_so);
        snprintf(renderer_so, sizeof(renderer_so), "%s/libEGL_mesa.so", cfg.natives_dir);
        try_dlopen_global(renderer_so);
        snprintf(renderer_so, sizeof(renderer_so), "%s/libzink_dri.so", cfg.natives_dir);
        try_dlopen_global(renderer_so);
        snprintf(renderer_so, sizeof(renderer_so), "%s/libOSMesa_2300d.so", cfg.natives_dir);
        try_dlopen_global(renderer_so);
    }

    const char *bundled_libs[] = {
        "libglfw.so",
        "liblwjgl.so",
        "liblwjgl_opengl.so",
        "liblwjgl_stb.so",
        "liblwjgl_sdl.so",
        "liblwjgl_tinyfd.so",
        "liblwjgl_nanovg.so",
        "liblwjgl_spng.so",
        "libopenal.so",
        "libfreetype.so",
        "libspirv-cross-c-shared.so",
        "libshaderc.so",
        "libjnidispatch.so",
    };
    char bundled_path[1024];
    for (size_t i = 0; i < sizeof(bundled_libs) / sizeof(bundled_libs[0]); i++) {
        snprintf(bundled_path, sizeof(bundled_path), "%s/%s", cfg.natives_dir, bundled_libs[i]);
        try_dlopen_global(bundled_path);
    }

    JvmLaunchCtx *ctx = (JvmLaunchCtx *)malloc(sizeof(JvmLaunchCtx));
    ctx->create_vm = create_vm;
    ctx->jvm_argc = cfg.jvm_argc;
    ctx->jvm_argv = cfg.jvm_argv;
    ctx->main_class = cfg.main_class;
    ctx->game_argc = cfg.game_argc;
    ctx->game_argv = cfg.game_argv;

    /* Ownership of jvm_argv, main_class, and game_argv transferred to jvm_runner_thread */
    cfg.jvm_argv = NULL;
    cfg.jvm_argc = 0;
    cfg.main_class = NULL;
    cfg.game_argv = NULL;
    cfg.game_argc = 0;
    free_launch_config(&cfg);

    pthread_t jvm_tid;
    pthread_attr_t attr;
    pthread_attr_init(&attr);
    pthread_attr_setstacksize(&attr, 8 * 1024 * 1024);
    pthread_create(&jvm_tid, &attr, jvm_runner_thread, ctx);
    pthread_attr_destroy(&attr);
    pthread_join(jvm_tid, NULL);

    return 0;
}

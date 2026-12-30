cmake_minimum_required(VERSION 3.22.1)
project(oxide_runtime C CXX)

add_library(
    oxide_runtime
    SHARED
    oxide_runtime.c
)

add_library(
    glfw
    SHARED
    glfw_sdl3_shim.c
)

target_link_libraries(
    oxide_runtime
    android
    log
    EGL
    GLESv2
    dl
)

target_link_libraries(
    glfw
    log
    dl
)

cmake_minimum_required(VERSION 3.24)
project(ViseCompatViceHookSample VERSION 1.0.0 LANGUAGES CXX)

set(VISE_COMPAT_SDK_DIR "" CACHE PATH
    "Optional path to VISE sdk/compat when building outside an installed VISE CMake package")
set(VICEHOOK_LIB "" CACHE FILEPATH
    "Optional path to ViceHook.lib import library (auto-generated from compat/vicehook/vicehook.def on MSVC if omitted)")

if(NOT TARGET vise::compat_sdk)
    find_package(VISE 0.1 CONFIG QUIET)
endif()

if(NOT TARGET vise::compat_sdk)
    if(VISE_COMPAT_SDK_DIR STREQUAL "")
        get_filename_component(_repo_compat_dir "${CMAKE_CURRENT_SOURCE_DIR}/../../sdk/compat" ABSOLUTE)
        if(EXISTS "${_repo_compat_dir}/vicehook/main.h")
            set(VISE_COMPAT_SDK_DIR "${_repo_compat_dir}")
        endif()
    endif()

    if(NOT EXISTS "${VISE_COMPAT_SDK_DIR}/vicehook/main.h")
        message(FATAL_ERROR
            "Could not locate VISE ViceHook compatibility headers (sdk/compat/vicehook/main.h). "
            "Pass -DCMAKE_PREFIX_PATH=<sdk-prefix> or -DVISE_COMPAT_SDK_DIR=<path/to/sdk/compat>.")
    endif()

    add_library(vise_compat_vh_local INTERFACE)
    target_include_directories(vise_compat_vh_local INTERFACE "${VISE_COMPAT_SDK_DIR}")
    target_compile_features(vise_compat_vh_local INTERFACE cxx_std_20)
    add_library(vise::compat_sdk ALIAS vise_compat_vh_local)
endif()

# Always compile-check the ViceHook plugin source cleanly on every platform.
add_library(compat_vicehook_sample_obj OBJECT src/plugin.cpp)
target_link_libraries(compat_vicehook_sample_obj PRIVATE vise::compat_sdk)
target_compile_features(compat_vicehook_sample_obj PRIVATE cxx_std_20)
set_target_properties(compat_vicehook_sample_obj PROPERTIES
    CXX_EXTENSIONS OFF
    POSITION_INDEPENDENT_CODE ON
)

if(MSVC)
    target_compile_options(compat_vicehook_sample_obj PRIVATE /W4 /WX /permissive- /utf-8)
else()
    target_compile_options(compat_vicehook_sample_obj PRIVATE -Wall -Wextra -Wpedantic -Werror)
endif()

if(WIN32)
    set(_vh_link_target "")
    if(TARGET vise::compat_vicehook)
        set(_vh_link_target vise::compat_vicehook)
    elseif(NOT VICEHOOK_LIB STREQUAL "" AND EXISTS "${VICEHOOK_LIB}")
        set(_vh_link_target "${VICEHOOK_LIB}")
    elseif(MSVC)
        get_filename_component(_repo_vh_def "${CMAKE_CURRENT_SOURCE_DIR}/../../compat/vicehook/vicehook.def" ABSOLUTE)
        if(EXISTS "${_repo_vh_def}")
            set(_gen_vh_lib "${CMAKE_CURRENT_BINARY_DIR}/ViceHook.lib")
            add_custom_command(
                OUTPUT "${_gen_vh_lib}"
                COMMAND "${CMAKE_AR}" /nologo "/def:${_repo_vh_def}" /machine:x64 "/out:${_gen_vh_lib}"
                DEPENDS "${_repo_vh_def}"
                COMMENT "Generating ViceHook.lib import library from vicehook.def"
                VERBATIM
            )
            add_custom_target(compat_vicehook_sample_implib DEPENDS "${_gen_vh_lib}")
            set(_vh_link_target "${_gen_vh_lib}")
        endif()
    endif()

    if(NOT _vh_link_target STREQUAL "")
        add_library(compat_vicehook_sample MODULE $<TARGET_OBJECTS:compat_vicehook_sample_obj>)
        target_link_libraries(compat_vicehook_sample PRIVATE "${_vh_link_target}")
        if(TARGET compat_vicehook_sample_implib)
            add_dependencies(compat_vicehook_sample compat_vicehook_sample_implib)
        endif()
        set_target_properties(compat_vicehook_sample PROPERTIES
            PREFIX ""
            SUFFIX ".asi"
            LIBRARY_OUTPUT_DIRECTORY "${CMAKE_CURRENT_BINARY_DIR}/modules"
            RUNTIME_OUTPUT_DIRECTORY "${CMAKE_CURRENT_BINARY_DIR}/modules"
        )
    else()
        message(STATUS
            "compat_vicehook_sample: built object target only. "
            "Pass -DVICEHOOK_LIB=<path/to/ViceHook.lib> to link compat_vicehook_sample.asi.")
    endif()
endif()

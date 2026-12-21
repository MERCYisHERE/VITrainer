cmake_minimum_required(VERSION 3.24)
project(ViseCompatShviSample VERSION 1.0.0 LANGUAGES CXX)

set(VISE_COMPAT_SDK_DIR "" CACHE PATH
    "Optional path to VISE sdk/compat when building outside an installed VISE CMake package")

if(NOT TARGET vise::compat_sdk)
    find_package(VISE 0.1 CONFIG QUIET)
endif()

if(NOT TARGET vise::compat_sdk)
    if(VISE_COMPAT_SDK_DIR STREQUAL "")
        get_filename_component(_repo_compat_dir "${CMAKE_CURRENT_SOURCE_DIR}/../../sdk/compat" ABSOLUTE)
        if(EXISTS "${_repo_compat_dir}/shvi/shvi.hpp" AND EXISTS "${_repo_compat_dir}/shvi/shvi.h")
            set(VISE_COMPAT_SDK_DIR "${_repo_compat_dir}")
        endif()
    endif()

    if(NOT EXISTS "${VISE_COMPAT_SDK_DIR}/shvi/shvi.hpp" OR NOT EXISTS "${VISE_COMPAT_SDK_DIR}/shvi/shvi.h")
        message(FATAL_ERROR
            "Could not locate VISE ScriptHook-VI compatibility headers (sdk/compat/shvi/shvi.hpp). "
            "Pass -DCMAKE_PREFIX_PATH=<sdk-prefix> or -DVISE_COMPAT_SDK_DIR=<path/to/sdk/compat>.")
    endif()

    add_library(vise_compat_shvi_local INTERFACE)
    target_include_directories(vise_compat_shvi_local INTERFACE "${VISE_COMPAT_SDK_DIR}")
    target_compile_features(vise_compat_shvi_local INTERFACE cxx_std_20)
    add_library(vise::compat_sdk ALIAS vise_compat_shvi_local)
endif()

add_library(compat_shvi_sample MODULE src/plugin.cpp)
target_link_libraries(compat_shvi_sample PRIVATE vise::compat_sdk)
target_compile_features(compat_shvi_sample PRIVATE cxx_std_20)

if(WIN32)
    set(_plugin_suffix ".asi")
else()
    set(_plugin_suffix ".so")
endif()

set_target_properties(compat_shvi_sample PROPERTIES
    CXX_EXTENSIONS OFF
    POSITION_INDEPENDENT_CODE ON
    PREFIX ""
    SUFFIX "${_plugin_suffix}"
    LIBRARY_OUTPUT_DIRECTORY "${CMAKE_CURRENT_BINARY_DIR}/modules"
    RUNTIME_OUTPUT_DIRECTORY "${CMAKE_CURRENT_BINARY_DIR}/modules"
)

if(CMAKE_SYSTEM_NAME STREQUAL "Linux")
    target_link_options(compat_shvi_sample PRIVATE -Wl,--hash-style=both)
endif()

if(MSVC)
    target_compile_options(compat_shvi_sample PRIVATE /W4 /WX /permissive- /utf-8)
else()
    target_compile_options(compat_shvi_sample PRIVATE -Wall -Wextra -Wpedantic -Werror)
endif()

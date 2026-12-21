cmake_minimum_required(VERSION 3.24)
project(ViseCppTelemetryHud VERSION 0.1.0 LANGUAGES CXX)

option(VISE_TELEMETRY_HUD_BUILD_TESTS "Build standalone telemetry math unit tests" ON)

set(VISE_SDK_ROOT "" CACHE PATH
    "Optional path to a VISE SDK root (containing include/ or sdk headers) when building outside an installed VISE CMake package")
set(VISE_SDK_INCLUDE_DIR "" CACHE PATH
    "Optional direct path to VISE sdk/include")

# Prefer an installed VISE CMake package when CMAKE_PREFIX_PATH is configured.
# Note: VISE's installed package exports vise::sdk and vise::sdk_cpp; we expose
# a unified VISE::sdk target regardless of whether the SDK comes from an
# installed package, -DVISE_SDK_ROOT=..., -DVISE_SDK_INCLUDE_DIR=..., or the
# in-tree repository checkout.
if(NOT TARGET VISE::sdk AND NOT TARGET vise::sdk_cpp)
    if(NOT VISE_SDK_ROOT STREQUAL "")
        find_package(VISE 0.1 CONFIG QUIET PATHS "${VISE_SDK_ROOT}")
    else()
        find_package(VISE 0.1 CONFIG QUIET)
    endif()
endif()

if(TARGET VISE::sdk)
    set(_vise_sdk_target VISE::sdk)
elseif(TARGET vise::sdk_cpp)
    add_library(vise_sdk_compat INTERFACE)
    target_link_libraries(vise_sdk_compat INTERFACE vise::sdk_cpp)
    add_library(VISE::sdk ALIAS vise_sdk_compat)
    set(_vise_sdk_target VISE::sdk)
else()
    set(_resolved_sdk_include "")
    if(NOT VISE_SDK_INCLUDE_DIR STREQUAL "" AND
       EXISTS "${VISE_SDK_INCLUDE_DIR}/vise.hpp" AND
       EXISTS "${VISE_SDK_INCLUDE_DIR}/vise_game.hpp")
        get_filename_component(_resolved_sdk_include "${VISE_SDK_INCLUDE_DIR}" ABSOLUTE)
    elseif(NOT VISE_SDK_ROOT STREQUAL "")
        if(EXISTS "${VISE_SDK_ROOT}/include/vise.hpp" AND
           EXISTS "${VISE_SDK_ROOT}/include/vise_game.hpp")
            get_filename_component(_resolved_sdk_include "${VISE_SDK_ROOT}/include" ABSOLUTE)
        elseif(EXISTS "${VISE_SDK_ROOT}/vise.hpp" AND
               EXISTS "${VISE_SDK_ROOT}/vise_game.hpp")
            get_filename_component(_resolved_sdk_include "${VISE_SDK_ROOT}" ABSOLUTE)
        endif()
    else()
        get_filename_component(_repo_sdk_include "${CMAKE_CURRENT_SOURCE_DIR}/../../sdk/include" ABSOLUTE)
        if(EXISTS "${_repo_sdk_include}/vise.hpp" AND EXISTS "${_repo_sdk_include}/vise_game.hpp")
            set(_resolved_sdk_include "${_repo_sdk_include}")
        endif()
    endif()

    if(_resolved_sdk_include STREQUAL "")
        message(FATAL_ERROR
            "Could not locate VISE SDK headers (vise.hpp + vise_game.hpp). "
            "Pass -DCMAKE_PREFIX_PATH=<installed-sdk-prefix>, "
            "-DVISE_SDK_ROOT=<path/to/sdk>, or -DVISE_SDK_INCLUDE_DIR=<path/to/sdk/include>.")
    endif()

    add_library(vise_sdk_local INTERFACE)
    target_include_directories(vise_sdk_local INTERFACE "${_resolved_sdk_include}")
    target_compile_features(vise_sdk_local INTERFACE cxx_std_20)
    add_library(VISE::sdk ALIAS vise_sdk_local)
    add_library(vise::sdk_cpp ALIAS vise_sdk_local)
    set(_vise_sdk_target VISE::sdk)
endif()

# Pure C++20 header-only telemetry math & Leonida region classifier
add_library(telemetry_math INTERFACE)
target_include_directories(telemetry_math INTERFACE "${CMAKE_CURRENT_SOURCE_DIR}/include")
target_compile_features(telemetry_math INTERFACE cxx_std_20)

# Native VISE plugin (.asi on Windows, .so on Linux/macOS)
add_library(cpp_telemetry_hud MODULE src/telemetry_hud.cpp)
target_link_libraries(cpp_telemetry_hud PRIVATE ${_vise_sdk_target} telemetry_math)
target_compile_features(cpp_telemetry_hud PRIVATE cxx_std_20)

if(WIN32)
    set(_plugin_suffix ".asi")
else()
    set(_plugin_suffix ".so")
endif()

set_target_properties(cpp_telemetry_hud PROPERTIES
    CXX_EXTENSIONS OFF
    PREFIX ""
    SUFFIX "${_plugin_suffix}"
    LIBRARY_OUTPUT_DIRECTORY "${CMAKE_CURRENT_BINARY_DIR}/modules"
    RUNTIME_OUTPUT_DIRECTORY "${CMAKE_CURRENT_BINARY_DIR}/modules"
)

if(MSVC)
    target_compile_options(cpp_telemetry_hud PRIVATE /W4 /WX /permissive-)
else()
    target_compile_options(cpp_telemetry_hud PRIVATE -Wall -Wextra -Wpedantic -Werror)
endif()

if(VISE_TELEMETRY_HUD_BUILD_TESTS)
    include(CTest)
    add_executable(telemetry_math_tests tests/telemetry_math_tests.cpp)
    target_link_libraries(telemetry_math_tests PRIVATE telemetry_math)
    target_compile_features(telemetry_math_tests PRIVATE cxx_std_20)
    set_target_properties(telemetry_math_tests PROPERTIES CXX_EXTENSIONS OFF)

    if(MSVC)
        target_compile_options(telemetry_math_tests PRIVATE /W4 /WX /permissive-)
    else()
        target_compile_options(telemetry_math_tests PRIVATE -Wall -Wextra -Wpedantic -Werror)
    endif()

    add_test(NAME telemetry_math_tests COMMAND telemetry_math_tests)
endif()

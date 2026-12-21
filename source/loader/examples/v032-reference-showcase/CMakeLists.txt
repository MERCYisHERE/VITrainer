cmake_minimum_required(VERSION 3.24)
project(ViseV032ReferenceShowcase VERSION 0.3.2 LANGUAGES CXX)

option(VISE_SHOWCASE_BUILD_TESTS "Build standalone v0.3.2 reference showcase unit tests" ON)

set(VISE_SDK_INCLUDE_DIR "" CACHE PATH
    "Optional path to VISE sdk/include when building outside an installed VISE CMake package")

if(NOT TARGET vise::sdk_cpp)
    find_package(VISE 0.1 CONFIG QUIET)
endif()

if(NOT TARGET vise::sdk_cpp)
    if(VISE_SDK_INCLUDE_DIR STREQUAL "")
        get_filename_component(_repo_sdk_include "${CMAKE_CURRENT_SOURCE_DIR}/../../sdk/include" ABSOLUTE)
        if(EXISTS "${_repo_sdk_include}/vise.hpp" AND EXISTS "${_repo_sdk_include}/vise_game.hpp")
            set(VISE_SDK_INCLUDE_DIR "${_repo_sdk_include}")
        endif()
    endif()

    if(NOT EXISTS "${VISE_SDK_INCLUDE_DIR}/vise.hpp" OR NOT EXISTS "${VISE_SDK_INCLUDE_DIR}/vise_game.hpp")
        message(FATAL_ERROR
            "Could not locate VISE SDK headers (vise.hpp + vise_game.hpp). "
            "Pass -DCMAKE_PREFIX_PATH=<sdk-prefix> or -DVISE_SDK_INCLUDE_DIR=<path/to/sdk/include>.")
    endif()

    add_library(vise_showcase_sdk_local INTERFACE)
    target_include_directories(vise_showcase_sdk_local INTERFACE "${VISE_SDK_INCLUDE_DIR}")
    target_compile_features(vise_showcase_sdk_local INTERFACE cxx_std_20)
    add_library(vise::sdk_cpp ALIAS vise_showcase_sdk_local)
endif()

add_library(v032_showcase_state INTERFACE)
target_include_directories(v032_showcase_state INTERFACE "${CMAKE_CURRENT_SOURCE_DIR}/include")
target_compile_features(v032_showcase_state INTERFACE cxx_std_20)

add_library(v032_reference_showcase MODULE src/reference_showcase.cpp)
target_link_libraries(v032_reference_showcase PRIVATE vise::sdk_cpp v032_showcase_state)
target_compile_features(v032_reference_showcase PRIVATE cxx_std_20)

if(WIN32)
    set(_plugin_suffix ".asi")
else()
    set(_plugin_suffix ".so")
endif()

set_target_properties(v032_reference_showcase PROPERTIES
    CXX_EXTENSIONS OFF
    PREFIX ""
    SUFFIX "${_plugin_suffix}"
    LIBRARY_OUTPUT_DIRECTORY "${CMAKE_CURRENT_BINARY_DIR}/modules"
    RUNTIME_OUTPUT_DIRECTORY "${CMAKE_CURRENT_BINARY_DIR}/modules"
)

if(MSVC)
    target_compile_options(v032_reference_showcase PRIVATE /W4 /WX /permissive-)
else()
    target_compile_options(v032_reference_showcase PRIVATE -Wall -Wextra -Wpedantic -Werror)
endif()

if(VISE_SHOWCASE_BUILD_TESTS)
    include(CTest)
    add_executable(showcase_state_tests tests/showcase_state_tests.cpp)
    target_link_libraries(showcase_state_tests PRIVATE v032_showcase_state)
    target_compile_features(showcase_state_tests PRIVATE cxx_std_20)
    set_target_properties(showcase_state_tests PROPERTIES CXX_EXTENSIONS OFF)

    if(MSVC)
        target_compile_options(showcase_state_tests PRIVATE /W4 /WX /permissive-)
    else()
        target_compile_options(showcase_state_tests PRIVATE -Wall -Wextra -Wpedantic -Werror)
    endif()

    add_test(NAME showcase_state_tests COMMAND showcase_state_tests)
endif()

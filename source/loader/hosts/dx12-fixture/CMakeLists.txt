file(GENERATE OUTPUT "${CMAKE_CURRENT_BINARY_DIR}/$<CONFIG>/dx12_fixture_config.hpp" CONTENT [=[
#pragma once
constexpr auto default_ui_fixture = u8R"vise($<TARGET_FILE:vise_ui_fixture>)vise";
]=])

add_executable(vise_dx12_fixture main.cpp)
target_include_directories(vise_dx12_fixture PRIVATE "${CMAKE_CURRENT_BINARY_DIR}/$<CONFIG>")
target_link_libraries(vise_dx12_fixture PRIVATE vise::dx12_overlay user32)
add_dependencies(vise_dx12_fixture vise_ui_fixture)
if(COMMAND vise_offline_warnings)
    vise_offline_warnings(vise_dx12_fixture)
elseif(MSVC)
    target_compile_options(vise_dx12_fixture PRIVATE /W4 /permissive- /utf-8)
else()
    target_compile_options(vise_dx12_fixture PRIVATE -Wall -Wextra -Wpedantic)
endif()

if(BUILD_TESTING)
    add_test(NAME vise.offline.dx12_fixture COMMAND vise_dx12_fixture --headless)
    set_tests_properties(vise.offline.dx12_fixture PROPERTIES TIMEOUT 30)
endif()

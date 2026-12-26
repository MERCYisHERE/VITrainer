set(sample "${CMAKE_CURRENT_SOURCE_DIR}/tick.luau")
set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS "${sample}")
file(READ "${sample}" sample_source)
configure_file(tick_source.hpp.in tick_source.hpp @ONLY)

add_executable(vise_offline_luau luau_smoke.cpp)
set(fixture_header [=[
#pragma once
constexpr auto luau_fixture = u8R"vise($<TARGET_FILE:vise_luau_plugin>)vise";
constexpr auto luau_watch_base = u8R"vise(@CMAKE_CURRENT_BINARY_DIR@/$<CONFIG>)vise";
constexpr auto luau_trainer_script = u8R"vise(@PROJECT_SOURCE_DIR@/scripts/examples/vise_trainer.luau)vise";
]=])
string(CONFIGURE "${fixture_header}" fixture_header @ONLY)
file(GENERATE OUTPUT "${CMAKE_CURRENT_BINARY_DIR}/$<CONFIG>/luau_fixture.hpp" CONTENT "${fixture_header}")
target_include_directories(vise_offline_luau PRIVATE
    "${CMAKE_CURRENT_BINARY_DIR}" "${CMAKE_CURRENT_BINARY_DIR}/$<CONFIG>")
target_link_libraries(vise_offline_luau PRIVATE vise::offline_core vise_luau_host_api ${CMAKE_DL_LIBS})
if(NOT WIN32)
    find_package(Threads REQUIRED)
    target_link_libraries(vise_offline_luau PRIVATE Threads::Threads)
endif()
add_dependencies(vise_offline_luau vise_luau_plugin)
vise_offline_warnings(vise_offline_luau)
if(MSVC)
    # Host keeps Core on the stack. 128 script slots plus the fiber pool
    # overflow the default 1 MiB stack once a Luau script is ticking.
    target_link_options(vise_offline_luau PRIVATE "/STACK:8388608")
endif()

foreach(scenario IN ITEMS reload scheduling limits memory watch lifecycle watch_undo wait_errors natives)
    add_test(NAME vise.offline.luau_${scenario} COMMAND vise_offline_luau ${scenario})
    set_tests_properties(vise.offline.luau_${scenario} PROPERTIES TIMEOUT 15)
endforeach()

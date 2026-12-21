add_subdirectory(test-host)
if(WIN32 AND TARGET vise_ui_fixture)
    add_subdirectory(dx12-fixture)
endif()

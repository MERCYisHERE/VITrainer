if(NOT DEFINED HOST_EXE OR NOT DEFINED PLUGIN_PATH OR NOT DEFINED EXPECTED_REGEX)
    message(FATAL_ERROR "HOST_EXE, PLUGIN_PATH, and EXPECTED_REGEX are required")
endif()

execute_process(
    COMMAND "${HOST_EXE}" "${PLUGIN_PATH}"
    RESULT_VARIABLE exit_code
    OUTPUT_VARIABLE stdout_output
    ERROR_VARIABLE stderr_output
)

if(NOT exit_code MATCHES "^[1-9][0-9]*$")
    message(FATAL_ERROR
        "Expected non-zero exit code from ${HOST_EXE} for ${PLUGIN_PATH}, got: ${exit_code}\n"
        "stdout:\n${stdout_output}\n"
        "stderr:\n${stderr_output}")
endif()

if(NOT stderr_output MATCHES "${EXPECTED_REGEX}")
    message(FATAL_ERROR
        "stderr from ${HOST_EXE} did not match expected regex: ${EXPECTED_REGEX}\n"
        "exit code: ${exit_code}\n"
        "stdout:\n${stdout_output}\n"
        "stderr:\n${stderr_output}")
endif()

string(STRIP "${stderr_output}" trimmed_stderr)
message(STATUS "Verified diagnostic (exit ${exit_code}): ${trimmed_stderr}")

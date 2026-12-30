# Attach a VS_VERSION_INFO resource to a shipping Windows DLL or .asi.
# No-op off Windows. Call this after OUTPUT_NAME, PREFIX, and SUFFIX are set
# on the target so OriginalFilename matches the file that actually ships.

# One dotted component, clamped to an unsigned 16-bit FILEVERSION field.
# Leading zeros are stripped so values such as 08 are decimal, which rc.exe
# accepts (a leading zero would otherwise be an octal token).
function(_vise_version_u16 out_var raw)
    set(_n 0)
    if(raw MATCHES "^[0-9]+$")
        string(REGEX REPLACE "^0+" "" _stripped "${raw}")
        if(_stripped STREQUAL "")
            set(_stripped 0)
        endif()
        string(LENGTH "${_stripped}" _len)
        if(_len GREATER 5)
            set(_n 65535)
        else()
            math(EXPR _n "${_stripped}")
            if(_n GREATER 65535)
                set(_n 65535)
            endif()
        endif()
    endif()
    set("${out_var}" "${_n}" PARENT_SCOPE)
endfunction()

# "0.9.5" -> 0,9,5,0
# "0.9.5.1" -> 0,9,5,1
# "0.9.5-rc1" / "0.9.5-dev" -> 0,9,5,0
# A token with no leading dotted numbers -> 0,0,0,0, which still compiles.
function(_vise_version_csv out_var version_text)
    set(_maj 0)
    set(_min 0)
    set(_pat 0)
    set(_bld 0)
    if(version_text MATCHES "^([0-9]+)\\.([0-9]+)(\\.([0-9]+))?(\\.([0-9]+))?")
        # Nested helpers run their own MATCHES and would wipe CMAKE_MATCH_*.
        set(_raw1 "${CMAKE_MATCH_1}")
        set(_raw2 "${CMAKE_MATCH_2}")
        set(_raw4 "${CMAKE_MATCH_4}")
        set(_raw6 "${CMAKE_MATCH_6}")
        _vise_version_u16(_maj "${_raw1}")
        _vise_version_u16(_min "${_raw2}")
        if(NOT "${_raw4}" STREQUAL "")
            _vise_version_u16(_pat "${_raw4}")
        endif()
        if(NOT "${_raw6}" STREQUAL "")
            _vise_version_u16(_bld "${_raw6}")
        endif()
    endif()
    set("${out_var}" "${_maj},${_min},${_pat},${_bld}" PARENT_SCOPE)
endfunction()

function(_vise_rc_escape out_var text)
    string(REPLACE "\\" "\\\\" _escaped "${text}")
    string(REPLACE "\"" "\\\"" _escaped "${_escaped}")
    set("${out_var}" "${_escaped}" PARENT_SCOPE)
endfunction()

# vise_attach_win32_version(<target> DESCRIPTION <text>)
function(vise_attach_win32_version TARGET)
    if(NOT WIN32)
        return()
    endif()
    if(NOT TARGET "${TARGET}")
        message(FATAL_ERROR "vise_attach_win32_version: no such target '${TARGET}'")
    endif()

    cmake_parse_arguments(PARSE_ARGV 1 _VV "" "DESCRIPTION" "")
    if(NOT _VV_DESCRIPTION)
        message(FATAL_ERROR "vise_attach_win32_version(${TARGET}): DESCRIPTION is required")
    endif()
    if(_VV_UNPARSED_ARGUMENTS)
        message(FATAL_ERROR
            "vise_attach_win32_version(${TARGET}): unexpected arguments '${_VV_UNPARSED_ARGUMENTS}'")
    endif()

    _vise_version_csv(_csv "${VISE_RELEASE_VERSION}")
    set(VISE_FILEVERSION_CSV "${_csv}")
    _vise_rc_escape(VISE_VERSION_STRING "${VISE_RELEASE_VERSION}")
    _vise_rc_escape(VISE_FILE_DESCRIPTION "${_VV_DESCRIPTION}")

    get_target_property(_out_name "${TARGET}" OUTPUT_NAME)
    if(NOT _out_name OR _out_name STREQUAL "NOTFOUND")
        set(_out_name "${TARGET}")
    endif()
    get_target_property(_prefix "${TARGET}" PREFIX)
    if(_prefix STREQUAL "NOTFOUND")
        set(_prefix "")
    endif()
    get_target_property(_suffix "${TARGET}" SUFFIX)
    if(NOT _suffix OR _suffix STREQUAL "NOTFOUND")
        set(_suffix ".dll")
    endif()
    set(VISE_INTERNAL_NAME "${_out_name}")
    set(VISE_ORIGINAL_FILENAME "${_prefix}${_out_name}${_suffix}")
    _vise_rc_escape(VISE_INTERNAL_NAME "${VISE_INTERNAL_NAME}")
    _vise_rc_escape(VISE_ORIGINAL_FILENAME "${VISE_ORIGINAL_FILENAME}")

    set(_rc_out "${CMAKE_CURRENT_BINARY_DIR}/${TARGET}_version.rc")
    configure_file(
        "${PROJECT_SOURCE_DIR}/cmake/vise_version_info.rc.in"
        "${_rc_out}"
        @ONLY
    )

    # Compile the .rc directly to a .res and pass it to the linker so Visual Studio
    # MSBuild never silently drops a .res-only OBJECT library from the link line, and
    # C++ flags (/utf-8, /W4, /permissive-) are never handed to rc.exe.
    if(MSVC)
        set(_res_out "${CMAKE_CURRENT_BINARY_DIR}/${TARGET}_version.res")
        add_custom_command(
            OUTPUT "${_res_out}"
            COMMAND "${CMAKE_RC_COMPILER}" /nologo /fo "${_res_out}" "${_rc_out}"
            DEPENDS "${_rc_out}"
            COMMENT "Compiling Win32 version resource for ${TARGET}"
            VERBATIM
        )
        add_custom_target("vise_win32_ver_${TARGET}" DEPENDS "${_res_out}")
        add_dependencies("${TARGET}" "vise_win32_ver_${TARGET}")
        target_link_options("${TARGET}" PRIVATE "${_res_out}")
    else()
        set(_rc_target "vise_win32_ver_${TARGET}")
        add_library("${_rc_target}" OBJECT "${_rc_out}")
        set_target_properties("${_rc_target}" PROPERTIES LINKER_LANGUAGE CXX)
        target_link_libraries("${TARGET}" PRIVATE "${_rc_target}")
    endif()

    # Shipping PE hygiene for all Windows DLLs / .asi plugins (#480, #426):
    # - /RELEASE computes a valid non-zero PE OptionalHeader CheckSum
    # - /DYNAMICBASE /HIGHENTROPYVA /NXCOMPAT make ASLR + DEP flags explicit
    # - /DEBUG writes an RSDS CodeView record; /PDBALTPATH:%_PDB% keeps only
    #   the PDB file name (no build-machine path)
    # - /OPT:REF /OPT:ICF stay on, because /DEBUG used to turn /OPT:REF off
    # Intentionally omit /guard:cf and /CETCOMPAT because plugins invoke
    # dynamically resolved game RVAs and runtime hook trampolines.
    if(MSVC)
        # Literal file name, not %_PDB%. CMake turns each '%' into '%%' in a
        # vcxproj, and link.exe then stores the percent signs in the CodeView
        # record. OUTPUT_NAME.pdb is the same string %_PDB% would expand to.
        target_link_options("${TARGET}" PRIVATE
            /DYNAMICBASE
            /HIGHENTROPYVA
            /NXCOMPAT
            /RELEASE
            $<$<CONFIG:Release,RelWithDebInfo,MinSizeRel>:/DEBUG>
            $<$<CONFIG:Release,RelWithDebInfo,MinSizeRel>:/OPT:REF>
            $<$<CONFIG:Release,RelWithDebInfo,MinSizeRel>:/OPT:ICF>
            $<$<CONFIG:Release,RelWithDebInfo,MinSizeRel>:/INCREMENTAL:NO>
            "/PDBALTPATH:${_out_name}.pdb"
        )
    endif()
endfunction()

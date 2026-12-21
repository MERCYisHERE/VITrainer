@echo off
setlocal EnableExtensions
set "BUNDLE=%~dp0"
set "SRC=%BUNDLE%source"
set "LOG=%BUNDLE%build-log.txt"
set "LOADER=%SRC%\loader"
set "BUILD=%LOADER%\build"

where.exe cargo >nul 2>&1 || (echo Install Rust MSVC first. & exit /b 1)
set "CMAKE=cmake"
where.exe cmake >nul 2>&1 || call :find_cmake
if not defined CMAKE (echo Install Visual Studio 2022 C++ tools and CMake. & exit /b 1)
echo Building VITrainer > "%LOG%"

call :build_rust "%SRC%\mods\examples\trainer" || goto fail
call :build_rust "%SRC%\mods\vitrainer-bbc" || goto fail
call :build_rust "%SRC%\mods\native-first-person" || goto fail
call :build_rust "%SRC%\mods\car-wardrobe" || goto fail
call :build_rust "%SRC%\mods\body-preset-installer" || goto fail
pushd "%SRC%" || goto fail
cargo build --release --locked --target x86_64-pc-windows-msvc -p zrox-inject --bin VITrainer-Showroom >> "%LOG%" 2>&1
set "RESULT=%ERRORLEVEL%"
popd
if not "%RESULT%"=="0" goto fail

"%CMAKE%" -S "%LOADER%" -B "%BUILD%" -G "Visual Studio 17 2022" -A x64 -DVISE_BUILD_ADAPTERS=ON -DVISE_BUILD_PLUGINS=ON -DVISE_BUILD_MENU_PLUGIN=OFF -DVISE_BUILD_LUAU_PLUGIN=ON >> "%LOG%" 2>&1 || goto fail
"%CMAKE%" --build "%BUILD%" --config Release --parallel --target vise_core_dll vise_adapter_xinput1_4 vitrainer_adapter_native_mod vise_compat_vicehook vise_luau_plugin vise_mnk_asi vise_vfs_asi vise_textures_asi >> "%LOG%" 2>&1 || goto fail
"%CMAKE%" -S "%SRC%\mods\manual-transmission" -B "%SRC%\mods\manual-transmission\build" -G "Visual Studio 17 2022" -A x64 -DMT_BUILD_TESTS=OFF -DMT_VISE_SDK_DIR="%LOADER%\sdk\include" >> "%LOG%" 2>&1 || goto fail
"%CMAKE%" --build "%SRC%\mods\manual-transmission\build" --config Release --parallel --target ManualTransmission >> "%LOG%" 2>&1 || goto fail
powershell.exe -NoProfile -File "%SRC%\Update-BundlePayload.ps1" -Bundle "%BUNDLE%." -BuildPath "%BUILD%" >> "%LOG%" 2>&1 || goto fail

echo VITrainer bundle rebuilt.
exit /b 0

:build_rust
pushd "%~1" || exit /b 1
cargo build --release --locked >> "%LOG%" 2>&1
set "RESULT=%ERRORLEVEL%"
popd
exit /b %RESULT%

:find_cmake
set "CMAKE="
set "VSWHERE=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
if not exist "%VSWHERE%" exit /b 0
for /f "usebackq delims=" %%I in (`"%VSWHERE%" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do (
    if exist "%%I\Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin\cmake.exe" set "CMAKE=%%I\Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin\cmake.exe"
)
exit /b 0

:fail
echo Build failed. See "%LOG%".
exit /b 1

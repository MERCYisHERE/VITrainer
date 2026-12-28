#pragma once

#include "pool_file_view.hpp"

#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <Windows.h>

#include <string>

// For runners that put file code of their own in place of the title's DirectStorage
// calls: they read the .ttpf pools with CreateFileW and ReadFile, so there is no
// factory or queue to hook. The runner module's imports of those two and of
// CloseHandle are led through here instead. Every other module keeps its own.
namespace vise_textures::runner_files {

// What to show in place of the file at `path`, which the runner has just opened for
// reading, or nullptr for the file itself. Called on the runner's threads for .ttpf
// files only; may wait. The view must stay until idle() says that nobody has it.
using ViewOf = const PoolFileView* (*)(const wchar_t* path) noexcept;
// One line for the log. Called on the runner's threads.
using Log = void (*)(const char* line) noexcept;

// The loaded module of a runner known to read the pools itself, or nullptr.
[[nodiscard]] HMODULE find_runner() noexcept;

// Returns an empty string once the imports are replaced, or why none was.
[[nodiscard]] std::string install(HMODULE runner, ViewOf view_of, Log log);

// Gives the runner its imports back, and waits briefly for threads inside.
void remove() noexcept;

// Whether the imports are back and no thread of the runner is in here, so that no view
// is in use any more. A thread that is still reading makes this false.
[[nodiscard]] bool idle() noexcept;

}  // namespace vise_textures::runner_files

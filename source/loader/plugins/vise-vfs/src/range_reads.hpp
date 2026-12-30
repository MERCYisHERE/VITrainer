#pragma once

#include "byte_ranges.hpp"

#include <cstdint>
#include <memory>
#include <string>

// Serves byte-range overrides (byte_ranges.hpp) to the title's reads of a file, on
// the two paths GTA VI 1.0.2.1 reads title files with:
//
// - DirectStorage: the factory's OpenFile (slot 4) and CreateQueue (slot 10) and the
//   queue's Enqueue (slot 3), as vise-textures hooks them. A request that reads
//   bytes of a ranged file is answered from memory: the stock window, read by
//   vise-vfs, with the ranges copied over it.
// - Win32 files (fiDeviceLocal and runners that read files themselves): the
//   CreateFileW, ReadFile and CloseHandle imports of the title image (and of
//   hustler_game.dll / tequila_native.dll when loaded). A read of a ranged file
//   gets the ranges copied over the stock bytes before the call returns.
//
// Never writes to a file. Win64 only; elsewhere every call reports unsupported.
namespace vise_vfs::range_reads {

using LogFn = void (*)(const char* line, void* user) noexcept;

// Ranges every read after this call is served from. Null or empty serves nothing.
void set_ranges(std::shared_ptr<const byte_ranges::Snapshot> snapshot) noexcept;

void set_log(LogFn log, void* user) noexcept;

// Empty when the hooks are in (or were already), otherwise why not.
[[nodiscard]] std::string install_file_hooks(std::uintptr_t title_base);
[[nodiscard]] std::string install_ds_hooks(std::uintptr_t title_base);

[[nodiscard]] bool file_hooks_installed() noexcept;
[[nodiscard]] bool ds_hooks_installed() noexcept;

// Gives back every slot that still leads here and waits briefly for calls inside.
// False when a call was still inside after the wait. Buffers handed to DirectStorage
// are kept for the process lifetime: the queue may still read them.
[[nodiscard]] bool remove() noexcept;

struct Stats {
    std::uint64_t file_reads = 0u;  // Win32 reads that got range bytes
    std::uint64_t ds_reads = 0u;    // DirectStorage requests answered from memory
    std::uint64_t ds_bytes = 0u;    // bytes kept for those answers
};
[[nodiscard]] Stats stats() noexcept;

}  // namespace vise_vfs::range_reads

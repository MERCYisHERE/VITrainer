#pragma once

#include <cstdint>
#include <cstring>
#include <span>
#include <string>

namespace vise_vfs {

// Tequila 0.8.2 Native plants a 5-byte `E9 rel32` over RegisterStreamingFile
// and either a CC byte or the original sixth byte. Bytes [6, 16) stay stock.
// The signed displacement is relative to the instruction after the `E9`.
inline bool tequila_register_e9(std::span<const std::uint8_t> observed,
                                std::span<const std::uint8_t> expected,
                                std::int32_t& displacement) noexcept {
    if (observed.size() < 16u || expected.size() < 16u || observed[0] != 0xE9u)
        return false;
    if (observed[5] != 0xCCu && observed[5] != expected[5])
        return false;
    if (std::memcmp(observed.data() + 6, expected.data() + 6, 10u) != 0)
        return false;
    std::memcpy(&displacement, observed.data() + 1, sizeof(displacement));
    return true;
}

// Destination of that `E9`, or 0 when it falls inside the stolen 6 bytes.
inline std::uintptr_t tequila_register_e9_target(std::uintptr_t site,
                                                std::int32_t displacement) noexcept {
    constexpr std::uintptr_t user_max = 0x00007FFFFFFFFFFFull;
    if (site > user_max - 6u)
        return 0u;
    const auto sum = static_cast<std::int64_t>(site + 5u) + static_cast<std::int64_t>(displacement);
    if (sum <= 0 || static_cast<std::uint64_t>(sum) > user_max)
        return 0u;
    const auto dest = static_cast<std::uintptr_t>(sum);
    if (dest >= site && dest < site + 6u)
        return 0u;
    return dest;
}

inline std::string stream_prologue_mismatch(std::span<const std::uint8_t> observed) {
    std::string message = "strPackfileManager::RegisterStreamingFile prologue mismatch at RVA 0x0258E220; observed=";
    if (observed.empty()) return message + "unreadable";
    constexpr char hex[] = "0123456789ABCDEF";
    for (const auto byte : observed) {
        if (message.back() != '=') message += ' ';
        message += hex[byte >> 4u];
        message += hex[byte & 0xFu];
    }
    return message;
}
}

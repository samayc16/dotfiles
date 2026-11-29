// Helpers for a DPI-C boundary: an RAII scope guard, X/Z checks for 4-state values, and an
// open-array walk in SystemVerilog order.
#pragma once
#include <cstdint>
#include <expected>
#include <format>
#include <string>
#include <svdpi.h>

namespace vtb::dpi {

// Sets the DPI scope for as long as it lives, then restores the previous one.
class ScopeGuard {
public:
    explicit ScopeGuard(svScope s) : prev_{svSetScope(s)} {}
    ~ScopeGuard() { svSetScope(prev_); }
    ScopeGuard(const ScopeGuard&) = delete;
    ScopeGuard& operator=(const ScopeGuard&) = delete;

private:
    svScope prev_;
};

// A 4-state value is known when no bval bit is set below `width` (1..32).
inline std::expected<std::uint32_t, std::string> known(const svLogicVecVal* v, int width) {
    const std::uint32_t mask = width >= 32 ? ~0u : (1u << width) - 1;
    if (const std::uint32_t xz = v->bval & mask) return std::unexpected(std::format("X/Z in bits {:#x}", xz));
    return v->aval & mask;
}

inline std::expected<bool, std::string> known(svLogic v) {
    if (v == sv_0 || v == sv_1) return v == sv_1;
    return std::unexpected(std::string{v == sv_z ? "Z" : "X"});
}

// Calls f(word) for each element of a 1-D open array of bit [31:0], in SV order: from the
// declared left index to the right one, whichever way the range runs.
template <class F>
void for_each_word(const svOpenArrayHandle h, F&& f) {
    if (svSize(h, 1) <= 0) return;
    const int left = svLeft(h, 1), right = svRight(h, 1), step = left <= right ? 1 : -1;
    for (int i = left; i != right + step; i += step)
        f(*static_cast<const svBitVecVal*>(svGetArrElemPtr1(h, i)));
}

}  // namespace vtb::dpi

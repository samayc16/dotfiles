// Stage 5: helpers for a DPI-C boundary. Replace every TODO; the stage README has the rules.
#pragma once
#include <cstdint>
#include <expected>
#include <format>
#include <string>
#include <svdpi.h>

namespace vtb::dpi {

// TODO: set the scope in the constructor (svSetScope returns the previous one) and restore
// the previous scope in the destructor. Not copyable.
class ScopeGuard {
public:
    explicit ScopeGuard(svScope s) : prev_{s} {}
    ~ScopeGuard() { (void)prev_; }

private:
    svScope prev_;
};

// TODO: the value of the low `width` bits (1..32), or an error naming the X/Z bits,
// "X/Z in bits 0x8", when any bval bit below `width` is set.
inline std::expected<std::uint32_t, std::string> known(const svLogicVecVal* v, int width) {
    (void)width;
    return v->aval;
}

// TODO: sv_0 and sv_1 give false and true; sv_z and sv_x fail with "Z" and "X".
inline std::expected<bool, std::string> known(svLogic v) { return v != sv_0; }

// TODO: call f(word) for each element of a 1-D open array of bit [31:0], in SV order: from
// svLeft to svRight, whichever way the range runs.
template <class F>
void for_each_word(const svOpenArrayHandle h, F&& f) {
    (void)h, (void)f;
}

}  // namespace vtb::dpi

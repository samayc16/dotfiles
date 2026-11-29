// Stage 5: the helpers in vtb/dpi.hpp, without a SystemVerilog testbench. svSetScope only
// stores its argument, so fake scopes are enough to test ScopeGuard.
#include <cstdint>
#include <string>
#include <svdpi.h>
#include <vtb/dpi.hpp>
#include "check.hpp"

namespace {
svScope fake(std::uintptr_t n) { return reinterpret_cast<svScope>(n); }
// Reads the current scope without changing it: svSetScope returns the previous one.
svScope current() {
    const svScope s = svSetScope(nullptr);
    svSetScope(s);
    return s;
}
}  // namespace

int main() {
    const svLogicVecVal clean{0xa5, 0}, x_bit3{0xa5, 0x8}, high_x{0x1a5, 0x100};
    const auto a = vtb::dpi::known(&clean, 8);
    CHECK(a && *a == 0xa5u, "no X: the value");
    const auto b = vtb::dpi::known(&x_bit3, 8);
    CHECK(!b, "bval bit 3 set: X/Z");
    if (!b) CHECK(b.error().find("0x8") != std::string::npos, "the error names the bits: " + b.error());
    const auto c = vtb::dpi::known(&high_x, 8);
    CHECK(c && *c == 0xa5u, "bits at or above width are ignored, in aval and bval");
    const svLogicVecVal all{0xdeadbeef, 0};
    const auto d = vtb::dpi::known(&all, 32);
    CHECK(d && *d == 0xdeadbeefu, "width 32 keeps every bit");
    const svLogicVecVal x31{0, 0x80000000u};
    CHECK(!vtb::dpi::known(&x31, 32), "width 32 sees bit 31");

    CHECK(vtb::dpi::known(svLogic{sv_0}) == false, "sv_0 is false");
    CHECK(vtb::dpi::known(svLogic{sv_1}) == true, "sv_1 is true");
    const auto z = vtb::dpi::known(svLogic{sv_z}), x = vtb::dpi::known(svLogic{sv_x});
    CHECK(!z && z.error() == "Z", "sv_z fails with \"Z\"");
    CHECK(!x && x.error() == "X", "sv_x fails with \"X\"");

    svSetScope(fake(0x1000));
    {
        vtb::dpi::ScopeGuard outer{fake(0x2000)};
        CHECK(current() == fake(0x2000), "the guard sets its scope");
        {
            vtb::dpi::ScopeGuard inner{fake(0x3000)};
            CHECK(current() == fake(0x3000), "a nested guard sets its own");
        }
        CHECK(current() == fake(0x2000), "leaving the inner guard restores the outer scope");
    }
    CHECK(current() == fake(0x1000), "leaving the outer guard restores the original scope");
    svSetScope(nullptr);
    return check_finish();
}

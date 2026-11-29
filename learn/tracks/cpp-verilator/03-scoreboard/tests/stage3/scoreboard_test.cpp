// Stage 3: vtb::Scoreboard on toy model and DUT types (no Verilator).
#include <cstdint>
#include <format>
#include <string>
#include <string_view>
#include <vtb/scoreboard.hpp>
#include "check.hpp"

namespace toy {
struct Val {
    int v;
    bool operator==(const Val&) const = default;
};
struct Model {
    int v = 0;
};
struct Dut {
    int v = 0;
};
Val observe(const Model& m) { return {m.v}; }
Val observe(const Dut& d) { return {d.v}; }

struct Other {};  // observes to a differently shaped snapshot
struct OtherVal {
    long a, b;
    bool operator==(const OtherVal&) const = default;
};
OtherVal observe(const Other&) { return {1, 2}; }

struct Plain {};  // observes to something that cannot be printed
struct NoFormat {
    int v;
    bool operator==(const NoFormat&) const = default;
};
NoFormat observe(const Plain&) { return {0}; }
}  // namespace toy

template <>
struct std::formatter<toy::Val> {
    constexpr auto parse(std::format_parse_context& c) { return c.begin(); }
    auto format(const toy::Val& x, auto& ctx) const { return std::format_to(ctx.out(), "v={}", x.v); }
};
template <>
struct std::formatter<toy::OtherVal> {
    constexpr auto parse(std::format_parse_context& c) { return c.begin(); }
    auto format(const toy::OtherVal& x, auto& ctx) const {
        return std::format_to(ctx.out(), "{}/{}", x.a, x.b);
    }
};

template <class M, class D>
concept CanScore = requires(const M& m, const D& d) { vtb::Scoreboard<M, D>{m, d}; };

namespace {

int unit() {
    toy::Model model;
    toy::Dut dut;
    {
        vtb::Scoreboard idle{model, dut};
        CHECK(!idle.passed(), "a scoreboard that checked nothing must not pass");
        CHECK_EQ(idle.report(), std::string{"scoreboard: 0 checks, 0 mismatches\n"});
    }
    vtb::Scoreboard sb{model, dut, 2};
    model.v = dut.v = 4;
    CHECK(sb.check(1), "equal snapshots: check() returns true");
    CHECK(sb.passed(), "one good check passes");
    for (int c = 2; c <= 6; ++c) {
        dut.v = 10 + c;
        CHECK(!sb.check(static_cast<std::uint64_t>(c)), std::format("cycle {} differs", c));
    }
    CHECK_EQ(sb.checks(), std::uint64_t{6});
    CHECK_EQ(sb.mismatches(), std::uint64_t{5});
    CHECK(!sb.passed(), "mismatches fail the scoreboard");
    CHECK_EQ(sb.first_mismatches().size(), std::size_t{2});
    if (sb.first_mismatches().size() == 2) {
        CHECK_EQ(sb.first_mismatches()[0].cycle, std::uint64_t{2});
        CHECK(sb.first_mismatches()[0].expected == toy::Val{4}, "expected is the model's");
        CHECK(sb.first_mismatches()[0].actual == toy::Val{12}, "actual is the DUT's");
    }
    const std::string want =
        "scoreboard: 6 checks, 5 mismatches\n"
        "  cycle 2: expected v=4\n"
        "             actual v=12\n"
        "  cycle 3: expected v=4\n"
        "             actual v=13\n";
    CHECK_EQ(sb.report(), want);
    model.v = 1000;
    dut.v = 1001;
    vtb::Scoreboard wide{model, dut};
    (void)wide.check(12345);
    CHECK_EQ(wide.report(), std::string{"scoreboard: 1 checks, 1 mismatches\n"
                                        "  cycle 12345: expected v=1000\n"
                                        "                 actual v=1001\n"});
    return check_finish();
}

int concepts() {
    CHECK(vtb::Snapshot<toy::Val>, "== and a formatter: a Snapshot");
    CHECK(!vtb::Snapshot<toy::NoFormat>, "no std::formatter: not a Snapshot");
    CHECK(!vtb::Snapshot<int*>, "int* can't be formatted: not a Snapshot");
    CHECK(vtb::Observable<toy::Model> && vtb::Observable<toy::Dut>, "found by ADL in toy");
    CHECK(!vtb::Observable<int>, "int has no observe()");
    CHECK(!vtb::Observable<toy::Plain>, "observe() must return a Snapshot");
    CHECK((CanScore<toy::Model, toy::Dut>), "same snapshot type on both sides");
    CHECK(!(CanScore<toy::Model, toy::Other>), "different snapshot types must not compile");
    return check_finish();
}

}  // namespace

int main(int argc, char** argv) {
    const std::string_view which = argc > 1 ? argv[1] : "";
    if (which == "unit") return unit();
    if (which == "concepts") return concepts();
    return 2;
}

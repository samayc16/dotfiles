// Stage 4: Rng, randomize_with and the Generator concept (no Verilator).
#include <cstdint>
#include <format>
#include <limits>
#include <stdexcept>
#include <string>
#include <string_view>
#include <vtb/random.hpp>
#include "check.hpp"
#include "fifo_stimulus.hpp"

namespace {

int rng() {
    vtb::Rng r{7};
    CHECK_EQ(r.seed(), std::uint64_t{7});
    std::string first;
    for (int i = 0; i < 8; ++i) first += std::format("{} ", r.uniform(0, 99));
    CHECK_EQ(first, std::string{"15 50 78 46 21 28 9 18 "});

    vtb::Rng s{1};
    bool lo = false, hi = false, inside = true;
    for (int i = 0; i < 1'000'000; ++i) {
        const auto v = s.uniform(3, 9);
        inside = inside && v >= 3 && v <= 9;
        lo = lo || v == 3;
        hi = hi || v == 9;
    }
    CHECK(inside, "uniform(3, 9) left [3, 9]");
    CHECK(lo && hi, "uniform(3, 9) must reach both ends");

    vtb::Rng a{5}, b{5};
    bool same = true;
    for (int i = 0; i < 100; ++i)
        same = same && a.uniform(0, std::numeric_limits<std::uint64_t>::max()) == b.bits();
    CHECK(same, "the full range must return bits() unchanged (hi - lo + 1 wraps to 0)");

    bool threw = false;
    try {
        (void)vtb::Rng{1}.uniform(5, 4);
    } catch (const std::invalid_argument&) {
        threw = true;
    }
    CHECK(threw, "uniform(5, 4) must throw std::invalid_argument");

    vtb::Rng p{3};
    bool never = true, always = true;
    for (int i = 0; i < 1000; ++i) {
        never = never && !p.percent(0);
        always = always && p.percent(100);
    }
    CHECK(never, "percent(0) must never be true");
    CHECK(always, "percent(100) must always be true");
    return check_finish();
}

int randomize() {
    vtb::Rng r{11};
    int draws = 0;
    auto draw = [&](vtb::Rng& g) {
        ++draws;
        return static_cast<int>(g.uniform(0, 99));
    };
    bool all_ok = true;
    for (int i = 0; i < 1000; ++i) {
        auto v = vtb::randomize_with<int>(r, draw, [](const int& x) { return x % 2 == 0; },
                                          [](const int& x) { return x > 50; });
        all_ok = all_ok && v && *v % 2 == 0 && *v > 50;
    }
    CHECK(all_ok, "every result must satisfy every constraint");

    draws = 0;
    auto none = vtb::randomize_with<int>(r, draw, [](const int& x) { return x < 0; });
    CHECK(!none, "contradictory constraints must return an error");
    if (!none) CHECK_EQ(none.error(), std::string{"no solution in 1000 draws"});
    CHECK_EQ(draws, vtb::max_draws);

    draws = 0;
    auto any = vtb::randomize_with<int>(r, draw);
    CHECK(any.has_value(), "no constraints: the first draw");
    CHECK_EQ(draws, 1);
    return check_finish();
}

struct BadGen {  // next() returns int, not value_type
    using value_type = FifoIn;
    int next(vtb::Rng&) { return 0; }
};

int generator() {
    CHECK(vtb::Generator<Mix>, "Mix is a Generator");
    CHECK(!vtb::Generator<BadGen>, "next() must return value_type");
    CHECK(!vtb::Generator<int>, "int is not a Generator");
    vtb::Rng r{2};
    Mix push_only{100, 0}, pop_only{0, 100};
    bool ok = true;
    for (int i = 0; i < 200; ++i) {
        const FifoIn a = push_only.next(r), b = pop_only.next(r);
        ok = ok && a.push && !a.pop && !b.push && b.pop;
    }
    CHECK(ok, "Mix{100, 0} always pushes and never pops; Mix{0, 100} the reverse");
    return check_finish();
}

}  // namespace

int main(int argc, char** argv) {
    const std::string_view which = argc > 1 ? argv[1] : "";
    if (which == "rng") return rng();
    if (which == "randomize") return randomize();
    if (which == "generator") return generator();
    return 2;
}

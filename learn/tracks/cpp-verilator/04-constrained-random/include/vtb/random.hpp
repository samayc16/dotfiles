// Stage 4: reproducible random stimulus. Replace every TODO; the stage README has the rules.
#pragma once
#include <concepts>
#include <cstdint>
#include <expected>
#include <limits>
#include <random>
#include <stdexcept>
#include <string>
#include <type_traits>

namespace vtb {

class Rng {
public:
    explicit Rng(std::uint64_t seed) : seed_{seed}, eng_{seed} {}
    std::uint64_t seed() const { return seed_; }
    std::uint64_t bits() { return eng_(); }  // the next raw engine output

    // TODO: lo + bits() % (hi - lo + 1). The full range returns bits() (the + 1 would wrap
    // to 0), and lo > hi throws std::invalid_argument. No std::uniform_int_distribution:
    // its numbers differ between standard libraries.
    std::uint64_t uniform(std::uint64_t lo, std::uint64_t hi) {
        (void)hi;
        return lo;
    }

    bool percent(unsigned p) {  // TODO: uniform(0, 99) < p
        (void)p;
        return false;
    }

private:
    std::uint64_t seed_;
    std::mt19937_64 eng_;
};

// TODO: G has a value_type, and g.next(rng) returns exactly that type.
template <class G>
concept Generator = true;

inline constexpr int max_draws = 1000;

// TODO: draw at most max_draws times; return the first value every constraint accepts, or
// std::unexpected("no solution in 1000 draws"). A fold over && tests them all.
template <class T, class Draw, class... Cs>
    requires std::is_invocable_r_v<T, Draw&, Rng&> && (std::predicate<Cs&, const T&> && ...)
std::expected<T, std::string> randomize_with(Rng& rng, Draw draw, Cs... constraints) {
    ((void)constraints, ...);
    return draw(rng);
}

}  // namespace vtb

// Reproducible random stimulus: Rng maps engine bits itself, because the standard specifies
// the engines bit for bit but not the distributions (libc++ and libstdc++ differ).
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
    std::uint64_t bits() { return eng_(); }

    // [lo, hi]. The modulo bias is at most span / 2^64: invisible to a testbench.
    std::uint64_t uniform(std::uint64_t lo, std::uint64_t hi) {
        if (lo > hi) throw std::invalid_argument("Rng::uniform: lo > hi");
        if (lo == 0 && hi == std::numeric_limits<std::uint64_t>::max()) return bits();
        return lo + bits() % (hi - lo + 1);
    }

    bool percent(unsigned p) { return uniform(0, 99) < p; }

private:
    std::uint64_t seed_;
    std::mt19937_64 eng_;
};

template <class G>
concept Generator = requires(G& g, Rng& rng) {
    typename G::value_type;
    { g.next(rng) } -> std::same_as<typename G::value_type>;
};

inline constexpr int max_draws = 1000;

// Constraint solving by rejection: draw, test every constraint, retry within the budget.
template <class T, class Draw, class... Cs>
    requires std::is_invocable_r_v<T, Draw&, Rng&> && (std::predicate<Cs&, const T&> && ...)
std::expected<T, std::string> randomize_with(Rng& rng, Draw draw, Cs... constraints) {
    for (int attempt = 0; attempt < max_draws; ++attempt) {
        T t = draw(rng);
        if ((constraints(t) && ...)) return t;
    }
    return std::unexpected("no solution in " + std::to_string(max_draws) + " draws");
}

}  // namespace vtb

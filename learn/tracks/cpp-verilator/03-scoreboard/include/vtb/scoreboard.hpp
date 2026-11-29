// Stage 3: Scoreboard<Model, Dut> compares observe(model) with observe(dut) whenever check()
// is called, counts, and keeps the first few mismatches. Replace every TODO.
#pragma once
#include <concepts>
#include <cstddef>
#include <cstdint>
#include <format>
#include <span>
#include <string>
#include <utility>
#include <vector>

namespace vtb {

// TODO: comparable with == (std::equality_comparable) and printable (std::formattable<S, char>).
template <class S>
concept Snapshot = true;

// TODO: observe(t) compiles for a const T& and returns a Snapshot. Write the call
// unqualified, so argument-dependent lookup finds observe() next to T.
template <class T>
concept Observable = true;

template <class T>
using snapshot_of = decltype(observe(std::declval<const T&>()));

template <Observable Model, Observable Dut>
    requires std::same_as<snapshot_of<Model>, snapshot_of<Dut>>
class Scoreboard {
public:
    using snapshot = snapshot_of<Model>;
    struct Mismatch {
        std::uint64_t cycle;
        snapshot expected, actual;
    };

    // Holds references: the scoreboard must not outlive the model or the DUT.
    Scoreboard(const Model& model, const Dut& dut, std::size_t keep = 10)
        : model_{model}, dut_{dut}, keep_{keep} {}

    // Observe both now, compare, count, keep the first `keep` mismatches; true when equal.
    bool check(std::uint64_t cycle) {
        (void)cycle, (void)model_, (void)dut_, (void)keep_;
        return true;  // TODO
    }

    std::uint64_t checks() const { return 0; }  // TODO
    std::uint64_t mismatches() const { return 0; }  // TODO
    std::span<const Mismatch> first_mismatches() const { return first_; }
    bool passed() const { return false; }  // TODO: checks() > 0 && mismatches() == 0

    // TODO: "scoreboard: <checks> checks, <mismatches> mismatches", then two lines per kept
    // mismatch (the README has the exact layout).
    std::string report() const { return "scoreboard: TODO\n"; }

private:
    const Model& model_;
    const Dut& dut_;
    std::size_t keep_;
    std::vector<Mismatch> first_;
};

}  // namespace vtb

// Scoreboard<Model, Dut>: compares observe(model) with observe(dut) whenever check() is called,
// counts, and keeps the first few mismatches for the report.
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

template <class S>
concept Snapshot = std::equality_comparable<S> && std::formattable<S, char>;

// observe(t) is found by argument-dependent lookup, next to the type it observes.
template <class T>
concept Observable = requires(const T& t) {
    { observe(t) } -> Snapshot;
};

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

    bool check(std::uint64_t cycle) {
        ++checks_;
        snapshot expected = observe(model_);
        snapshot actual = observe(dut_);
        if (expected == actual) return true;
        ++mismatches_;
        if (first_.size() < keep_) first_.push_back({cycle, std::move(expected), std::move(actual)});
        return false;
    }

    std::uint64_t checks() const { return checks_; }
    std::uint64_t mismatches() const { return mismatches_; }
    std::span<const Mismatch> first_mismatches() const { return first_; }
    // A scoreboard that compared nothing has proved nothing.
    bool passed() const { return checks_ > 0 && mismatches_ == 0; }

    std::string report() const {
        std::string out = std::format("scoreboard: {} checks, {} mismatches\n", checks_, mismatches_);
        for (const auto& m : first_) {
            const std::string head = std::format("  cycle {}: expected", m.cycle);
            out += std::format("{} {}\n{:>{}} {}\n", head, m.expected, "actual", head.size(), m.actual);
        }
        return out;
    }

private:
    const Model& model_;
    const Dut& dut_;
    std::size_t keep_;
    std::uint64_t checks_ = 0;
    std::uint64_t mismatches_ = 0;
    std::vector<Mismatch> first_;
};

}  // namespace vtb

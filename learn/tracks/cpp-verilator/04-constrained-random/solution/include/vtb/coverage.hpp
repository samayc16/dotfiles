// Functional coverage: named bins, each a predicate over a sample, closed at `at_least` hits.
#pragma once
#include <algorithm>
#include <cstdint>
#include <format>
#include <functional>
#include <string>
#include <utility>
#include <vector>

namespace vtb {

template <class Sample>
class Coverage {
public:
    using Hit = std::function<bool(const Sample&)>;

    Coverage& bin(std::string name, Hit hit, std::uint64_t at_least = 1) {
        bins_.push_back({std::move(name), std::move(hit), at_least, 0});
        return *this;
    }

    void sample(const Sample& s) {
        for (auto& b : bins_)
            if (b.hit(s)) ++b.hits;
    }

    bool closed() const { return std::ranges::all_of(bins_, &Bin::done); }

    double percent() const {
        if (bins_.empty()) return 100.0;
        const auto n = std::ranges::count_if(bins_, &Bin::done);
        return 100.0 * static_cast<double>(n) / static_cast<double>(bins_.size());
    }

    std::string report() const {
        std::string out = std::format("coverage: {:.1f}% of {} bins\n", percent(), bins_.size());
        for (const auto& b : bins_)
            out += std::format("  {:<28} {:>7} / {}{}\n", b.name, b.hits, b.at_least,
                               b.done() ? "" : " HOLE");
        return out;
    }

private:
    struct Bin {
        std::string name;
        Hit hit;
        std::uint64_t at_least;
        std::uint64_t hits;
        bool done() const { return hits >= at_least; }
    };
    std::vector<Bin> bins_;
};

}  // namespace vtb

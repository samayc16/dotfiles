// Stage 4: functional coverage. Named bins, each a predicate over a sample, closed at
// `at_least` hits. Replace every TODO; the stage README has the exact report format.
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

    // TODO: every bin whose predicate holds counts one hit.
    void sample(const Sample& s) { (void)s; }

    // TODO: every bin reached at_least (true with no bins).
    bool closed() const { return false; }

    // TODO: closed bins / bins * 100 (100 with no bins).
    double percent() const { return 0.0; }

    // TODO: the header line, then one line per bin (README, rule 3).
    std::string report() const { return "coverage: TODO\n"; }

private:
    struct Bin {
        std::string name;
        Hit hit;
        std::uint64_t at_least;
        std::uint64_t hits;
    };
    std::vector<Bin> bins_;
};

}  // namespace vtb

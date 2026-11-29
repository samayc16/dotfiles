// Stage 4: vtb::Coverage and the FIFO's bins (no Verilator).
#include <cstdint>
#include <string>
#include <vtb/coverage.hpp>
#include "check.hpp"
#include "fifo_stimulus.hpp"

int main() {
    vtb::Coverage<int> none;
    CHECK(none.closed(), "no bins: closed");
    CHECK_EQ(none.percent(), 100.0);
    CHECK_EQ(none.report(), std::string{"coverage: 100.0% of 0 bins\n"});

    vtb::Coverage<int> cov;
    cov.bin("even", [](const int& v) { return v % 2 == 0; }, 2)
        .bin("big", [](const int& v) { return v > 10; });
    cov.sample(2);
    CHECK(!cov.closed(), "even needs 2 hits");
    cov.sample(4);
    cov.sample(3);
    CHECK(!cov.closed(), "big has no hit yet");
    CHECK_EQ(cov.percent(), 50.0);
    CHECK_EQ(cov.report(), std::string{"coverage: 50.0% of 2 bins\n"
                                       "  even                               2 / 2\n"
                                       "  big                                0 / 1 HOLE\n"});
    cov.sample(12);
    CHECK(cov.closed(), "every bin reached at_least");
    CHECK_EQ(cov.percent(), 100.0);

    vtb::Coverage<FifoSample> fifo;
    add_fifo_bins(fifo, 5);
    CHECK_EQ(fifo.report().substr(0, 26), std::string{"coverage: 0.0% of 18 bins\n"});
    const std::string r = fifo.report();
    CHECK(r.find("  count=0 push ") != std::string::npos, "a bin named count=0 push");
    CHECK(r.find("  count=5 both ") != std::string::npos, "a bin named count=5 both");
    fifo.sample({5, true, true});
    fifo.sample({0, false, true});
    fifo.sample({3, false, false});  // idle: not binned
    CHECK_EQ(fifo.percent(), 100.0 * 2 / 18);
    return check_finish();
}

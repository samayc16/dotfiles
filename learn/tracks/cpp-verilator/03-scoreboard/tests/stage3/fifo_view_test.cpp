// Stage 3: FifoView, its formatter and the two observe() overloads.
#include <cstdint>
#include <format>
#include <string>
#include <Vfifo.h>
#include <vtb/fifo_model.hpp>
#include <vtb/scoreboard.hpp>
#include "check.hpp"
#include "fifo_view.hpp"

int main() {
    const FifoView a{false, true, 0, 0x11}, b{false, true, 0, 0x22};
    CHECK(a == b, "both empty: dout is a don't-care");
    const FifoView c{false, false, 2, 0x11}, d{false, false, 2, 0x22};
    CHECK(!(c == d), "not empty: dout must be compared");
    CHECK(!(FifoView{true, false, 5, 1} == FifoView{false, false, 5, 1}), "full is compared");
    CHECK(!(FifoView{false, false, 3, 1} == FifoView{false, false, 4, 1}), "count is compared");
    CHECK((std::formattable<FifoView, char>), "format() must take the context as auto&");
    CHECK_EQ(std::format("{}", a), std::string{"{count=0 full=0 empty=1 dout=--}"});
    CHECK_EQ(std::format("{}", FifoView{false, false, 2, 0x17}),
             std::string{"{count=2 full=0 empty=0 dout=0x17}"});
    CHECK_EQ(std::format("{}", FifoView{true, false, 5, 0xab}),
             std::string{"{count=5 full=1 empty=0 dout=0xab}"});

    FifoModel model;
    (void)model.push(0x33);
    (void)model.push(0x44);
    const FifoView seen = observe(model);
    CHECK(seen == (FifoView{false, false, 2, 0x33}), "observe(model) shows count and the oldest");
    CHECK(vtb::Observable<FifoModel>,
          "vtb::Scoreboard must find observe(const FifoModel&): put it in namespace vtb (ADL)");
    CHECK(vtb::Observable<Vfifo>, "observe(const Vfifo&) in the global namespace");
    return check_finish();
}

// Stage 1: the model's behaviour, one line per case.
#include <array>
#include <cstdint>
#include <memory>
#include <type_traits>
#include "check.hpp"
#include "model_cases.hpp"

template <class T>
concept CanFifo = requires { typename vtb::Fifo<T, 4>; };
struct NoEq {
    int x;
};

int main() {
    CHECK(cases::order<1>(), "depth 1: FIFO order, pushes refused when full");
    CHECK(cases::order<2>(), "depth 2: FIFO order");
    CHECK(cases::order<3>(), "depth 3: FIFO order");
    CHECK(cases::order<5>(), "depth 5: FIFO order (not a power of two)");
    CHECK(cases::order<8>(), "depth 8: FIFO order");
    CHECK(cases::wraps(), "100 steps at depth 3 lose or reorder entries");
    CHECK(cases::both_when_full(), "full + push + pop must pop and not push: Step{0, 1}");
    CHECK(cases::both_when_empty(), "empty + push + pop must push and not pop: Step{1, 0}");
    CHECK(cases::both_in_between(), "push + pop in between: Step{1, 1}, size unchanged");
    CHECK(cases::idle_step(), "a step without push or pop changes nothing");
    CHECK(cases::reset_empties(), "reset() must empty the FIFO for good");
    CHECK(cases::wide_beats(), "std::array<std::uint32_t, 4> works as an element");
    CHECK((vtb::Fifo<int, 5>::depth == 5), "depth is the template argument");
    CHECK((std::is_same_v<vtb::Fifo<short, 5>::value_type, short>), "value_type is T");
    CHECK(CanFifo<int> && CanFifo<std::uint8_t>, "plain integers are valid elements");
    CHECK((CanFifo<std::array<std::uint32_t, 4>>), "a std::array beat is a valid element");
    CHECK(!CanFifo<std::unique_ptr<int>>, "a move-only T must be rejected (std::semiregular)");
    CHECK(!CanFifo<NoEq>, "a T without == must be rejected (std::equality_comparable)");
    CHECK((std::is_trivially_copyable_v<vtb::Fifo<int, 4>>),
          "storage must be inline (std::array), so a Fifo is trivially copyable");
    return check_finish();
}

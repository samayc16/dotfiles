// Stage 1: this file must NOT compile. Fifo<int, 0> has to be rejected by your static_assert.
#include <vtb/fifo_model.hpp>

int main() {
    vtb::Fifo<int, 0> f;
    (void)f.push(1);
    return static_cast<int>(f.size());
}

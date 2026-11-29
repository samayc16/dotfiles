// Stage 6: this file must NOT compile: a format needs at least the sign bit.
#include <vtb/fixed.hpp>
int main() {
    vtb::Fixed<0, 8> f;
    return f.raw();
}

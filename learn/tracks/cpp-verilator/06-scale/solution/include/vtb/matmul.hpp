// The systolic array's golden model: C = A * B over mdspan views, accumulated in the
// hardware's order, saturating at every step (saturation is not associative).
#pragma once
#include <cstddef>
#include <expected>
#include <mdspan>
#include <string>
#include <vtb/fixed.hpp>

namespace vtb {

template <class T, class L>
using mat = std::mdspan<T, std::dextents<std::size_t, 2>, L>;

// a is M x K, b is K x N, c is M x N; any layouts.
template <class In, class Acc, class LA, class LB, class LC>
std::expected<void, std::string> matmul(mat<const In, LA> a, mat<const In, LB> b, mat<Acc, LC> c) {
    if (a.extent(1) != b.extent(0) || c.extent(0) != a.extent(0) || c.extent(1) != b.extent(1))
        return std::unexpected("matmul: shape mismatch");
    for (std::size_t i = 0; i < c.extent(0); ++i)
        for (std::size_t j = 0; j < c.extent(1); ++j) {
            Acc sum{};
            for (std::size_t k = 0; k < a.extent(1); ++k)
                sum = sum + fixed_cast<Acc>(a[i, k] * b[k, j]);
            c[i, j] = sum;
        }
    return {};
}

}  // namespace vtb

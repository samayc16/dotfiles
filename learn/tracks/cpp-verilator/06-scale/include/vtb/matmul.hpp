// Stage 6: the systolic array's golden model, C = A * B over mdspan views. Replace the TODO.
#pragma once
#include <cstddef>
#include <expected>
#include <mdspan>
#include <string>
#include <vtb/fixed.hpp>

namespace vtb {

template <class T, class L>
using mat = std::mdspan<T, std::dextents<std::size_t, 2>, L>;

// TODO: a is M x K, b is K x N, c is M x N, any layouts; else "matmul: shape mismatch" and c
// untouched. c[i, j] starts at Acc{} and adds fixed_cast<Acc>(a[i, k] * b[k, j]) for
// k = 0, 1, ..., K-1, saturating at every step: the hardware's order.
template <class In, class Acc, class LA, class LB, class LC>
std::expected<void, std::string> matmul(mat<const In, LA> a, mat<const In, LB> b, mat<Acc, LC> c) {
    (void)a, (void)b, (void)c;
    return std::unexpected("matmul: TODO");
}

}  // namespace vtb

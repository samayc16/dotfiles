// A tiny test harness for the vtb checks: CHECK and CHECK_EQ print one line each, and
// check_finish() turns the failure count into the exit code.
#pragma once
#include <cstdio>
#include <cstdlib>
#include <format>
#include <string>

inline int check_total = 0;
inline int check_failed = 0;

inline void check_report(bool ok, const char* expr, const std::string& detail) {
    ++check_total;
    if (ok) {
        std::printf("  ✓ %s\n", expr);
    } else {
        ++check_failed;
        std::printf("  ✗ %s: %s\n", expr, detail.c_str());
    }
    std::fflush(stdout);  // a crash later must not swallow the lines already printed
}

#define CHECK(cond, msg) check_report(static_cast<bool>(cond), #cond, (msg))

// Both sides must be formattable; they are printed when they differ.
#define CHECK_EQ(a, b)                                                                     \
    do {                                                                                   \
        const auto& check_a_ = (a);                                                        \
        const auto& check_b_ = (b);                                                        \
        const bool check_ok_ = check_a_ == check_b_;                                       \
        check_report(check_ok_, #a " == " #b,                                              \
                     check_ok_ ? std::string{} : std::format("{} != {}", check_a_, check_b_)); \
    } while (0)

inline int check_finish() {
    std::printf("  %d/%d checks passing\n", check_total - check_failed, check_total);
    return check_failed ? 1 : 0;
}

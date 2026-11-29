// The C ABI behind tests/dpi/tb_dpi.sv: the golden model as chandles, every input validated,
// every error reported back into SystemVerilog through the exported tb_error.
#include <cstddef>
#include <cstdint>
#include <exception>
#include <format>
#include <memory>
#include <string>
#include <unordered_set>
#include <variant>
// The prototypes Verilator generates from the SV declarations: a mismatch is a compile error.
// Both testbenches are Verilated with PREFIX Vtb_dpi, so this one header serves both.
#include "Vtb_dpi__Dpi.h"
#include <vtb/dpi.hpp>
#include <vtb/fifo_model.hpp>

namespace {

using AnyFifo = std::variant<vtb::Fifo<std::uint32_t, 2>, vtb::Fifo<std::uint32_t, 4>,
                             vtb::Fifo<std::uint32_t, 5>, vtb::Fifo<std::uint32_t, 8>,
                             vtb::Fifo<std::uint32_t, 16>>;

struct Instance {
    AnyFifo fifo;
    svScope home;  // the creator's scope: where non-context calls report errors
};

std::unordered_set<Instance*>& live() {
    static std::unordered_set<Instance*> set;
    return set;
}

void report(const std::string& msg) { tb_error(msg.c_str()); }

// A run-time depth picks a compile-time Fifo<T, Depth>: try each alternative in turn.
template <std::size_t I = 0>
std::unique_ptr<Instance> make(std::size_t depth, svScope home) {
    if constexpr (I == std::variant_size_v<AnyFifo>) {
        return nullptr;
    } else {
        using F = std::variant_alternative_t<I, AnyFifo>;
        if (depth == F::depth) return std::make_unique<Instance>(Instance{F{}, home});
        return make<I + 1>(depth, home);
    }
}

Instance* lookup(void* h, const char* fn) {
    auto* inst = static_cast<Instance*>(h);
    if (h != nullptr && live().contains(inst)) return inst;
    report(std::format("{}: unknown or freed handle", fn));
    return nullptr;
}

// Nothing may unwind into the simulator's frames: catch, report, return the failure value.
template <class R, class Body>
R guarded(const char* fn, R failure, Body&& body) noexcept {
    try {
        return body();
    } catch (const std::exception& e) {
        report(std::format("{}: {}", fn, e.what()));
    } catch (...) {
        report(std::format("{}: unknown exception", fn));
    }
    return failure;
}

}  // namespace

extern "C" {

void* fifo_model_new(int depth) {
    return guarded("fifo_model_new", static_cast<void*>(nullptr), [&]() -> void* {
        auto inst = depth > 0 ? make(static_cast<std::size_t>(depth), svGetScope()) : nullptr;
        if (!inst) {
            report(std::format("fifo_model_new: no model for depth {}", depth));
            return nullptr;
        }
        live().insert(inst.get());
        return inst.release();  // ownership crosses to SV as a chandle
    });
}

void fifo_model_free(void* h) {
    guarded("fifo_model_free", 0, [&] {
        if (Instance* inst = lookup(h, "fifo_model_free")) {
            live().erase(inst);
            std::unique_ptr<Instance> owned{inst};  // adopted back: deleted at the brace
        }
        return 0;
    });
}

void fifo_model_step(void* h, svBit push, const svBitVecVal* din, svBit pop) {
    guarded("fifo_model_step", 0, [&] {
        if (Instance* inst = lookup(h, "fifo_model_step"))
            std::visit([&](auto& f) { (void)f.step(push != 0, din[0], pop != 0); }, inst->fifo);
        return 0;
    });
}

int fifo_model_check(void* h, const svLogicVecVal* dout, svLogic full, svLogic empty, int count) {
    return guarded("fifo_model_check", 1, [&] {
        Instance* inst = lookup(h, "fifo_model_check");
        if (!inst) return 1;
        const auto f = vtb::dpi::known(full), e = vtb::dpi::known(empty);
        if (!f || !e) {
            report("full/empty: X or Z");
            return 1;
        }
        int errors = 0;
        auto fail = [&](const std::string& msg) {
            ++errors;
            report(msg);
        };
        std::visit(
            [&](const auto& m) {
                if (*f != m.full()) fail(std::format("full: dut={:d} model={:d}", *f, m.full()));
                if (*e != m.empty()) fail(std::format("empty: dut={:d} model={:d}", *e, m.empty()));
                if (count < 0 || static_cast<std::size_t>(count) != m.size())
                    fail(std::format("count: dut={} model={}", count, m.size()));
                if (!m.empty()) {
                    const auto d = vtb::dpi::known(dout, 32);
                    if (!d) fail("dout: " + d.error());
                    else if (*d != *m.front()) fail(std::format("dout: dut={:#x} model={:#x}", *d, *m.front()));
                }
            },
            inst->fifo);
        return errors;
    });
}

int fifo_model_push_all(void* h, const svOpenArrayHandle data) {
    return guarded("fifo_model_push_all", -1, [&] {
        auto* inst = static_cast<Instance*>(h);
        if (h == nullptr || !live().contains(inst)) return -1;  // no scope to report into
        int accepted = 0, offered = 0;
        vtb::dpi::for_each_word(data, [&](svBitVecVal w) {
            ++offered;
            accepted += std::visit([&](auto& f) { return f.push(w) ? 1 : 0; }, inst->fifo);
        });
        if (accepted < offered) {
            // Not a context import: borrow the creator's scope to call back into SV.
            vtb::dpi::ScopeGuard in_tb{inst->home};
            report(std::format("push_all: {} of {} dropped (full)", offered - accepted, offered));
        }
        return accepted;
    });
}

int fifo_model_live() { return static_cast<int>(live().size()); }

}  // extern "C"

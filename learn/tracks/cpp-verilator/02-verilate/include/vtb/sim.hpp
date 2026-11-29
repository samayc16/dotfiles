// Stage 2: Sim<Dut> owns a VerilatedContext, the model and an optional waveform, and gives
// them a fixed timing contract. Replace every TODO; the stage README has the rules.
#pragma once
#include <concepts>
#include <cstdint>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <verilated.h>

// The trace classes exist only when their runtime is compiled in (verilate() with TRACE_FST or
// TRACE_VCD), so choosing one is preprocessor work.
#if VM_TRACE_FST
#include <verilated_fst_c.h>
#define VTB_TRACE_CLASS VerilatedFstC
#elif VM_TRACE_VCD || VM_TRACE
#include <verilated_vcd_c.h>
#define VTB_TRACE_CLASS VerilatedVcdC
#endif

namespace vtb {

template <class D>
concept ClockedDut =
    requires(D& d) {
        d.clk = 1;
        d.rst_n = 1;
        d.eval();
        d.final();
    } &&
    std::constructible_from<D, VerilatedContext*, const char*>;

struct SimOptions {
    std::string trace_path;  // empty: no waveform
    int argc = 0;
    char** argv = nullptr;  // given to commandArgs() before the model is built
    std::uint64_t half_period = 5;  // time-precision units, at least 2
};

template <ClockedDut Dut>
class Sim {
public:
    explicit Sim(const SimOptions& opt = {}) : half_{opt.half_period} {
        ctx_ = std::make_unique<VerilatedContext>();
        // TODO: commandArgs (when argc > 0), fatalOnError(false), traceEverOn(...), all
        // before the model is built.
        dut_ = std::make_unique<Dut>(ctx_.get(), "TOP");
        // TODO: when opt.trace_path is set, open the trace (or throw std::invalid_argument
        // when the model was built without tracing).
        // TODO: clk = 0, rst_n = 1, evaluate, dump at time 0.
    }
    // TODO: call final() before the members go.
    ~Sim() = default;
    // TODO: a simulation has identity: delete copy and move.

    Dut* operator->() { return dut_.get(); }
    Dut& dut() { return *dut_; }
    const Dut& dut() const { return *dut_; }
    VerilatedContext& context() { return *ctx_; }

    // eval() now: no time step, no dump
    void settle() {}  // TODO

    // One period: +1 eval and dump; at +half clk = 1, eval, dump; at +2*half clk = 0, eval,
    // dump; then cycle() + 1.
    void tick() { (void)half_; }  // TODO

    // rst_n low and settle, `cycles` ticks, rst_n high and settle
    void reset(unsigned cycles = 2) { (void)cycles; }  // TODO

    // tick until finished() or max_cycles; returns the ticks done
    std::uint64_t run(std::uint64_t max_cycles) {
        (void)max_cycles;
        return 0;  // TODO
    }

    bool finished() const { return false; }  // TODO: $finish, $stop or an RTL error
    bool failed() const { return false; }  // TODO: an RTL error
    std::uint64_t cycle() const { return cycle_; }
    std::uint64_t time() const { return ctx_->time(); }

private:
    void dump() {
#ifdef VTB_TRACE_CLASS
        if (trace_) trace_->dump(ctx_->time());
#endif
    }

    std::uint64_t half_;
    std::uint64_t cycle_ = 0;
    // Destroyed bottom-up: trace, then model, then the context the model points into.
    std::unique_ptr<VerilatedContext> ctx_;
    std::unique_ptr<Dut> dut_;
#ifdef VTB_TRACE_CLASS
    std::unique_ptr<VTB_TRACE_CLASS> trace_;
#endif
};

// "+name=value" in argv gives "value"; absent gives std::nullopt.
inline std::optional<std::string_view> plusarg(int argc, char** argv, std::string_view name) {
    (void)argc, (void)argv, (void)name;
    return std::nullopt;  // TODO
}

}  // namespace vtb

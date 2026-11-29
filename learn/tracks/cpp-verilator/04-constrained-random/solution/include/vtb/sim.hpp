// Sim<Dut>: owns a VerilatedContext, the model and an optional waveform, and gives them a
// fixed timing contract. See the stage 2 README for the rules.
#pragma once
#include <concepts>
#include <cstdint>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <verilated.h>

// The trace classes exist only when their runtime is compiled in, so this is preprocessor work.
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
        if (half_ < 2) throw std::invalid_argument("Sim: half_period must be at least 2");
        ctx_ = std::make_unique<VerilatedContext>();
        if (opt.argc > 0) ctx_->commandArgs(opt.argc, opt.argv);
        // An RTL $error must end the run through finished(), not abort inside eval(),
        // so the destructors still run and the waveform is complete.
        ctx_->fatalOnError(false);
        ctx_->traceEverOn(!opt.trace_path.empty());
        dut_ = std::make_unique<Dut>(ctx_.get(), "TOP");
        if (!opt.trace_path.empty()) open_trace(opt.trace_path);
        dut_->clk = 0;
        dut_->rst_n = 1;
        dut_->eval();
        dump();
    }
    ~Sim() { dut_->final(); }  // then trace_, dut_, ctx_ go, in reverse declaration order
    Sim(const Sim&) = delete;
    Sim& operator=(const Sim&) = delete;

    Dut* operator->() { return dut_.get(); }
    Dut& dut() { return *dut_; }
    const Dut& dut() const { return *dut_; }
    VerilatedContext& context() { return *ctx_; }

    // Re-evaluate after changing inputs; no time step, so no dump (one dump per timestamp).
    void settle() { dut_->eval(); }

    void tick() {
        ctx_->timeInc(1);
        dut_->eval();
        dump();
        ctx_->timeInc(half_ - 1);
        dut_->clk = 1;
        dut_->eval();
        dump();
        ctx_->timeInc(half_);
        dut_->clk = 0;
        dut_->eval();
        dump();
        ++cycle_;
    }

    void reset(unsigned cycles = 2) {
        dut_->rst_n = 0;
        settle();  // the asynchronous reset acts before any edge
        for (unsigned i = 0; i < cycles; ++i) tick();
        dut_->rst_n = 1;
        settle();
    }

    std::uint64_t run(std::uint64_t max_cycles) {
        std::uint64_t done = 0;
        while (done < max_cycles && !finished()) {
            tick();
            ++done;
        }
        return done;
    }

    bool finished() const { return ctx_->gotFinish(); }
    bool failed() const { return ctx_->gotError(); }
    std::uint64_t cycle() const { return cycle_; }
    std::uint64_t time() const { return ctx_->time(); }

private:
    void open_trace([[maybe_unused]] const std::string& path) {
#ifdef VTB_TRACE_CLASS
        trace_ = std::make_unique<VTB_TRACE_CLASS>();
        dut_->trace(trace_.get(), 99);
        trace_->open(path.c_str());
#else
        throw std::invalid_argument("Sim: a trace was requested, but the model was built "
                                    "without --trace-fst or --trace-vcd");
#endif
    }

    void dump() {
#ifdef VTB_TRACE_CLASS
        if (trace_) trace_->dump(ctx_->time());
#endif
    }

    std::uint64_t half_;
    std::uint64_t cycle_ = 0;
    // Destroyed bottom-up: the trace closes, then the model goes, then the context it points into.
    std::unique_ptr<VerilatedContext> ctx_;
    std::unique_ptr<Dut> dut_;
#ifdef VTB_TRACE_CLASS
    std::unique_ptr<VTB_TRACE_CLASS> trace_;
#endif
};

// "+name=value" in argv gives "value"; absent gives std::nullopt.
inline std::optional<std::string_view> plusarg(int argc, char** argv, std::string_view name) {
    for (int i = 1; i < argc; ++i) {
        std::string_view arg{argv[i]};
        if (arg.size() > name.size() && arg[0] == '+' && arg.substr(1, name.size()) == name)
            return arg.substr(1 + name.size());
    }
    return std::nullopt;
}

}  // namespace vtb

// Stage 2: vtb::Sim<Dut> on tests/rtl/counter.sv. One program, several cases chosen by argv[1];
// CMake builds it three times (traced, untraced, with ERROR_AT=5).
#include <cstdint>
#include <cstdio>
#include <fstream>
#include <map>
#include <optional>
#include <sstream>
#include <stdexcept>
#include <string>
#include <string_view>
#include <type_traits>
#include <vector>
#include <Vcounter.h>
#include <vtb/sim.hpp>
#include "check.hpp"

namespace {

using Sim = vtb::Sim<Vcounter>;

// The changes of one signal in a VCD file: time -> value (bits as text).
struct Vcd {
    std::map<std::string, std::vector<std::pair<std::uint64_t, std::string>>> changes;
    std::uint64_t last_time = 0;
    bool ok = false;

    explicit Vcd(const std::string& path) {
        std::ifstream in{path};
        if (!in) return;
        std::map<std::string, std::string> id_to_name;
        std::string line;
        std::uint64_t t = 0;
        while (std::getline(in, line)) {
            std::istringstream words{line};
            std::string w;
            words >> w;
            if (w == "$var") {
                std::string type, width, id, name;
                words >> type >> width >> id >> name;
                if (!id_to_name.contains(id)) id_to_name[id] = name;
            } else if (!w.empty() && w[0] == '#') {
                t = std::stoull(w.substr(1));
                last_time = t;
            } else if (!w.empty() && (w[0] == '0' || w[0] == '1') && w.size() > 1) {
                add(id_to_name, w.substr(1), t, w.substr(0, 1));
            } else if (!w.empty() && w[0] == 'b') {
                std::string id;
                words >> id;
                add(id_to_name, id, t, w.substr(1));
            }
        }
        ok = !id_to_name.empty();
    }

    void add(const std::map<std::string, std::string>& names, const std::string& id,
             std::uint64_t t, const std::string& v) {
        auto it = names.find(id);
        if (it == names.end()) return;
        auto& list = changes[it->second];
        if (!list.empty() && list.back().first == t) list.back().second = v;
        else list.emplace_back(t, v);
    }

    // Times at which `name` changed to `value`.
    std::vector<std::uint64_t> times(const std::string& name, const std::string& value) const {
        std::vector<std::uint64_t> out;
        auto it = changes.find(name);
        if (it == changes.end()) return out;
        for (const auto& [t, v] : it->second)
            if (std::stoull(v, nullptr, 2) == std::stoull(value, nullptr, 2)) out.push_back(t);
        return out;
    }

    // The value of `name` at time t (the last change at or before t).
    std::optional<std::uint64_t> at(const std::string& name, std::uint64_t t) const {
        auto it = changes.find(name);
        if (it == changes.end()) return std::nullopt;
        std::optional<std::uint64_t> v;
        for (const auto& [ct, cv] : it->second)
            if (ct <= t) v = std::stoull(cv, nullptr, 2);
        return v;
    }
};

std::string list(const std::vector<std::uint64_t>& v) {
    std::string s;
    for (auto x : v) s += (s.empty() ? "" : " ") + std::to_string(x);
    return "[" + s + "]";
}

int construct() {
    static_assert(vtb::ClockedDut<Vcounter>);
    CHECK(vtb::ClockedDut<Vcounter>, "a Verilated model with clk, rst_n, eval, final");
    CHECK(!vtb::ClockedDut<int>, "int is not a clocked DUT");
    CHECK(!std::is_copy_constructible_v<Sim>, "a simulation has identity: no copies");
    CHECK(!std::is_move_constructible_v<Sim>, "delete move as well");
    Sim sim;
    CHECK_EQ(sim.time(), std::uint64_t{0});
    CHECK_EQ(sim.cycle(), std::uint64_t{0});
    CHECK_EQ(+sim->clk, 0);
    CHECK_EQ(+sim->rst_n, 1);
    return check_finish();
}

int timing() {
    {
        Sim sim{{.trace_path = "timing.vcd"}};
        sim->en = 1;
        for (int i = 0; i < 3; ++i) sim.tick();
        CHECK_EQ(sim.time(), std::uint64_t{30});
        CHECK_EQ(sim.cycle(), std::uint64_t{3});
        CHECK_EQ(+sim->count, 3);
        sim->en = 0;
        sim.settle();
        sim.tick();
        CHECK_EQ(+sim->count, 3);
    }
    const Vcd vcd{"timing.vcd"};
    CHECK(vcd.ok, "Sim must write timing.vcd when trace_path is set");
    CHECK_EQ(list(vcd.times("clk", "1")), std::string{"[5 15 25 35]"});
    CHECK_EQ(list(vcd.times("clk", "0")), std::string{"[0 10 20 30 40]"});
    CHECK_EQ(list(vcd.times("en", "1")), std::string{"[1]"});
    CHECK_EQ(list(vcd.times("en", "0")), std::string{"[0 31]"});
    return check_finish();
}

int reset() {
    {
        Sim sim{{.trace_path = "reset.vcd"}};
        sim->en = 1;
        for (int i = 0; i < 3; ++i) sim.tick();
        sim.reset(3);
        CHECK_EQ(+sim->count, 0);
        CHECK_EQ(+sim->rst_n, 1);
        CHECK_EQ(sim.time(), std::uint64_t{60});
        sim.tick();
        CHECK_EQ(+sim->count, 1);
    }
    const Vcd vcd{"reset.vcd"};
    CHECK(vcd.ok, "Sim must write reset.vcd");
    CHECK(vcd.at("count", 31) == 0u, "count must be 0 at t=31: reset acts before any edge");
    CHECK(vcd.at("count", 55) == 0u, "count must stay 0 for the 3 reset ticks");
    CHECK_EQ(list(vcd.times("rst_n", "0")), std::string{"[31]"});
    CHECK_EQ(list(vcd.times("rst_n", "1")), std::string{"[0 61]"});
    return check_finish();
}

int finish() {
    Sim sim;
    sim->en = 1;
    sim.reset(1);
    const auto n = sim.run(1000);
    CHECK_EQ(n, std::uint64_t{37});
    CHECK(sim.finished(), "$finish must end the run");
    CHECK(!sim.failed(), "$finish is not an error");
    CHECK_EQ(sim.run(5), std::uint64_t{0});
    return check_finish();
}

int error() {
    std::uint64_t end = 0;
    {
        Sim sim{{.trace_path = "error.vcd"}};
        sim->en = 1;
        sim.reset(1);
        const auto n = sim.run(100);
        CHECK_EQ(n, std::uint64_t{5});
        CHECK(sim.finished(), "an RTL $error must end the run");
        CHECK(sim.failed(), "failed() must report the $error");
        end = sim.time();
    }
    const Vcd vcd{"error.vcd"};
    CHECK(vcd.ok, "the waveform must survive an RTL error");
    CHECK_EQ(vcd.last_time, end);
    return check_finish();
}

int trace_off() {
    bool threw = false;
    try {
        Sim sim{{.trace_path = "nope.vcd"}};
    } catch (const std::invalid_argument&) {
        threw = true;
    }
    CHECK(threw, "a trace_path on a model built without tracing must throw std::invalid_argument");
    return check_finish();
}

int plusarg() {
    char a0[] = "tb", a1[] = "+seed=7", a2[] = "+trace=w.fst", a3[] = "+tracer=1";
    char* argv[] = {a0, a1, a2, a3, nullptr};
    CHECK(vtb::plusarg(4, argv, "trace=") == std::string_view{"w.fst"}, "+trace=w.fst");
    CHECK(vtb::plusarg(4, argv, "seed=") == std::string_view{"7"}, "+seed=7");
    char* argv2[] = {a0, a3, nullptr};
    CHECK(!vtb::plusarg(2, argv2, "trace="), "+tracer=1 must not match trace=");
    CHECK(!vtb::plusarg(1, argv, "trace="), "absent: std::nullopt");
    return check_finish();
}

}  // namespace

int main(int argc, char** argv) {
    const std::string_view which = argc > 1 ? argv[1] : "";
    if (which == "construct") return construct();
    if (which == "timing") return timing();
    if (which == "reset") return reset();
    if (which == "finish") return finish();
    if (which == "error") return error();
    if (which == "trace_off") return trace_off();
    if (which == "plusarg") return plusarg();
    std::fprintf(stderr, "unknown case %s\n", argv[1]);
    return 2;
}

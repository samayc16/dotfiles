// Stage 5: the C ABI behind tests/dpi/tb_dpi.sv. Every function below is declared by the
// generated header, so the compiler checks your definitions against the SV declarations.
// Replace every TODO; the stage README has the rules.
#include <cstddef>
#include <cstdint>
#include <exception>
#include <format>
#include <memory>
#include <string>
#include <unordered_set>
#include <variant>
// Both testbenches are Verilated with PREFIX Vtb_dpi, so this one header serves both.
#include "Vtb_dpi__Dpi.h"
#include <vtb/dpi.hpp>
#include <vtb/fifo_model.hpp>

// TODO: a std::variant of Fifo<std::uint32_t, D> for D in 2, 4, 5, 8, 16; an instance that
// also remembers svGetScope() from fifo_model_new; a registry of live instances.

extern "C" {

void* fifo_model_new(int depth) {
    (void)depth;
    return nullptr;  // TODO
}

void fifo_model_free(void* h) { (void)h; }  // TODO

void fifo_model_step(void* h, svBit push, const svBitVecVal* din, svBit pop) {
    (void)h, (void)push, (void)din, (void)pop;  // TODO
}

int fifo_model_check(void* h, const svLogicVecVal* dout, svLogic full, svLogic empty, int count) {
    (void)h, (void)dout, (void)full, (void)empty, (void)count;
    return 1;  // TODO
}

int fifo_model_push_all(void* h, const svOpenArrayHandle data) {
    (void)h, (void)data;
    return -1;  // TODO
}

int fifo_model_live() { return 0; }  // TODO

}  // extern "C"

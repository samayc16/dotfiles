# Stage 5: the DPI helpers, and the provided SystemVerilog testbenches calling your bridge.
set(dpi_dir ${VTB_TESTS}/dpi)
set(bridge ${VTB_WS}/tb/dpi/fifo_dpi.cpp)

# vtb_dpi_tb(<target> TOP <module> RTL <fifo.sv>): a provided SV testbench plus your bridge,
# with ASan and UBSan. PREFIX Vtb_dpi for both, so the bridge includes Vtb_dpi__Dpi.h.
function(vtb_dpi_tb target)
  cmake_parse_arguments(D "" "TOP;RTL" "" ${ARGN})
  vtb_exe(${target} SOURCES ${bridge} ASAN)
  vtb_verilate(${target} SOURCES ${D_RTL} ${dpi_dir}/${D_TOP}.sv TOP ${D_TOP} PREFIX Vtb_dpi MAIN
               ASAN ARGS -Wno-DECLFILENAME)
endfunction()

vtb_exe(s5_dpi_unit SOURCES dpi_test.cpp)
# svSetScope lives in the DPI runtime, which a design without DPI doesn't pull in.
target_sources(s5_dpi_unit PRIVATE ${VERILATOR_ROOT}/include/verilated_dpi.cpp)
vtb_verilate(s5_dpi_unit SOURCES ${VTB_TESTS}/rtl/counter.sv TOP counter PREFIX Vcounter)
vtb_test(s5.dpi_unit STAGE 5 COMMAND s5_dpi_unit)

vtb_expect(s5.dpi_header STAGE 5 --grep "^#include +\"Vtb_dpi__Dpi\\.h\"" -- cat ${bridge})

vtb_dpi_tb(s5_tb_dpi TOP tb_dpi RTL ${VTB_WS}/rtl/fifo.sv)
vtb_expect(s5.dpi_pass STAGE 5 --grep "^ALL TESTS PASSED" -- $<TARGET_FILE:s5_tb_dpi>)
foreach(m overflow wrap both_at_one)
  vtb_dpi_tb(s5_tb_dpi_${m} TOP tb_dpi RTL ${VTB_TESTS}/rtl/fifo_bug_${m}.sv)
  vtb_expect(s5.dpi_mutant_${m} STAGE 5 --fail --grep "ERROR (full|empty|count|dout): dut="
             --grep "FAILED" -- $<TARGET_FILE:s5_tb_dpi_${m}>)
endforeach()

vtb_dpi_tb(s5_tb_dpi_misuse TOP tb_dpi_misuse)
vtb_expect(s5.dpi_misuse STAGE 5 --grep "^ALL TESTS PASSED" --no-grep "AddressSanitizer|runtime error"
           -- $<TARGET_FILE:s5_tb_dpi_misuse>)

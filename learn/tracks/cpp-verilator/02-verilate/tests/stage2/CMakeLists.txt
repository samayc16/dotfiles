# Stage 2: vtb::Sim<Dut> on a counter, and your directed fifo_tb.
set(counter ${VTB_TESTS}/rtl/counter.sv)

# The harness, three builds of one test program.
vtb_exe(s2_sim SOURCES sim_test.cpp)
vtb_verilate(s2_sim SOURCES ${counter} TOP counter PREFIX Vcounter TRACE ARGS -GLIMIT=37)
vtb_exe(s2_sim_error SOURCES sim_test.cpp)
vtb_verilate(s2_sim_error SOURCES ${counter} TOP counter PREFIX Vcounter TRACE ARGS -GERROR_AT=5)
vtb_exe(s2_sim_untraced SOURCES sim_test.cpp)
vtb_verilate(s2_sim_untraced SOURCES ${counter} TOP counter PREFIX Vcounter)

vtb_test(s2.sim_construct STAGE 2 COMMAND s2_sim construct)
vtb_expect(s2.sim_timing STAGE 2 --no-grep "dump call ignored" -- $<TARGET_FILE:s2_sim> timing)
vtb_test(s2.sim_reset STAGE 2 COMMAND s2_sim reset)
vtb_test(s2.sim_finish STAGE 2 COMMAND s2_sim finish)
vtb_expect(s2.sim_error STAGE 2 --no-grep "Aborting" -- $<TARGET_FILE:s2_sim_error> error)
vtb_test(s2.sim_trace_off STAGE 2 COMMAND s2_sim_untraced trace_off)
vtb_test(s2.plusarg STAGE 2 COMMAND s2_sim plusarg)

# Your testbench on rtl/fifo.sv, and on a FIFO that accepts a push when full.
vtb_fifo_tb(fifo_tb RTL ${VTB_WS}/rtl/fifo.sv)
vtb_expect(s2.fifo_directed STAGE 2 --nonempty s2.vcd -- $<TARGET_FILE:fifo_tb> +trace=s2.vcd)
vtb_fifo_tb(fifo_tb_bug_overflow RTL ${VTB_TESTS}/rtl/fifo_bug_overflow.sv)
vtb_expect(s2.fifo_catches_overflow STAGE 2 --exit 1 --grep "cycle [0-9]+"
           -- $<TARGET_FILE:fifo_tb_bug_overflow>)

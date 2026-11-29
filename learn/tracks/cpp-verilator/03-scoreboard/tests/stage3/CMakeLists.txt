# Stage 3: the scoreboard, FifoView, and your testbench against six broken FIFOs.
vtb_exe(s3_scoreboard SOURCES scoreboard_test.cpp ASAN)
vtb_test(s3.scoreboard_unit STAGE 3 COMMAND s3_scoreboard unit)
vtb_test(s3.scoreboard_concepts STAGE 3 COMMAND s3_scoreboard concepts)

vtb_exe(s3_fifo_view SOURCES fifo_view_test.cpp)
target_compile_definitions(s3_fifo_view PRIVATE VTB_FIFO_DEPTH=${VTB_FIFO_DEPTH}
                           VTB_FIFO_WIDTH=${VTB_FIFO_WIDTH})
vtb_verilate(s3_fifo_view SOURCES ${VTB_WS}/rtl/fifo.sv TOP fifo PREFIX Vfifo
             ARGS -GDEPTH=${VTB_FIFO_DEPTH} -GW=${VTB_FIFO_WIDTH})
vtb_test(s3.fifo_view STAGE 3 COMMAND s3_fifo_view)

vtb_expect(s3.fifo_pass STAGE 3 --grep "^scoreboard: ([5-9][0-9]|[0-9]{3,}) checks, 0 mismatches"
           -- $<TARGET_FILE:fifo_tb>)

vtb_expect(s3.mutant_overflow STAGE 3 --exit 1 --grep "^  cycle [0-9]+: expected "
           -- $<TARGET_FILE:fifo_tb_bug_overflow>)
foreach(m underflow full_both wrap count_both late_dout)
  vtb_fifo_tb(fifo_tb_bug_${m} RTL ${VTB_TESTS}/rtl/fifo_bug_${m}.sv)
  vtb_expect(s3.mutant_${m} STAGE 3 --exit 1 --grep "^  cycle [0-9]+: expected "
             -- $<TARGET_FILE:fifo_tb_bug_${m}>)
endforeach()

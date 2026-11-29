# Stage 4: Rng, randomize_with, Coverage, and your random fifo_tb.
vtb_exe(s4_random SOURCES random_test.cpp ASAN)
vtb_test(s4.rng STAGE 4 COMMAND s4_random rng)
vtb_test(s4.randomize STAGE 4 COMMAND s4_random randomize)
vtb_test(s4.generator STAGE 4 COMMAND s4_random generator)
vtb_exe(s4_coverage SOURCES coverage_test.cpp ASAN)
vtb_test(s4.coverage STAGE 4 COMMAND s4_coverage)

vtb_test(s4.fifo_closes STAGE 4
         COMMAND bash ${CMAKE_CURRENT_SOURCE_DIR}/closes.sh $<TARGET_FILE:fifo_tb>)
vtb_test(s4.reproducible STAGE 4
         COMMAND bash ${CMAKE_CURRENT_SOURCE_DIR}/reproducible.sh $<TARGET_FILE:fifo_tb>)
vtb_fifo_tb(fifo_tb_bug_both_at_one RTL ${VTB_TESTS}/rtl/fifo_bug_both_at_one.sv)
vtb_test(s4.mutant_both_at_one STAGE 4
         COMMAND bash ${CMAKE_CURRENT_SOURCE_DIR}/mutant_seeds.sh
         $<TARGET_FILE:fifo_tb_bug_both_at_one>)

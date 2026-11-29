# Stage 1: the golden model.
vtb_exe(s1_model_static SOURCES model_static.cpp ASAN)
vtb_test(s1.model_static STAGE 1 COMMAND s1_model_static)

vtb_exe(s1_model_constexpr SOURCES model_constexpr.cpp)
vtb_test(s1.model_constexpr STAGE 1 COMMAND s1_model_constexpr)

vtb_compile_fail(s1.fail_depth0 STAGE 1 SOURCE ${CMAKE_CURRENT_SOURCE_DIR}/fail_depth0.cpp
                 GREP "static assert(ion)? failed")

vtb_exe(s1_model_diff SOURCES model_diff.cpp ASAN)
vtb_test(s1.model_diff STAGE 1 COMMAND s1_model_diff)

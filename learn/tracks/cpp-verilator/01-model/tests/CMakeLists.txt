# The checks of the cpp-verilator track. A CMake project of its own: `learn check` (and you)
# configure it from the workspace with
#   cmake -S tests -B build/check -DVTB_STAGE=<n>
# and every stage from 1 to n adds its tests. Read-only: learn refreshes this directory.
cmake_minimum_required(VERSION 3.28)
project(vtb_checks LANGUAGES CXX)

set(VTB_STAGE 1 CACHE STRING "check stages 1 to VTB_STAGE")
get_filename_component(VTB_WS "${CMAKE_CURRENT_SOURCE_DIR}/.." ABSOLUTE)
set(VTB_TESTS "${CMAKE_CURRENT_SOURCE_DIR}")
set(CMAKE_CXX_STANDARD 26)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)
set(CMAKE_EXPORT_COMPILE_COMMANDS ON)
enable_testing()

# The FIFO the testbenches drive; -G for the RTL and -D for the C++ come from these.
set(VTB_FIFO_DEPTH 5)
set(VTB_FIFO_WIDTH 8)

set(VTB_WARN -Wall -Wextra -Werror)
set(VTB_ASAN -fsanitize=address,undefined -fno-omit-frame-pointer)
set(VTB_TSAN -fsanitize=thread -fno-omit-frame-pointer)
# Verilator 5.054's headers write C varargs without a comma, which C++26 deprecates (P3176).
set(VTB_NO_VARARGS_WARNING
    $<$<CXX_COMPILER_ID:Clang,AppleClang>:-Wno-deprecated-missing-comma-variadic-parameter>
    $<$<CXX_COMPILER_ID:GNU>:-Wno-deprecated-variadic-comma-omission>)

# vtb_test(<name> STAGE <n> COMMAND <cmd...>): a check, labelled stage<n>.
function(vtb_test name)
  cmake_parse_arguments(T "" "STAGE" "COMMAND" ${ARGN})
  add_test(NAME ${name} COMMAND ${T_COMMAND} WORKING_DIRECTORY ${CMAKE_CURRENT_BINARY_DIR})
  set_tests_properties(${name} PROPERTIES LABELS stage${T_STAGE} TIMEOUT 600)
endfunction()

# vtb_expect(<name> STAGE <n> <expect.sh options> -- <cmd...>)
function(vtb_expect name)
  cmake_parse_arguments(E "" "STAGE" "" ${ARGN})
  vtb_test(${name} STAGE ${E_STAGE}
           COMMAND bash ${VTB_TESTS}/expect.sh ${E_UNPARSED_ARGUMENTS})
endfunction()

# Strict warnings on the given sources, in this target only (not on Verilator's runtime).
function(vtb_strict target)
  set_property(SOURCE ${ARGN} TARGET_DIRECTORY ${target} APPEND PROPERTY COMPILE_OPTIONS ${VTB_WARN})
endfunction()

# vtb_exe(<target> SOURCES <src...> [ASAN] [TSAN]): a test program over the learner's headers.
function(vtb_exe target)
  cmake_parse_arguments(X "ASAN;TSAN" "" "SOURCES" ${ARGN})
  add_executable(${target} ${X_SOURCES})
  target_include_directories(${target} PRIVATE ${VTB_WS}/include ${VTB_WS}/tb ${VTB_TESTS}
                             ${CMAKE_CURRENT_SOURCE_DIR})
  vtb_strict(${target} ${X_SOURCES})
  if(X_ASAN)
    target_compile_options(${target} PRIVATE ${VTB_ASAN})
    target_link_options(${target} PRIVATE ${VTB_ASAN})
  elseif(X_TSAN)
    target_compile_options(${target} PRIVATE ${VTB_TSAN})
    target_link_options(${target} PRIVATE ${VTB_TSAN})
  endif()
endfunction()

# vtb_compile_fail(<name> STAGE <n> SOURCE <src> GREP <regex>): <src> must not compile, and the
# compiler must say <regex>.
function(vtb_compile_fail name)
  cmake_parse_arguments(F "" "STAGE;SOURCE;GREP" "" ${ARGN})
  vtb_expect(${name} STAGE ${F_STAGE} --fail --grep "${F_GREP}" --
             ${CMAKE_CXX_COMPILER} -std=c++26 -fsyntax-only -I${VTB_WS}/include -I${VTB_TESTS}
             ${F_SOURCE})
endfunction()

if(VTB_STAGE GREATER_EQUAL 2)
  find_package(verilator REQUIRED HINTS $ENV{VERILATOR_ROOT})
  if(verilator_VERSION VERSION_LESS 5.036)
    message(FATAL_ERROR "the checks need Verilator 5.036 or newer, found ${verilator_VERSION}")
  endif()
endif()

# vtb_verilate(<target> SOURCES <sv...> TOP <module> PREFIX <class> [TRACE] [THREADS <n>]
#              [ARGS <verilator args...>] [ASAN] [TSAN] [MAIN]): add a Verilated model.
function(vtb_verilate target)
  cmake_parse_arguments(V "TRACE;ASAN;TSAN;MAIN" "TOP;PREFIX;THREADS" "SOURCES;ARGS" ${ARGN})
  set(opts)
  if(V_TRACE)
    list(APPEND opts TRACE_VCD)
  endif()
  if(V_THREADS)
    list(APPEND opts THREADS ${V_THREADS})
  endif()
  set(args -Wall -Wno-fatal ${V_ARGS})
  if(V_MAIN)
    list(APPEND args --main --timing)
  endif()
  verilate(${target} SOURCES ${V_SOURCES} TOP_MODULE ${V_TOP} PREFIX ${V_PREFIX} ${opts}
           VERILATOR_ARGS ${args})
  target_compile_options(${target} PRIVATE ${VTB_NO_VARARGS_WARNING})
  target_include_directories(${target} SYSTEM BEFORE PRIVATE ${VERILATOR_ROOT}/include
                             ${VERILATOR_ROOT}/include/vltstd)
  if(V_ASAN)
    target_compile_options(${target} PRIVATE ${VTB_ASAN})
    target_link_options(${target} PRIVATE ${VTB_ASAN})
  elseif(V_TSAN)
    target_compile_options(${target} PRIVATE ${VTB_TSAN})
    target_link_options(${target} PRIVATE ${VTB_TSAN})
  endif()
endfunction()

# vtb_fifo_tb(<target> RTL <file>): your tb/fifo_tb.cpp against one FIFO (the real one or a
# mutant), traced as VCD.
function(vtb_fifo_tb target)
  cmake_parse_arguments(B "" "RTL" "" ${ARGN})
  vtb_exe(${target} SOURCES ${VTB_WS}/tb/fifo_tb.cpp)
  target_compile_definitions(${target} PRIVATE VTB_FIFO_DEPTH=${VTB_FIFO_DEPTH}
                             VTB_FIFO_WIDTH=${VTB_FIFO_WIDTH})
  vtb_verilate(${target} SOURCES ${B_RTL} TOP fifo PREFIX Vfifo TRACE
               ARGS -GDEPTH=${VTB_FIFO_DEPTH} -GW=${VTB_FIFO_WIDTH} -Wno-DECLFILENAME)
endfunction()

foreach(stage RANGE 1 ${VTB_STAGE})
  add_subdirectory(stage${stage})
endforeach()

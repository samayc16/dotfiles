# Your project's own build. `learn check` builds the checks from tests/ separately, and from
# stage 2 on also builds the targets here, so keep the target names the READMEs use.
#   cmake -S . -B build && cmake --build build -j
cmake_minimum_required(VERSION 3.28)
project(vtb LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 26)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)
# clangd reads build/compile_commands.json: K and grd work on your code and the models.
set(CMAKE_EXPORT_COMPILE_COMMANDS ON)

# The testbench library: header-only, in include/vtb/.
add_library(vtb INTERFACE)
target_include_directories(vtb INTERFACE include)

# The FIFO's parameters: one place for the RTL's -G and the C++'s -D.
set(FIFO_DEPTH 5)
set(FIFO_WIDTH 8)

# Verilator is needed from stage 2 on.
find_package(verilator HINTS $ENV{VERILATOR_ROOT})
# FST waveforms need lz4; Homebrew keeps it off Apple clang's default search path.
find_path(LZ4_INCLUDE_DIR lz4.h)
find_library(LZ4_LIBRARY lz4)

# vtb_target(<target> <your sources...>): what every Verilated target here needs. Call it after
# verilate().
function(vtb_target target)
  target_link_libraries(${target} PRIVATE vtb)
  # Warnings for your code only: the Verilator runtime compiled into the target isn't yours.
  set_source_files_properties(${ARGN} PROPERTIES COMPILE_OPTIONS "-Wall;-Wextra")
  # Verilator 5.054's headers write C varargs without a comma, deprecated in C++26 (P3176).
  target_compile_options(${target} PRIVATE
    $<$<CXX_COMPILER_ID:Clang,AppleClang>:-Wno-deprecated-missing-comma-variadic-parameter>
    $<$<CXX_COMPILER_ID:GNU>:-Wno-deprecated-variadic-comma-omission>)
  # Verilator's headers as system headers, so -Wextra reports only your code.
  target_include_directories(${target} SYSTEM BEFORE PRIVATE ${VERILATOR_ROOT}/include
                             ${VERILATOR_ROOT}/include/vltstd)
  if(LZ4_INCLUDE_DIR AND LZ4_LIBRARY)
    cmake_path(GET LZ4_LIBRARY PARENT_PATH lz4_dir)
    target_include_directories(${target} PRIVATE ${LZ4_INCLUDE_DIR})
    target_link_directories(${target} PRIVATE ${lz4_dir})
  endif()
endfunction()

# Stage 2: add the fifo_tb target here (see the stage 2 README).
# Stage 5: add tb_dpi. Stage 6: add systolic_tb.

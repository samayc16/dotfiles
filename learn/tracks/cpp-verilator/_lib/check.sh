#!/usr/bin/env bash
# Shared checker of the cpp-verilator track, sourced by each stage's check.sh.
#
# Contract (learn): cwd = the workspace; LEARN_WORKSPACE = the project root; LEARN_STAGE = N.
# Builds the CMake project in tests/ with -DVTB_STAGE=N (the checks of stages 1..N), runs every
# check through ctest and prints one line per check, `✓ name` or `✗ name: what failed`, then the
# detail. From stage 2 on it also builds the targets of your own CMakeLists.txt.
# Exit: 0 all passed, 1 something failed, 127 a tool is missing (not counted against you).
set -uo pipefail

WS=${LEARN_WORKSPACE:-$PWD}
STAGE=${LEARN_STAGE:?LEARN_STAGE is not set: run this through learn check}
CHECK_BUILD="$WS/build/check"
OWN_BUILD="$WS/build/own"

if [ -z "${NO_COLOR:-}" ] && { [ -t 1 ] || [ -n "${LEARN_FORCE_COLOR:-}" ]; }; then
  G=$'\033[32m' R=$'\033[31m' Y=$'\033[33m' D=$'\033[2m' N=$'\033[0m'
else
  G= R= Y= D= N=
fi
missing() { printf '%s✗ %s%s\n' "$R" "$*" "$N"; exit 127; }
jobs() { getconf _NPROCESSORS_ONLN 2>/dev/null || echo 4; }

version_ge() { [ "$(printf '%s\n%s\n' "$2" "$1" | sort -V | head -n1)" = "$2" ]; }

# ---- toolchain -------------------------------------------------------------------------
command -v cmake >/dev/null || missing "cmake not found (brew install cmake / pacman -S cmake)"
cmake_v=$(cmake --version | awk 'NR == 1 {print $3}')
version_ge "$cmake_v" 3.28 || missing "cmake $cmake_v is too old: the checks need 3.28 or newer"
command -v ctest >/dev/null || missing "ctest not found (it comes with cmake)"

CXX=${CXX:-$(command -v c++ || command -v clang++ || command -v g++ || true)}
[ -n "$CXX" ] || missing "no C++ compiler (macOS: xcode-select --install · Arch: pacman -S clang)"
probe=$(mktemp -d "${TMPDIR:-/tmp}/vtb-probe.XXXXXX")
cat >"$probe/p.cpp" <<'EOF'
#include <expected>
#include <format>
#include <mdspan>
#include <print>
int main() {
    int a[4]{};
    std::mdspan m(a, 2, 2);
    std::expected<int, int> e = m[1, 1];
    std::println("{}", std::formattable<int, char> && *e == 0);
}
EOF
if ! "$CXX" -std=c++26 "$probe/p.cpp" -o "$probe/p" >"$probe/log" 2>&1; then
  sed -n '1,8p' "$probe/log"
  rm -rf "$probe"
  missing "$CXX can't build C++26 with <mdspan>, <print> and <expected> (needs clang 19+ with libc++, or GCC 15+)"
fi
rm -rf "$probe"
export CXX

if [ "$STAGE" -ge 2 ]; then
  command -v verilator >/dev/null || missing "verilator not found (brew install verilator / pacman -S verilator)"
  vl_v=$(verilator --version | awk '{print $2}')
  version_ge "$vl_v" 5.036 || missing "verilator $vl_v is too old: the checks need 5.036 or newer"
fi

# ---- build the checks ------------------------------------------------------------------
mkdir -p "$WS/build"
# make 3.81 (macOS) compares whole seconds: a file replaced in the same second as the last
# build looks up to date. Re-touch every source whose content changed since then.
stamp="$WS/build/check.sources"
sources=$(cd "$WS" && find include tb rtl tests CMakeLists.txt -type f 2>/dev/null | LC_ALL=C sort |
  while read -r f; do cksum "$f"; done)
if [ -f "$stamp" ]; then
  changed=$(printf '%s\n' "$sources" | grep -v -x -F -f "$stamp" | awk '{print $3}')
  if [ -n "$changed" ]; then
    sleep 1
    (cd "$WS" && printf '%s\n' "$changed" | while read -r f; do touch "$f"; done)
  fi
fi
log="$WS/build/check.log"
printf '%sbuilding the checks of stages 1 to %s...%s\n' "$D" "$STAGE" "$N"
# Unix Makefiles for a new build directory: the build below relies on make's -k.
gen=()
[ -f "$CHECK_BUILD/CMakeCache.txt" ] || gen=(-G "Unix Makefiles")
if ! cmake -S "$WS/tests" -B "$CHECK_BUILD" ${gen[@]+"${gen[@]}"} -DVTB_STAGE="$STAGE" \
    -DCMAKE_BUILD_TYPE=Debug -DCMAKE_CXX_COMPILER="$CXX" >"$log" 2>&1; then
  printf '%s✗ configure: the checks could not be set up%s\n' "$R" "$N"
  grep -E -A6 'Error|error' "$log" | head -40
  exit 1
fi
# -k: one target that doesn't compile must not stop the others from being checked.
if ! cmake --build "$CHECK_BUILD" -j "$(jobs)" -- -k >>"$log" 2>&1; then
  printf '%sSome checks do not compile yet; the first errors (]d in nvim jumps to them):%s\n' "$Y" "$N"
  grep -E '(error|Error)[: ]' "$log" | grep -v -E '^make|^gmake|Error [0-9]+$|ninja: build stopped' |
    sed -e "s#$WS/##g" | awk '!seen[$0]++' | head -20
  echo
fi
[ -e "$WS/compile_commands.json" ] || [ -L "$WS/compile_commands.json" ] ||
  ln -s build/check/compile_commands.json "$WS/compile_commands.json" 2>/dev/null || true
printf '%s\n' "$sources" >"$stamp"

# ---- run them ---------------------------------------------------------------------------
passed=0 failed=0
report() {  # report <name> <ok 0|1> <first line of the failure> <detail file>
  if [ "$2" = 0 ]; then
    printf '%s✓ %s%s\n' "$G" "$1" "$N"
    passed=$((passed + 1))
  else
    printf '%s✗ %s: %s%s\n' "$R" "$1" "$3" "$N"
    [ -s "$4" ] && sed -e 's/^/    /' "$4" | head -40
    failed=$((failed + 1))
  fi
}

labels="^stage[1-$STAGE]\$"
names=$(ctest --test-dir "$CHECK_BUILD" -N -L "$labels" 2>/dev/null |
  sed -n -E 's/^ *Test +#[0-9]+: (.*)$/\1/p')
out="$WS/build/check.out"
for name in $names; do
  re=$(printf '%s' "$name" | sed 's/[.]/\\./g')
  ctest --test-dir "$CHECK_BUILD" -R "^$re\$" --output-on-failure >"$out" 2>&1
  status=$?
  if [ "$status" = 0 ]; then
    report "$name" 0 "" ""
    continue
  fi
  detail="$out.detail"
  # Keep the test's own output: drop ctest's framing lines.
  sed -E -e '/^(Test project|Constructing|Checking test dependency|Updating test list|Test command:|Working Directory:|Environment variables:|Test timeout|Start testing|End testing|Total Test time|Errors while running CTest|The following tests FAILED|[0-9]+% tests passed|[[:space:]]+[0-9]+ - )/d' \
    -e '/^ *Start +[0-9]+:/d' -e '/^ *[0-9]+\/[0-9]+ Test +#/d' -e '/^ *[0-9]+: Test (command|timeout)/d' \
    -e '/^Label Time Summary:/d' -e '/^ *stage[0-9]+ += /d' \
    -e 's/^[0-9]+: //' -e '/^$/d' -e "s#$WS/##g" "$out" >"$detail"
  if grep -q -E 'Could not find executable|Not Run' "$out"; then
    report "$name" 1 "doesn't compile yet (the errors are above)" /dev/null
  elif grep -q -E '\*\*\*Timeout' "$out"; then
    report "$name" 1 "timed out (a loop that never ends?)" "$detail"
  elif grep -q -E 'SEGFAULT|Subprocess aborted|Exception: ' "$out"; then
    report "$name" 1 "crashed" "$detail"
  else
    # A harness line (✗ ...) if there is one, else the last thing the test said.
    first=$(grep -E '^ *✗ ' "$detail" | head -1 | sed -e 's/^ *✗ //')
    [ -n "$first" ] || first=$(grep -v -E '^ *$' "$detail" | tail -1 | sed -e 's/^ *//')
    report "$name" 1 "${first:-failed}" "$detail"
  fi
done
[ -n "$names" ] || { printf '%s✗ no checks were found for stage %s%s\n' "$R" "$STAGE" "$N"; failed=1; }

# ---- your own CMakeLists.txt -------------------------------------------------------------
own_targets=()
[ "$STAGE" -ge 2 ] && own_targets+=("s2.own_cmake fifo_tb")
[ "$STAGE" -ge 5 ] && own_targets+=("s5.own_cmake tb_dpi")
[ "$STAGE" -ge 6 ] && own_targets+=("s6.own_cmake systolic_tb")
if [ ${#own_targets[@]} -gt 0 ]; then
  detail="$WS/build/own.log"
  configured=0
  gen=()
  [ -f "$OWN_BUILD/CMakeCache.txt" ] || gen=(-G "Unix Makefiles")
  cmake -S "$WS" -B "$OWN_BUILD" ${gen[@]+"${gen[@]}"} -DCMAKE_CXX_COMPILER="$CXX" >"$detail" 2>&1 &&
    configured=1
  for entry in "${own_targets[@]}"; do
    name=${entry% *} target=${entry#* }
    if [ "$configured" = 0 ]; then
      grep -E -A4 'Error|error' "$detail" | sed -e "s#$WS/##g" | head -15 >"$detail.short"
      report "$name" 1 "your CMakeLists.txt doesn't configure" "$detail.short"
    elif ! rm -f "$OWN_BUILD/$target" ||
      ! cmake --build "$OWN_BUILD" -j "$(jobs)" --target "$target" >"$detail.build" 2>&1 ||
      [ ! -x "$OWN_BUILD/$target" ]; then
      grep -E 'error|Error' "$detail.build" | sed -e "s#$WS/##g" | head -15 >"$detail.short"
      report "$name" 1 "target $target doesn't build from your CMakeLists.txt" "$detail.short"
    elif [ "$target" = tb_dpi ] && ! (cd "$OWN_BUILD" && ./tb_dpi) >"$detail.run" 2>&1; then
      report "$name" 1 "your build of tb_dpi runs, but fails" "$detail.run"
    else
      report "$name" 0 "" ""
    fi
  done
fi
echo
if [ "$failed" = 0 ]; then
  printf '%s✓ all %s checks of stages 1 to %s pass%s\n' "$G" "$passed" "$STAGE" "$N"
  exit 0
fi
printf '%s%s of %s checks passing%s\n' "$D" "$passed" "$((passed + failed))" "$N"
exit 1

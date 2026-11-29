#!/usr/bin/env bash
# Builds and runs the checks of stages 1..N of the haskell-lang project.
# Each tests/StageNN*.hs is its own program, so a stage that doesn't compile
# yet doesn't stop the stages before it from reporting.
set -u
ws="${LEARN_WORKSPACE:-$PWD}"
stage="${LEARN_STAGE:?LEARN_STAGE is not set: run this via learn check}"
cd "$ws" || exit 2

toolchain_missing() {
  echo "✗ toolchain: $1"
  echo "    $2"
  exit 127 # learn's code for "the checker couldn't run"
}

command -v ghc >/dev/null 2>&1 ||
  toolchain_missing "ghc not found" \
    "Install GHC 9.10 or newer: brew install ghc (or ghcup install ghc 9.14.1)"
version="$(ghc --numeric-version)"
major="${version%%.*}"
minor="${version#*.}"
minor="${minor%%.*}"
if [ "$major" -lt 9 ] || { [ "$major" -eq 9 ] && [ "$minor" -lt 10 ]; }; then
  toolchain_missing "GHC $version is too old" \
    "The project is GHC2024, which needs GHC 9.10 or newer: ghcup install ghc 9.14.1"
fi
command -v perl >/dev/null 2>&1 ||
  toolchain_missing "perl not found" "The checks use perl for their time limit."

mkdir -p build/obj build/bin build/tmp
flags=(--make -v0 -O0 -XGHC2024 -isrc -itests -outputdir build/obj
  -fdiagnostics-color=never)
run_limit=300
failed=0
mini_tried=0

# Prints GHC's first errors with workspace paths shortened.
show_errors() {
  sed -e "s|$ws/||g" "$1" | head -40 | sed 's/^/    /'
}

compile() { # name output source [ghc flags...]
  local name="$1" out="$2" src="$3"
  shift 3
  if ghc "${flags[@]}" "$@" -o "$out" "$src" >build/ghc.log 2>&1; then
    return 0
  fi
  echo "✗ $name builds: your code doesn't compile yet"
  echo "    The README's \"Your task\" lists what this stage adds. GHC says:"
  show_errors build/ghc.log
  echo
  failed=1
  return 1
}

for n in $(seq 1 "$stage"); do
  nn="$(printf '%02d' "$n")"
  if [ "$n" -ge 5 ] && [ "$mini_tried" -eq 0 ] && [ -f app/Main.hs ]; then
    mini_tried=1
    rm -f build/bin/mini
    compile "app/Main.hs (the mini REPL)" build/bin/mini app/Main.hs
  fi
  for test in tests/Stage"$nn"*.hs; do
    [ -f "$test" ] || continue
    module="$(basename "$test" .hs)"
    compile "$test" "build/bin/$module" "$test" -main-is "$module" || continue
    MINI_BIN="$ws/build/bin/mini" perl -e 'alarm shift; exec @ARGV' "$run_limit" \
      "build/bin/$module"
    status=$?
    if [ "$status" -eq 142 ]; then
      echo "✗ $module: took longer than ${run_limit}s; is something looping forever?"
      echo
    fi
    [ "$status" -eq 0 ] || failed=1
  done
done

if [ "$failed" -eq 0 ]; then
  echo "All checks of stages 1 to $stage pass."
  exit 0
fi
echo "Not all checks pass yet: fix the first ✗ above, then check again."
exit 1

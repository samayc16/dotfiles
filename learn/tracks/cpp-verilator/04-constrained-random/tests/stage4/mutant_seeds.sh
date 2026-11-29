#!/usr/bin/env bash
# Stage 4: a mutant must fail, with a mismatch line, for seeds 1, 2 and 3.
tb=$1
for s in 1 2 3; do
  out=$("$tb" "+seed=$s" 2>&1)
  status=$?
  if [ "$status" != 1 ] || ! printf '%s\n' "$out" | grep -Eq '^  cycle [0-9]+: expected '; then
    echo "  ✗ seed $s: the testbench passed (or crashed) on the mutant: exit $status"
    printf '%s\n' "$out" | head -30
    exit 1
  fi
  echo "  ✓ seed $s caught it"
done

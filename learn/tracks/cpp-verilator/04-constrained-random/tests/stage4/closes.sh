#!/usr/bin/env bash
# Stage 4: seeds 1 to 5 must each pass with coverage closed within 20 000 cycles.
tb=$1
bad=0
for s in 1 2 3 4 5; do
  out=$("$tb" "+seed=$s" 2>&1)
  status=$?
  line=$(printf '%s\n' "$out" | grep -E '^seed [0-9]+ cycles [0-9]+' | head -1)
  cycles=$(printf '%s\n' "$line" | awk '{print $4}')
  if [ "$status" != 0 ]; then
    echo "  ✗ seed $s: exit status $status"; bad=1
  elif ! printf '%s\n' "$out" | grep -q '^coverage: 100.0% of 18 bins'; then
    echo "  ✗ seed $s: coverage did not close"; bad=1
  elif ! printf '%s\n' "$out" | grep -Eq '^scoreboard: [0-9]+ checks, 0 mismatches'; then
    echo "  ✗ seed $s: scoreboard line missing or not clean"; bad=1
  elif [ -z "$cycles" ] || [ "$cycles" -gt 20000 ]; then
    echo "  ✗ seed $s: no 'seed N cycles M' line, or more than 20000 cycles"; bad=1
  else
    echo "  ✓ seed $s: closed in $cycles cycles"
  fi
  [ "$bad" = 1 ] && { printf '%s\n' "$out" | head -30; exit 1; }
done
exit 0

#!/usr/bin/env bash
# expect.sh [options] -- command args...
# Runs the command and checks its exit status and output; prints what didn't hold.
#   --exit N         the exit status must be N (default 0)
#   --fail           the exit status must be nonzero (and not a crash by signal)
#   --grep RE        the output must match the extended regex RE (repeatable)
#   --no-grep RE     the output must not match RE (repeatable)
#   --nonempty FILE  FILE must exist and be non-empty afterwards
set -u
want_exit=0 want_fail=0 greps=() nogreps=() files=()
while [ $# -gt 0 ]; do
  case "$1" in
    --exit) want_exit=$2; shift 2 ;;
    --fail) want_fail=1; shift ;;
    --grep) greps+=("$2"); shift 2 ;;
    --no-grep) nogreps+=("$2"); shift 2 ;;
    --nonempty) files+=("$2"); shift 2 ;;
    --) shift; break ;;
    *) echo "expect.sh: unknown option $1" >&2; exit 2 ;;
  esac
done
for f in ${files[@]+"${files[@]}"}; do rm -f "$f"; done
out=$("$@" 2>&1)
status=$?
printf '%s\n' "$out" | head -60
bad=0
if [ "$want_fail" = 1 ]; then
  if [ "$status" -eq 0 ]; then echo "  ✗ expected a failing exit status, got 0"; bad=1; fi
  if [ "$status" -gt 128 ]; then echo "  ✗ crashed (signal $((status - 128))) instead of failing cleanly"; bad=1; fi
elif [ "$status" -ne "$want_exit" ]; then
  echo "  ✗ exit status $status, expected $want_exit"; bad=1
fi
for re in ${greps[@]+"${greps[@]}"}; do
  printf '%s\n' "$out" | grep -Eq -- "$re" || { echo "  ✗ output has no line matching /$re/"; bad=1; }
done
for re in ${nogreps[@]+"${nogreps[@]}"}; do
  if printf '%s\n' "$out" | grep -Eq -- "$re"; then echo "  ✗ output must not match /$re/"; bad=1; fi
done
for f in ${files[@]+"${files[@]}"}; do
  [ -s "$f" ] || { echo "  ✗ $f is missing or empty"; bad=1; }
done
exit "$bad"

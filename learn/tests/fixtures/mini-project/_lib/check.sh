#!/usr/bin/env bash
# The mini track's check: the tests of stages 1..LEARN_STAGE, run from the workspace.
set -u
: "${LEARN_STAGE:?run me through learn check}"
status=0
for ((n = 1; n <= LEARN_STAGE; n++)); do
  bash "tests/stage$n.sh" || status=1
done
exit "$status"

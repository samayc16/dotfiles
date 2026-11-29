#!/usr/bin/env bash
# Runs the checks of stages 1..N: see _lib/run-stages.sh.
exec bash "${LEARN_TRACK_DIR:?run this via: learn check}/_lib/run-stages.sh"

#!/usr/bin/env bash
# Stage 2: runs the checks of stages 1 to 2 (the shared script does the work).
exec bash "$LEARN_TRACK_DIR/_lib/check.sh"

#!/usr/bin/env bash
# Stage 5: runs the checks of stages 1 to 5 (the shared script does the work).
exec bash "$LEARN_TRACK_DIR/_lib/check.sh"

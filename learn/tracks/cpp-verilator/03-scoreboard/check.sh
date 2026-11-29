#!/usr/bin/env bash
# Stage 3: runs the checks of stages 1 to 3 (the shared script does the work).
exec bash "$LEARN_TRACK_DIR/_lib/check.sh"

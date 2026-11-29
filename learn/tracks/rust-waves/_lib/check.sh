#!/usr/bin/env bash
# rust-waves: find a Rust toolchain, then hand over to wavescheck.py, which runs the checks of
# stages 1..N and prints one ✓/✗ line per check.
#
# Contract (learn CLI): cwd = workspace; LEARN_WORKSPACE, LEARN_EXERCISE_DIR, LEARN_TRACK_DIR,
# LEARN_STAGE, LEARN_HOME. Exit 0 = every check passed; 127 = no usable toolchain.
set -euo pipefail
LIB="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
MIN_RUST="1.88" # let chains in edition 2024

if ! command -v cargo >/dev/null; then
  # Non-interactive shells (an editor, a CI step) often lack cargo on PATH: Homebrew's rustup
  # is keg-only, and rustup-init puts its proxies in ~/.cargo/bin.
  for dir in "$HOME/.cargo/bin" /opt/homebrew/opt/rustup/bin /usr/local/opt/rustup/bin; do
    if [[ -x "$dir/cargo" ]]; then
      PATH="$dir:$PATH"
      break
    fi
  done
fi
if ! command -v cargo >/dev/null && command -v rustup >/dev/null; then
  # The toolchain's own bin directory holds both cargo and rustc. (`rustup run stable cargo`
  # is not enough with some rustup builds: cargo then can't find rustc.)
  if found="$(rustup which cargo 2>/dev/null)"; then
    PATH="$(dirname "$found"):$PATH"
  fi
fi
if ! command -v cargo >/dev/null || ! command -v rustc >/dev/null; then
  echo "✗ cargo not found. Install Rust with rustup: on macOS \`brew install rustup\`" \
    "then \`rustup default stable\`; on Linux see https://rustup.rs. If it is installed," \
    "this shell can't see it: put ~/.cargo/bin (or /opt/homebrew/opt/rustup/bin) on PATH."
  exit 127 # learn's "the checker couldn't run" code: not counted against the learner
fi

version="$(rustc --version | awk '{print $2}')"
if [[ "$(printf '%s\n%s\n' "$MIN_RUST" "${version%%-*}" | sort -t. -k1,1n -k2,2n -k3,3n | head -1)" != "$MIN_RUST" ]]; then
  echo "✗ Rust $version is too old: these checks need $MIN_RUST or newer (\`rustup update stable\`)"
  exit 127
fi
exec python3 -I "$LIB/wavescheck.py"

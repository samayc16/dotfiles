#!/usr/bin/env bash
# Stage 4: a seed is a test case: the same seed prints the same thing, another seed doesn't.
tb=$1
a=$("$tb" +seed=42 2>&1)
b=$("$tb" +seed=42 2>&1)
c=$("$tb" +seed=0x2a 2>&1)
d=$("$tb" +seed=43 2>&1)
hash() { printf '%s\n' "$1" | sed -n -E 's/^seed [0-9]+ cycles [0-9]+ stimulus hash (0x[0-9a-f]{16})$/\1/p'; }
bad=0
[ -n "$(hash "$a")" ] || { echo "  ✗ no line 'seed <s> cycles <n> stimulus hash 0x<16 hex digits>'"; bad=1; }
[ "$a" = "$b" ] || { echo "  ✗ two runs with +seed=42 printed different output"; bad=1; }
[ "$a" = "$c" ] || { echo "  ✗ +seed=0x2a must behave exactly like +seed=42"; bad=1; }
[ "$(hash "$a")" != "$(hash "$d")" ] || { echo "  ✗ +seed=43 printed the same stimulus hash as +seed=42"; bad=1; }
[ "$bad" = 0 ] && echo "  ✓ +seed=42 twice, +seed=0x2a and +seed=43 behave as they should"
[ "$bad" = 0 ] || printf '%s\n' "$a" | head -5
exit "$bad"

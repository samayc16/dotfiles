. tests/assert.sh
. lib/calc.sh
check s1.add "$(add 2 3)" 5
exit "$failed"

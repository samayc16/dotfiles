. tests/assert.sh
. lib/calc.sh
. lib/mul.sh
check s2.mul "$(mul 4 5)" 20
exit "$failed"

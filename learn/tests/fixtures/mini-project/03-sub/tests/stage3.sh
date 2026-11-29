. tests/assert.sh
. lib/calc.sh
check s3.sub "$(sub 9 4 2>/dev/null)" 5
exit "$failed"

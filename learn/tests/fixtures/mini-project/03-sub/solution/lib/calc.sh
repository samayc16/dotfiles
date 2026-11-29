# add A B: print A + B
add() {
  echo $(($1 + $2))
}

# sub A B: print A - B
sub() {
  echo $(($1 - $2))
}

# check NAME GOT WANT: one line per check, as PROJECT-TRACKS.md asks.
failed=0
check() {
  if [ "$2" = "$3" ]; then
    echo "✓ $1"
  else
    echo "✗ $1: got '$2', want '$3'"
    failed=1
  fi
}

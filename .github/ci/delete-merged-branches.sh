#!/usr/bin/env bash
# After a push to main (delete-merged-branches.yml): deletes each branch whose newest commit this
# push brought to main, i.e. a branch merged without a pull request (fast-forwarded, or merged
# locally and pushed). GitHub deletes a pull request's branch itself ("Automatically delete head
# branches" is on). Kept: a branch with commits main doesn't have, and a branch that only starts
# from main, whose newest commit was already on main before this push.
#
#   BEFORE  main before the push (github.event.before: zeros when main is new)
#   AFTER   main after it
set -euo pipefail
: "${BEFORE:?}" "${AFTER:?}"

git fetch -q --prune origin '+refs/heads/*:refs/remotes/origin/*'
if git cat-file -e "$BEFORE^{commit}" 2>/dev/null; then
  merged="$(git rev-list "$BEFORE..$AFTER")"
else # main is new, or a forced push left its old tip behind: only branches at the new tip
  merged="$AFTER"
fi

failed=0
while read -r branch tip; do
  [[ "$branch" == main || "$branch" == HEAD ]] && continue
  grep -qxF "$tip" <<<"$merged" || continue
  if git push -q origin --delete "$branch" 2>/dev/null; then
    echo "deleted $branch (merged at ${tip:0:7})"
  else
    echo "::warning::could not delete $branch (merged at ${tip:0:7})"
    failed=1
  fi
done < <(git for-each-ref --format='%(refname:lstrip=3) %(objectname)' refs/remotes/origin)
exit "$failed"

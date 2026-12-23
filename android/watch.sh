#!/bin/bash
# Waits for this branch's newest build; its failure is this script's failure.
R=$(git remote get-url origin | sed -E 's#.*github.com[:/]##; s#\.git$##')
SHA=$(git rev-parse HEAD)
for _ in $(seq 20); do
	ID=$(gh run list -R "$R" --workflow android.yml --commit "$SHA" --limit 1 --json databaseId --jq '.[0].databaseId')
	[ -n "$ID" ] && break
	sleep 2
done
[ -n "$ID" ] || { echo "no build for $SHA"; exit 1; }
gh run watch "$ID" -R "$R" --exit-status --interval 5 >/dev/null 2>&1
OK=$?
echo "run $ID: $([ $OK = 0 ] && echo built || echo FAILED)"
[ $OK = 0 ] || gh run view "$ID" -R "$R" --log-failed | cut -f3- | sed -E 's/^[0-9TZ:.-]+ //; s/\x1b\[[0-9;]*m//g' | grep -E "error|panicked|assert" -A12 | head -60
exit $OK

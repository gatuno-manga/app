#!/usr/bin/env bash
# Waits for an artifact another job of this workflow run uploads, and downloads it. CI only.
# usage: await-run-artifact.sh <artifact> <name of the job that uploads it> <directory>
# `needs` would start this job only when the other one has ended; here the emulator boots meanwhile.
# Fails when the other job ended without the artifact. Needs GH_TOKEN with `actions: read`.
set -uo pipefail
artifact="$1" job="$2" directory="$3"
run="repos/$GITHUB_REPOSITORY/actions/runs/$GITHUB_RUN_ID"

uploaded() { [ "$(gh api "$run/artifacts?name=$artifact" --jq .total_count)" -gt 0 ] 2>/dev/null; }

# An API error is not an answer: the next look asks again, and the job has a time limit.
for ((look = 0; ; look++)); do
    uploaded && break
    # Every sixth look: the token has 1000 requests an hour for the whole repository.
    if ((look % 6 == 5)); then
        ended="$(gh api "$run/jobs?per_page=100" --jq ".jobs[] | select(.name == \"$job\") | .conclusion // empty")"
        if [ -n "$ended" ] && ! uploaded; then
            echo "::error::$job ended as $ended without $artifact: no test ran."
            exit 1
        fi
    fi
    sleep 10
done
echo "$artifact is there after $SECONDS s."
gh run download "$GITHUB_RUN_ID" --repo "$GITHUB_REPOSITORY" --name "$artifact" --dir "$directory"

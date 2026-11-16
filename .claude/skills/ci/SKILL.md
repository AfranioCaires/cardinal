---
name: ci
description: Show the status of the latest GitHub Actions run on main (or of a given run id), and on failure find the cause.
argument-hint: "[run id]"
allowed-tools:
  - "Bash(gh run list:*)"
  - "Bash(gh run view:*)"
  - "Bash(gh release list:*)"
---

1. Find the run: the id in "$ARGUMENTS", or else the latest run on main (`gh run list --branch main --limit 1`).
2. Show `gh run view <id>`: each job's result, plus the release it published, if any (`gh release list --limit 1`).
3. If the run is still in progress, say so and stop.
4. If it failed, delegate to the `ci-doctor` agent with the run id. Report the root cause and the fix it proposes.

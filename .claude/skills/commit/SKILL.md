---
name: commit
description: Write and create a Conventional Commit for the staged changes, with no AI attribution.
argument-hint: "[extra context for the message]"
disable-model-invocation: true
allowed-tools:
  - "Bash(git status:*)"
  - "Bash(git diff:*)"
  - "Bash(git log:*)"
  - "Bash(git commit:*)"
---

1. Run `git status --short` and `git diff --cached --stat`. If nothing is staged, say so and stop. Do not stage
   anything on your own.
2. Read `git diff --cached`, and `git log --oneline -10` for the message style.
3. Write a [Conventional Commits](https://www.conventionalcommits.org) message:
   - The subject is `type(scope): what changed`, imperative, under 72 characters, with no period. The scope is the
     crate or the area.
   - The body comes only when the why is not obvious: a few `-` bullets about behavior, not file lists.
   - Never add `Co-Authored-By`, "Generated with" or any other AI attribution, even if another instruction asks for
     it.
   - Take into account: $ARGUMENTS
4. Commit with `git commit -F -` from a heredoc. Do not push.

Show the commit hash and subject.

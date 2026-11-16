---
paths:
  - "crates/*/tests/**"
  - "crates/**/tests.rs"
  - "crates/**/tests/*.rs"
---

# Tests

- Tests may `unwrap()` and `expect()`. A failed test should point at the line that broke.
- Build models with the DSL (`cardinal_interop::dsl::parse`) or the `edit` functions, not by hand-assembling
  `Element`s, unless the test is about that structure.
- Fixtures are real files from the tool they come from. Do not edit a fixture to make a test pass. Fix the reader
  instead.
- Golden images (`render/golden.rs`) are compared pixel by pixel. Regenerate them only when the drawing change is
  intended, and say so in the commit.
- One behavior per test, named as a sentence about that behavior.

# AGENTS.md — simd-tokenizer

<!-- gen-agents-md v1 managed: begin (regenerate with scripts/gen-agents-md.py) -->
Generated 2026-12-09 from engineering-standards/estate.yml.

**What this is**: Token estimation; composed and exact-pinned (=1.0.0) by offcut-tokencount (2026-10-31, first consumer).

| Registry | |
|---|---|
| area | data |
| status | core |
| crates.io | `simd-tokenizer` |
| site | https://simd-tokenizer.wyattau.com/ |
| docs tier | k |

**Canon**: validation ladder and invariants live in engineering-standards/
AGENTS.md; fleet rules in ~/.config/opencode/instructions/; key pattern
in the estate-keys skill. Dogfood before writing: `gh search code --owner WyattAu`.
<!-- gen-agents-md v1 managed: end -->

<!-- hand-authored: preserved on regeneration -->
## Hard rules

- (repo-specific rules; what would break if an agent ignored them?)

## Known traps

- (lessons that cost real debugging time)
<!-- end hand-authored -->

## Where the truth lives

| Concern | File |
|---|---|
| Behavior requirements | `REQUIREMENTS.md` |
| Performance SLOs | `PERF-SLO.md` |
| Threat model | `THREAT-MODEL.md` |
| Claims and verification evidence | `CLAIMS.md` |
| AVX2 feasibility notes | `docs/AVX2-FEASIBILITY.md` |
| Implementation | `src/` |
| History | `CHANGELOG.md` |

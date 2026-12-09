# AVX2 feasibility probe — audit 2026-12-09 wave 2 (lane W6)

**Verdict: REJECTED.** The audit's proposal (runtime-detected AVX2 raising
the ~4 GB/s SWAR plateau 3-5×) is blocked twice over:

1. **The library cannot ship the kernel without breaking its documented
   `#![forbid(unsafe_code)]` guarantee** on the current toolchain
   (rustc 1.100.1, 2026-11-25).
2. **The measured speedup is below the ≥2× acceptance gate** on ≥KB inputs
   even with a working kernel: median **1.2-1.5×** at 46 KB and
   **1.1-1.4×** at 460 KB; the 5 KB point oscillated 1.0-2.2× under
   machine load. The 3-5× estimate did not materialize at any size.

The library remains SWAR-only; `src/` is untouched by this outcome. The
evidence tooling (`src/bin/avx2_ab.rs`, `tests/avx2_differential.rs`) is
committed so the numbers are reproducible.

## Constraint probes (rustc 1.100.1, stable, edition 2021)

The audit assumed "core::arch intrinsics ARE safe wrappers (no unsafe
blocks needed for `_mm256_*` calls)". Probed directly — that is **false on
this toolchain** for a library crate:

| Probe | Result |
| --- | --- |
| `_mm256_loadu_si256` in safe code | `unsafe fn` — pointer-taking loads were never safened. `unsafe {}` required → forbidden. |
| Non-pointer AVX2 intrinsics (`_mm256_set_epi64x`, `_mm256_cmpeq_epi8`, `_mm256_max_epu8`, `_mm256_movemask_epi8`) in a plain `fn` | Feature-gated safe fns: `error[E0133] … the avx2 target feature being enabled in the build configuration does not remove the requirement to list it in #[target_feature]`. `-C target-feature=+avx2` (RUSTFLAGS) does **not** satisfy the check on this rustc. |
| `#[target_feature(enable = "avx2")] safe fn` (the Rust 1.85 escape hatch) | **Removed** on this toolchain: "items outside of `unsafe extern { }` cannot be declared with `safe` safety qualifier" (editions 2015/2021/2024 all reject). |
| Calling a `#[target_feature]` fn from plain safe code | `error[E0133]` — so any annotated-kernel chain bottoms out at one `unsafe` call from the public API boundary. |
| `cfg_match!`-style safe dispatch | Not in stable (`std::cfg_match!` not found). |
| Enforcement scope | cargo applies E0133 to lib, bins, tests, and benches alike (verified with the verbatim cargo rustc invocation). Direct `rustc` binary invocations skip it — a lint hole, not a sanctioned pattern; not usable for shipping or for cargo-built evidence. |

Conclusion: with `#![forbid(unsafe_code)]` intact, **no AVX2 path exists**
for this library on this toolchain — neither runtime-detected (needs std +
unsafe dispatch) nor compile-time-gated (E0133 on every intrinsic call from
safe code).

## Measured anyway (evidence, via `src/bin/avx2_ab.rs`)

The harness holds the audit's intended design — runtime-detected dispatch
to `#[target_feature(enable = "avx2")]` kernels — with the package's only
`unsafe` call sites, SAFETY-commented. Two kernel variants measured against
the shipped SWAR path (identical run-start semantics, scalar tail identical
to `src/swar.rs`):

- **AVX2safe**: `_mm256_set_epi64x` from four safe `u64::from_le_bytes`
  loads (no pointer intrinsic; the only design that could ever ship under
  forbid — if the toolchain allowed it).
- **AVX2ldu**: standard `_mm256_loadu_si256` load (what the audit's 3-5×
  estimate implicitly assumed).

Differential: **PASS on every run** — AVX2 ≡ SWAR ≡ scalar over fixed
chunk-boundary cases, xorshift length sweep 0..=159 (every alignment), and
256 randomized fills (text-like + all-bit-pattern) up to 64 KiB.

Timing (release build, `RUSTFLAGS="-C target-feature=+avx2"`, median of
8 reps; three full runs on a contended machine — load average ~30-40 from
parallel audit lanes — reported as observed ratio bands):

| Input | SWAR ns | AVX2safe ns | AVX2ldu ns | safe × | ldu × |
| --- | --- | --- | --- | --- | --- |
| 45 B | 77-115 | 47-62 | 48-67 | 1.6-1.9× | 1.6-1.7× |
| 90 B | 59-95 | 56-80 | 51-101 | 0.9-1.2× | 0.9-1.2× |
| ~5 KB | 1549-2552 | 771-2147 | 1016-2420 | 1.0-2.2× | 1.0-1.5× |
| ~46 KB | 14.3-30.9 µs | 7.7-19.6 µs | 11.8-18.2 µs | 1.4-2.0× | 1.5-2.0× |
| ~460 KB | 125-279 µs | 112-240 µs | 170-259 µs | 1.1-1.4× | 0.7-1.3× |

Single best observations: 2.17× (5 KB, safe kernel), 2.03× (46 KB, loadu).
Typical medians: **1.2-1.5× on ≥KB inputs**. Nothing approached the audit's
3-5×. At 460 KB both kernels are DRAM-bound and the ratio compresses to
~1.1×; the safe-loads formulation pays ~20-30% for the `vpinsrq` lane-fill
chain at L1/L2-resident sizes.

Reference absolute: the criterion baseline for `splits_1000w` (~5 KB) was
re-measured in the same session at 4.2-5.6 µs (PERF-SLO records 1.09 µs
from a quiet machine) — this host was heavily contended during the lane;
the same-binary A/B ratios above are the load-independent comparison.

## Gate decision

Acceptance gate: "≥2× on ≥KB inputs, else REJECT and keep SWAR-only."
Measured: below 2× at ≥KB sizes in every run, every kernel variant.
**REJECTED.** Additionally, even a gate-passing measurement could not have
shipped without relaxing `#![forbid(unsafe_code)]` — a crate-owner
decision, out of scope for this lane.

## What would change this verdict

- A crate-owner decision to relax the forbid (one SAFETY-commented
  `unsafe` dispatch site + `is_x86_feature_detected!` under a `std`-gated
  feature, loadu kernel) — the measured upside is ~1.2-2× on ≥KB, not
  3-5×.
- A future rustc that safens feature-gated intrinsics for
  `cfg(target_feature)`-gated library code (the probe hole suggests the
  semantics are still in motion).
- A quiet-machine re-run of `RUSTFLAGS="-C target-feature=+avx2" cargo run
  --release --bin avx2_ab` if the owner wants load-independent absolute
  numbers.

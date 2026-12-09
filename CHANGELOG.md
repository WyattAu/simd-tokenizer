# Changelog

All notable changes to this project are documented here. Format: [Keep a
Changelog](https://keepachangelog.com/): versions follow [semver](https://semver.org).

## [Unreleased]

### Rejected: AVX2 fast path (audit 2026-12-09 wave 2)

- Probed and measured an AVX2 whitespace-split kernel against the SWAR
  path; **rejected on two independent grounds**, see
  [docs/AVX2-FEASIBILITY.md](docs/AVX2-FEASIBILITY.md):
  1. On rustc 1.100.1 no AVX2 intrinsic call is reachable from safe library
     code — `#![forbid(unsafe_code)]` cannot be kept intact.
  2. Measured speedup on ≥KB inputs was **1.2-1.5×** (median), below the
     ≥2× acceptance gate and far below the audit's 3-5× estimate.
- Evidence tooling (no library changes): `src/bin/avx2_ab.rs` —
  differential AVX2 ≡ SWAR ≡ scalar prover + side-by-side timing harness
  (contains the package's only `unsafe`, in the harness, not the library);
  `tests/avx2_differential.rs` — wires the differential suite into
  `cargo test` (active under `RUSTFLAGS="-C target-feature=+avx2"`).

## [0.1.2] - 2026-09-12

### Added

- **Claims proof-back** ([CLAIMS.md](CLAIMS.md)): every numeric performance
  claim in README/PERF-SLO mapped to its proof artifact.
- `tests/zero_alloc_count.rs`: counting-allocator proof of the
  "0 allocations per `count`" claim (previously code-reading only): delta =
  0 over repeated `count`/`count_splits` on small, large, and
  boundary-shaped inputs.
- `benches/iai_hot_path.rs`: iai-callgrind instruction gate for the SWAR
  hot loop: `count` at 100/1000 words, `count_splits` at 1000 words
  (10 814 instructions per ~4.5 KB scan; CI-gated, needs valgrind to run
  locally).

### Changed

- PERF-SLO.md allocation profile upgraded from "code reading" to "proven"
  with test references.

## [0.1.1] - 2026-09-08

### Added
- `o200k_base` encoding behind the existing `tiktoken` feature:
  `TiktokenCounter::o200k()` and
  `TokenEstimator::try_new_tiktoken_o200k()`. `TiktokenCounter::new` still
  loads `cl100k_base`.
- Feature-gated `cl100k_base` / `o200k_base` benchmark groups in the
  criterion bench (`tiktoken/cl100k_*`, `tiktoken/o200k_*`).
- `no_std` support (carried over from `Unreleased`): the SWAR estimator
  builds core-only with `--no-default-features` (thumbv7em-none-eabihf
  passes `cargo check`). New `std` feature (no-op today); the `tiktoken`
  feature implies `std` since tiktoken-rs is std-bound.

### Changed
- `TiktokenCounter::count` now uses `CoreBPE::encode_ordinary` instead of
  `encode_with_special_tokens`: special-token strings (`<|endoftext|>` and
  friends) in the input are counted as ordinary text. Counts for text
  without special-token strings are unchanged.
- `TokenEstimator::backend_name` now delegates to the wrapped counter, so an
  o200k-backed estimator reports `tiktoken(o200k_base)`.

### Fixed
- `cargo test` / `cargo clippy --all-targets` with default features failed
  to compile the `swar` unit tests under `no_std` (CI never caught it because
  it builds with `--all-features`).

## [1.0.0] - 2026-10-29

### Declared stable

First 1.0. `simd-tokenizer` estimates production token counts; this release commits the SWAR whitespace scan, the estimator surface, and the optional exact-tiktoken backend selection as API-stable.

### Guarantees from here on

- Breaking changes to public items require a minor bump plus a `#[deprecated]`
  window of at least one minor release.
- MSRV bumps are minor releases, not patch releases.
- `#![deny(missing_docs)]` and `#![forbid(unsafe_code)]` are enforced.
- The SWAR estimator is deterministic: identical input yields identical counts on any 1.x release.

### Explicitly not guaranteed

- Estimator and exact-tiktoken counts are different by design; which one you get stays governed by the feature flag, never by a patch release.

## [0.1.0] - 2026-09-04

### Added
- SWAR-accelerated whitespace token estimator with exact-count fallback.
- Published to crates.io (2026-09-04).

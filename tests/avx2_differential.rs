//! Differential AVX2-vs-SWAR coverage wired into `cargo test`
//! (audit 2026-12-09 wave 2).
//!
//! The AVX2 reference kernel lives in the `avx2_ab` binary (see its header
//! for why it cannot live in the library under `#![forbid(unsafe_code)]`).
//! This integration test executes that binary's differential phase and
//! fails if any input diverges.
//!
//! - Default build: the binary prints `DIFFERENTIAL SKIPPED` (kernel
//!   compiled out) and the test passes trivially.
//! - `RUSTFLAGS="-C target-feature=+avx2"` build: the binary runs the full
//!   differential suite (fixed chunk-boundary cases, xorshift length sweep
//!   0..=159, randomized text and all-bit-pattern fills up to 64 KiB)
//!   against the library SWAR dispatch and the scalar reference, printing
//!   `DIFFERENTIAL PASS`.

// Spawning a child process is not possible on wasm (io-lanes 2026-12-13):
// this differential harness is native-only; the unit tests still run under
// wasmtime.
#![cfg(not(target_family = "wasm"))]

use std::process::Command;

#[test]
#[allow(clippy::expect_used)] // bench-style: visible abort beats silent skip
fn avx2_kernel_matches_swar_and_scalar() {
    let out = Command::new(env!("CARGO_BIN_EXE_avx2_ab"))
        .env("DIFFERENTIAL_ONLY", "1")
        .output()
        .expect("avx2_ab binary runs");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "differential phase failed:\n{stdout}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        stdout.contains("DIFFERENTIAL PASS") || stdout.contains("DIFFERENTIAL SKIPPED"),
        "unexpected differential output:\n{stdout}"
    );
    // Under an AVX2 build the full differential suite must have run — a
    // silent skip would fake coverage. The test binary sees the same
    // RUSTFLAGS as the harness binary.
    if cfg!(all(target_arch = "x86_64", target_feature = "avx2"))
        && !stdout.contains("DIFFERENTIAL PASS")
    {
        panic!("AVX2 build but differential suite did not run:\n{stdout}");
    }
}

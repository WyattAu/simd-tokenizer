//! AVX2 feasibility harness (audit 2026-12-09 wave 2) — evidence tool, NOT
//! part of the library's dispatch.
//!
//! **This is the only file in the package allowed to touch `unsafe`, and it
//! exists to prove a negative.** On the current toolchain (rustc 1.100.1),
//! `core::arch` AVX2 intrinsics are feature-gated *safe* functions callable
//! only from `#[target_feature(enable = "avx2")]` functions — which are
//! themselves unsafe to call from plain safe code. src/lib.rs therefore
//! cannot ship this kernel under `#![forbid(unsafe_code)]` without
//! breaking its documented guarantee. Probe evidence:
//! `docs/AVX2-FEASIBILITY.md`.
//!
//! This harness contains exactly one `unsafe` dispatch site, guarded at
//! runtime by `is_x86_feature_detected!("avx2")`, so the audit lane can
//! measure the would-be AVX2 kernel against the shipped SWAR path and let
//! the crate owner decide whether that guarantee is worth relaxing.
//!
//! Usage:
//!
//! ```sh
//! RUSTFLAGS="-C target-feature=+avx2" cargo run --release --bin avx2_ab
//! RUSTFLAGS="-C target-feature=+avx2" cargo test --test avx2_differential
//! ```
//!
//! Phase 1 (differential): AVX2 kernel ≡ SWAR path (library) ≡ scalar
//! reference over fixed boundary cases, a deterministic xorshift length
//! sweep 0..=159 (every chunk-boundary alignment), and randomized byte
//! fills up to 64 KiB. Any mismatch exits nonzero.
//!
//! Phase 2 (timing): side-by-side median ns/iter for the library SWAR
//! dispatch vs the AVX2 kernel over ~45 B / ~450 B / ~5 KB / ~46 KB /
//! ~460 KB inputs, all in this one binary so both kernels see the same
//! codegen flags and machine load.

#![allow(unsafe_code)] // the single dispatch site below; SAFETY-commented
#![allow(clippy::expect_used, clippy::indexing_slicing)]

#[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
mod kernel {
    use core::arch::x86_64::*;

    #[inline(always)]
    fn le64(bytes: &[u8]) -> u64 {
        u64::from_le_bytes(bytes.try_into().expect("slice is 8 bytes"))
    }

    /// AVX2 whitespace-split counter — byte-for-byte identical semantics to
    /// `SimdWhitespaceTokenizer::count_splits` (SWAR): counts the first byte
    /// of every maximal non-whitespace run; whitespace = any byte ≤ 0x20.
    #[target_feature(enable = "avx2")]
    pub fn count_splits(data: &[u8]) -> usize {
        let mut count = 0usize;
        let mut carry = 1u32; // start-of-input modeled as whitespace

        let mut chunks = data.chunks_exact(32);
        for chunk in &mut chunks {
            // Safe 8-byte loads -> lanes (no pointer-taking load intrinsic).
            let w0 = le64(&chunk[0..8]);
            let w1 = le64(&chunk[8..16]);
            let w2 = le64(&chunk[16..24]);
            let w3 = le64(&chunk[24..32]);
            let word = _mm256_set_epi64x(w3 as i64, w2 as i64, w1 as i64, w0 as i64);
            // Whitespace iff max_epu8(b, 0x20) == 0x20 (unsigned ≤ 0x20).
            let ws_vec = _mm256_cmpeq_epi8(
                _mm256_max_epu8(word, _mm256_set1_epi8(0x20)),
                _mm256_set1_epi8(0x20),
            );
            // Bit k = whitespace-ness of byte k; run-start detection and the
            // inter-chunk carry then run in plain bit arithmetic.
            let ws_bits = _mm256_movemask_epi8(ws_vec) as u32;
            let starts = !ws_bits & ((ws_bits << 1) | carry);
            count += starts.count_ones() as usize;
            carry = ws_bits >> 31;
        }

        // Scalar tail, identical logic to the SWAR path's tail.
        for &b in chunks.remainder() {
            let is_ws = b <= 0x20;
            if !is_ws && carry == 1 {
                count += 1;
            }
            carry = u32::from(is_ws);
        }
        count
    }

    /// Runtime gate for the dispatch site in this harness.
    pub fn available() -> bool {
        std::arch::is_x86_feature_detected!("avx2")
    }

    /// Variant with the standard pointer load (`_mm256_loadu_si256`) instead
    /// of the safe-loads formulation — measures what the audit's 3-5× claim
    /// actually assumed (an unsafe load intrinsic). Same run-start logic.
    #[target_feature(enable = "avx2")]
    pub fn count_splits_loadu(data: &[u8]) -> usize {
        let mut count = 0usize;
        let mut carry = 1u32;

        let mut chunks = data.chunks_exact(32);
        for chunk in &mut chunks {
            // SAFETY: `chunk` is a 32-byte subslice of `data`; the load reads
            // exactly those 32 bytes. Target-feature requirement (avx2) is
            // provided by this function's attribute; CPU support is checked
            // at the dispatch site.
            let word = unsafe { _mm256_loadu_si256(chunk.as_ptr().cast::<__m256i>()) };
            let ws_vec = _mm256_cmpeq_epi8(
                _mm256_max_epu8(word, _mm256_set1_epi8(0x20)),
                _mm256_set1_epi8(0x20),
            );
            let ws_bits = _mm256_movemask_epi8(ws_vec) as u32;
            let starts = !ws_bits & ((ws_bits << 1) | carry);
            count += starts.count_ones() as usize;
            carry = ws_bits >> 31;
        }

        for &b in chunks.remainder() {
            let is_ws = b <= 0x20;
            if !is_ws && carry == 1 {
                count += 1;
            }
            carry = u32::from(is_ws);
        }
        count
    }
}

#[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
const AVX2_COMPILED: bool = true;
#[cfg(not(all(target_arch = "x86_64", target_feature = "avx2")))]
const AVX2_COMPILED: bool = false;

use std::hint::black_box;
use std::time::Instant;

#[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
use simd_tokenizer::scalar_count_splits;
use simd_tokenizer::SimdWhitespaceTokenizer;

/// Deterministic xorshift64 — same fill for every run, no RNG dependency.
#[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
struct Xorshift(u64);

#[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
impl Xorshift {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// `len` bytes: text-like printable/whitespace mix, or every-bit-pattern
    /// bytes with occasional whitespace separators (mode flag).
    fn fill(&mut self, len: usize, mode: Fill) -> Vec<u8> {
        let ws = *b" \t\n\r";
        (0..len)
            .map(|i| match mode {
                Fill::Text => {
                    let r = self.next();
                    if r % 100 < 22 {
                        ws[(r >> 8) as usize % ws.len()]
                    } else {
                        b'a' + ((r >> 16) as u8 % 26)
                    }
                }
                Fill::Bytes => {
                    let r = self.next();
                    if i % 97 == 0 {
                        ws[(r & 3) as usize]
                    } else {
                        (r >> 24) as u8 // all bit patterns incl. 0x80+
                    }
                }
            })
            .collect()
    }
}

#[derive(Clone, Copy, Debug)]
#[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
enum Fill {
    Text,
    Bytes,
}

#[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
fn run_differential() -> Result<(), String> {
    let avx2 = |b: &[u8]| -> Result<usize, String> {
        if kernel::available() {
            // SAFETY: runtime-detected AVX2 (see kernel module docs).
            Ok(unsafe { kernel::count_splits(b) })
        } else {
            Err("CPU lacks AVX2 despite +avx2 build".to_string())
        }
    };
    let loadu = |b: &[u8]| -> Result<usize, String> {
        if kernel::available() {
            // SAFETY: runtime-detected AVX2 (see kernel module docs).
            Ok(unsafe { kernel::count_splits_loadu(b) })
        } else {
            Err("CPU lacks AVX2 despite +avx2 build".to_string())
        }
    };
    let swar = |b: &[u8]| SimdWhitespaceTokenizer::new().count_splits(b);

    // Fixed boundary cases: chunk edges 31/32/33, 64, all-ws, all-non-ws.
    let fixed: &[&[u8]] = &[
        b"",
        b"a",
        b"hello world",
        b"  leading and trailing  ",
        b"tabs\there\ttoo",
        b"new\nlines\nhere",
        b"12345678901234567890123456789012",
        b"123456789012345678901234567890123",
        b"12345678901234567",
        &[b' '; 64],
        &[b'x'; 64],
        &[b' '; 33],
        &[0xff; 32],
        &[0x00; 33],
    ];
    for case in fixed {
        let a = avx2(case)?;
        let u = loadu(case)?;
        let s = swar(case);
        let r = scalar_count_splits(case);
        if a != s || a != r || u != s || u != r {
            return Err(format!(
                "fixed case ({} bytes): avx2={a} loadu={u} swar={s} scalar={r}",
                case.len()
            ));
        }
    }

    // Length sweep 0..=159: pins every 32-byte chunk-boundary alignment.
    let mut rng = Xorshift(0x5EED_2026_1209);
    for len in 0..=159usize {
        let bytes = rng.fill(len, Fill::Bytes);
        let a = avx2(&bytes)?;
        let u = loadu(&bytes)?;
        let s = swar(&bytes);
        if a != s || u != s {
            return Err(format!("sweep len {len}: avx2={a} loadu={u} swar={s}"));
        }
    }

    // Randomized differential: text-like and all-bit-pattern fills,
    // lengths up to 64 KiB (thousands of chunk iterations).
    let mut rng = Xorshift(0xD1FF_E6E9_2026);
    for i in 0..256 {
        let len = (i * 257) % 65_536;
        let mode = if i % 2 == 0 { Fill::Text } else { Fill::Bytes };
        let bytes = rng.fill(len, mode);
        let a = avx2(&bytes)?;
        let u = loadu(&bytes)?;
        let s = swar(&bytes);
        let r = scalar_count_splits(&bytes);
        if a != s || a != r || u != s || u != r {
            return Err(format!(
                "random #{i} ({} bytes, {mode:?}): avx2={a} loadu={u} swar={s} scalar={r}",
                bytes.len()
            ));
        }
    }
    Ok(())
}

#[cfg(not(all(target_arch = "x86_64", target_feature = "avx2")))]
fn run_differential() -> Result<(), String> {
    // Kernel compiled out (default build): nothing to differential-test.
    Ok(())
}

fn median_ns_per_iter(us: &[f64]) -> f64 {
    let mut s = us.to_vec();
    s.sort_by(|a, b| a.partial_cmp(b).expect("no NaNs: durations are finite"));
    s[s.len() / 2]
}

/// Median ns/iter for `f`, with warmup; 8 timed reps.
fn time_iters<F: Fn() -> usize>(f: F) -> f64 {
    // Warmup + iteration-count calibration to ~60 ms per rep.
    let mut iters = 64usize;
    let start = Instant::now();
    loop {
        for _ in 0..iters {
            black_box(f());
        }
        let elapsed = start.elapsed().as_secs_f64();
        if elapsed > 0.05 {
            iters = ((iters as f64) * (0.06 / elapsed)).max(4.0) as usize;
            break;
        }
        iters *= 2;
    }
    let mut per_iter_ns = Vec::new();
    for _ in 0..8 {
        let start = Instant::now();
        for _ in 0..iters {
            black_box(f());
        }
        let ns = start.elapsed().as_nanos() as f64 / iters as f64;
        per_iter_ns.push(ns);
    }
    median_ns_per_iter(&per_iter_ns)
}

fn run_timing() {
    let tok = SimdWhitespaceTokenizer::new();
    let sizes_words: [(usize, &str); 5] = [
        (1, "~45 B (1w)"),
        (10, "~450 B (10w)"),
        (1000, "~5 KB (1000w)"),
        (10_000, "~46 KB (10000w)"),
        (100_000, "~460 KB (100000w)"),
    ];
    println!(
        "{:<16} {:>11} {:>13} {:>13} {:>9}",
        "input", "SWAR ns", "AVX2safe ns", "AVX2ldu ns", "speedups"
    );
    for (words, label) in sizes_words {
        // Same input construction as the criterion benches (text_of(n)) so
        // numbers are comparable with `cargo bench --bench count`.
        let bytes = "The quick brown fox jumps over the lazy dog. "
            .repeat(words / 9 + 1)
            .into_bytes();
        let swar_ns = time_iters(|| tok.count_splits(black_box(&bytes)));
        #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
        let (safe_ns, ldu_ns) = if kernel::available() {
            (
                time_iters(|| {
                    // SAFETY: runtime-detected AVX2 (see kernel module docs).
                    unsafe { kernel::count_splits(black_box(&bytes)) }
                }),
                time_iters(|| {
                    // SAFETY: runtime-detected AVX2 (see kernel module docs).
                    unsafe { kernel::count_splits_loadu(black_box(&bytes)) }
                }),
            )
        } else {
            (f64::NAN, f64::NAN)
        };
        #[cfg(not(all(target_arch = "x86_64", target_feature = "avx2")))]
        let (safe_ns, ldu_ns) = (f64::NAN, f64::NAN);
        println!(
            "{:<16} {:>11.1} {:>13.1} {:>13.1} {:>4.2}×/{:>4.2}×  ({} bytes)",
            label,
            swar_ns,
            safe_ns,
            ldu_ns,
            swar_ns / safe_ns,
            swar_ns / ldu_ns,
            bytes.len()
        );
    }
}

fn report_differential() -> Result<(), String> {
    let outcome = run_differential();
    match outcome {
        Ok(()) if AVX2_COMPILED => println!("DIFFERENTIAL PASS (avx2 vs swar vs scalar)"),
        Ok(()) => println!("DIFFERENTIAL SKIPPED (kernel not compiled in)"),
        Err(e) => return Err(e),
    }
    Ok(())
}

fn main() {
    if let Err(e) = report_differential() {
        eprintln!("DIFFERENTIAL FAIL: {e}");
        std::process::exit(1);
    }
    if std::env::var_os("DIFFERENTIAL_ONLY").is_none() {
        run_timing();
    }
}

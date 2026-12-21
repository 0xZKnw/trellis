//! Geometry for SC decode and two-position verification on M5.
use super::PATTERN;

/// Only grouped SC 2.12 decode can reuse prepared primitives.
pub(crate) fn scope(grouped_sc: bool, primary: bool) -> u8 {
    if grouped_sc && primary { 2 } else { u8::MAX }
}

#[cfg(any(test, kani))]
pub(crate) fn reuse_valid(mode: u8, counts: [u64; 4]) -> bool {
    let [asked, hits, made, replaced] = counts;
    match mode {
        2 => asked > 0 && hits <= asked && made == asked - hits && replaced <= made,
        255 => counts == [0; 4],
        _ => false,
    }
}

#[cfg(kani)]
#[kani::proof]
#[kani::unwind(33)]
fn nano_sc_replay_scope() {
    let active: bool = kani::any();
    let primary: bool = kani::any();
    let mode: u8 = kani::any();
    let counts: [u64; 4] = kani::any();
    let m = scope(active, primary);
    assert_eq!(m == 255, !active || !primary);
    if m != 255 {
        assert_eq!(m, 2);
        kani::cover!(active && primary);
    }
    if reuse_valid(mode, counts) {
        if mode == 2 {
            assert!(counts[1] + counts[2] == counts[0] && counts[3] <= counts[2]);
            kani::cover!(counts[3] > 0);
            kani::cover!(counts[1] == u64::MAX);
        } else {
            assert_eq!(counts, [0; 4]);
            kani::cover!(mode == 255 && !active && primary);
        }
    } else {
        kani::cover!(mode == 2 && counts[1] == u64::MAX && counts[2] > 0);
    }
}

pub(crate) fn tile(input: i32, output: i32, bits: usize) -> Option<(i32, i32)> {
    let nt = match (input, output, bits) {
        // The K3 vocabulary matrix has the same lane permutation and splits.
        (3072, 262144, 3) => 4,
        (4096, 3072, 4) => 1,
        (3072, 4096, 4) | (12288, 3072, 4) => 2,
        _ => return super::super::nemo_tile(input, output, bits, false),
    };
    Some((nt, output / 16 / nt * 256))
}

// Two rows double the accumulator count. On the 2.12 export NT2 keeps
// the same reduction tree and covers exactly 32 columns per group.
pub(crate) fn pair_tile(input: i32, output: i32, bits: usize) -> Option<(i32, i32)> {
    tile(input, output, bits)?;
    Some((2, output / 32 * 256))
}

// Three independent rows share one tile of weights (24 accumulators).
pub(crate) fn triple_tile(input: i32, output: i32, bits: usize) -> Option<(i32, i32)> {
    tile(input, output, bits)?;
    Some((1, output / 16 * 256))
}

#[cfg(kani)]
#[kani::proof]
fn nano_triple_tile() {
    let m: i32 = kani::any();
    let n: i32 = kani::any();
    let k: usize = kani::any();
    let p = triple_tile(m, n, k);
    assert_eq!(p.is_some(), tile(m, n, k).is_some());
    if let Some((nt, grid)) = p {
        assert_eq!(nt, 1);
        assert!(grid > 0 && grid % 256 == 0 && grid / 256 * nt * 16 == n);
        assert!(grid <= 4_194_304);
        assert!(m > 0 && n > 0 && m % 128 == 0 && n % 128 == 0);
        kani::cover!(k == 3 && grid == 4_194_304);
        kani::cover!(k == 4 && n == 4096);
        kani::cover!(k == 6 && n == 256);
    } else {
        kani::cover!(n == i32::MAX && k == 4);
    }
}

/// MLX GEMV group counts, in SIMD groups along M and N respectively.
pub(crate) fn gemv(shape: &[i32]) -> Option<(i32, i32)> {
    match shape {
        [24 | 72, 3072] => Some((1, 8)),
        [512, 3072] => Some((4, 1)),
        _ => None,
    }
}

/// Map a sublayer to its owning layer, connection and optional second reader.
/// `E` is the FFN attached to the preceding mixer, not a new mixer.
pub(crate) fn connection(i: usize) -> Option<(usize, &'static str, bool)> {
    match PATTERN.as_bytes().get(i)? {
        b'M' | b'*' => Some((i, "attention", PATTERN.as_bytes().get(i + 1) == Some(&b'E'))),
        b'-' => Some((i, "ffn", false)),
        b'E' => Some((i.checked_sub(1)?, "ffn", false)),
        _ => None,
    }
}

#[cfg(kani)]
#[kani::proof]
fn nano_sc_decode_geometry() {
    let input: i32 = kani::any();
    let output: i32 = kani::any();
    let bits: usize = kani::any();
    let plan = tile(input, output, bits);
    let pair = pair_tile(input, output, bits);
    assert_eq!(pair.is_some(), plan.is_some());
    if let Some((nt, grid)) = pair {
        assert_eq!(nt, 2);
        assert!(grid > 0 && grid % 256 == 0 && grid / 256 * 32 == output);
        assert!(bits != 3 || (input == 3072 && output == 262144));
        kani::cover!(bits == 3 && grid == 2_097_152);
        kani::cover!(bits == 6 && output == 256);
    }
    if let Some((nt, grid)) = plan {
        assert!(input > 0 && output > 0 && grid > 0 && grid % 256 == 0);
        assert!(input % 128 == 0 && output % 128 == 0);
        assert!(matches!(nt, 1 | 2 | 4) && grid / 256 * nt * 16 == output);
        assert!(bits >= 3 && bits <= 6);
        assert!(bits != 3 || (input == 3072 && output == 262144 && nt == 4));
        assert!(input / 16 * (output / 16) * 8 * bits as i32 > 0);
        kani::cover!(bits == 3 && nt == 4);
        kani::cover!(bits == 4 && nt == 1);
        kani::cover!(bits == 4 && nt == 2 && output == 4096);
    } else {
        kani::cover!(bits == 3 && input == 3072 && output == 4096);
    }
    if let Some((bm, bn)) = gemv(&[output, input]) {
        assert!(input == 3072 && matches!(output, 24 | 72 | 512));
        let threads = output / 4 * bn * 32;
        let group = bm * bn * 32;
        assert!(threads > 0 && threads % group == 0 && threads / group * bm * 4 == output);
        assert!(input % (128 * bn) == 0 && group <= 256);
        kani::cover!(output == 24);
        kani::cover!(bm == 4);
    }
    let i: usize = kani::any();
    let part = connection(i);
    assert_eq!(part.is_some(), i < 72);
    if let Some((owner, _, shortcut)) = part {
        let pattern = PATTERN.as_bytes();
        assert!(owner <= i && i - owner <= 1);
        assert_eq!(owner != i, pattern[i] == b'E');
        if shortcut {
            assert!(i + 1 < 72 && pattern[i + 1] == b'E');
            assert_eq!(owner, i);
        }
        kani::cover!(shortcut && i == 5);
        kani::cover!(owner == 5 && i == 6);
        kani::cover!(owner == 71);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replay_excludes_manual_and_reference_modes() {
        assert_eq!(scope(false, true), 255);
        assert_eq!(scope(true, false), 255);
        assert_eq!(scope(true, true), 2);
        assert!(reuse_valid(2, [100, 98, 2, 1]));
        assert!(!reuse_valid(1, [0; 4]));
        assert!(!reuse_valid(0, [100, 98, 2, 1]));
        assert!(!reuse_valid(2, [u64::MAX, u64::MAX, 1, 1]));
        assert!(!reuse_valid(2, [100, 99, 1, 2]));
        assert!(!reuse_valid(0, [100, 0, 0, 0]));
        assert!(reuse_valid(255, [0; 4]));
    }

    #[test]
    fn only_the_sc_vocabulary_adds_k3() {
        for (i, o, k, nt) in [
            (3072, 262144, 3, 4),
            (3072, 262144, 4, 2),
            (3072, 4096, 4, 2),
            (4096, 3072, 4, 1),
            (12288, 3072, 4, 2),
            (3072, 4096, 6, 4),
            (768, 3072, 6, 4),
        ] {
            assert_eq!(tile(i, o, k), Some((nt, o * 16 / nt)));
            assert_eq!(pair_tile(i, o, k), Some((2, o * 8)));
            assert_eq!(triple_tile(i, o, k), Some((1, o * 16)));
        }
        assert_eq!(super::super::super::nemo_tile(3072, 262144, 3, false), None);
        for (i, o, k) in [
            (0, 262144, 3),
            (3072, 4096, 3),
            (3072, 262144, usize::MAX),
            (3072, i32::MAX, 4),
            (3072, 262144, 2),
        ] {
            assert_eq!(tile(i, o, k), None);
            assert_eq!(pair_tile(i, o, k), None);
            assert_eq!(triple_tile(i, o, k), None);
        }
    }

    #[test]
    fn mixed_gemv_only_for_the_three_control_shapes() {
        for n in [24, 72, 512] {
            assert_eq!(
                gemv(&[n, 3072]),
                Some(if n == 512 { (4, 1) } else { (1, 8) })
            );
            for bad in [
                &[][..],
                &[n],
                &[3072, n],
                &[n, 3071],
                &[n, 3072, 1],
                &[n + 1, 3072],
            ] {
                assert!(gemv(bad).is_none());
            }
        }
    }

    #[test]
    fn every_shortcut_shares_an_input_and_precedes_its_ffn() {
        let mut keys = std::collections::BTreeSet::new();
        let mut counts = [0; 3];
        for i in 0..72 {
            let (owner, part, shortcut) = connection(i).unwrap();
            assert!(keys.insert((owner, part)));
            counts[usize::from(part == "ffn")] += 1;
            if shortcut {
                counts[2] += 1;
                assert_eq!(connection(i + 1), Some((owner, "ffn", false)));
            }
        }
        assert_eq!(counts, [40, 32, 28]);
        assert_eq!(connection(71), Some((71, "ffn", false)));
        assert!(connection(72).is_none() && connection(usize::MAX).is_none());
    }
}

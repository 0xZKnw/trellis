//! SC K2: one interleaved record or separate trellis and scale records.
use super::TOP;

pub(super) const BYTES: usize = 2 * (9728 + 4 + 786432);
pub(super) const WORDS: usize = 2 * 786432;
pub(super) const SCALES: usize = 2 * 9728;

// Both ranges refer to the same pinned file. File lengths may exceed 4 GiB.
pub(super) fn separate_ranges(words: u64, scales: u64, size: u64) -> bool {
    let Some(w) = words.checked_add(WORDS as u64) else {
        return false;
    };
    let Some(s) = scales.checked_add(SCALES as u64) else {
        return false;
    };
    w <= size && s <= size && (w <= scales || s <= words)
}

#[cfg(kani)]
#[kani::proof]
fn nano_sc_separate_ranges() {
    let (a, b, n): (u64, u64, u64) = kani::any();
    let valid = separate_ranges(a, b, n);
    let (x, y, len) = (a as u128, b as u128, n as u128);
    let end_words = x + 2 * 768 * 4096 / 4;
    let end_scales = y + 4 * (768 + 4096);
    assert_eq!(
        valid,
        end_words <= len && end_scales <= len && !(x < end_scales && y < end_words)
    );
    kani::cover!(valid && b > u32::MAX as u64 && end_scales == x && end_words == len);
    kani::cover!(valid && end_words == y);
    kani::cover!(!valid && end_scales == x + 1 && end_words <= len);
    kani::cover!(!valid && end_words > u64::MAX as u128);
    kani::cover!(!valid && end_scales == len + 1 && end_words <= y);
}

// Reuse recent confirmed experts across both rows. Keep the extra window
// reserve separate: a speculative cohort never occupies a retained slot.
pub(super) fn window_slots(limit: u64) -> Option<usize> {
    let slots = (limit / super::decode_budget::LARGE).min(112) as usize;
    (slots >= TOP).then_some(slots)
}

// Only uniform K2 has both the in-record scales and these exact view offsets.
pub(super) fn contiguous(separate_scales: bool, k: i32, bytes: usize) -> bool {
    !separate_scales && k == 2 && bytes == BYTES
}

// Compact just the missing IDs in router order. A value of TOP denotes a
// resident; all other entries address the new, private read destinations.
pub(super) struct Cohort {
    pub(super) cold: [u32; TOP],
    pub(super) origin: [usize; TOP],
    pub(super) count: usize,
}

pub(super) fn cohort(ids: &[u32; TOP], resident: [bool; TOP]) -> Option<Cohort> {
    let mut op = Cohort {
        cold: [0; TOP],
        origin: [TOP; TOP],
        count: 0,
    };
    for i in 0..TOP {
        if ids[i] >= super::EXPERTS as u32 {
            return None;
        }
        for j in 0..i {
            if ids[i] == ids[j] {
                return None;
            }
        }
        if !resident[i] {
            op.origin[i] = op.count;
            op.cold[op.count] = ids[i];
            op.count += 1;
        }
    }
    Some(op)
}

#[cfg(kani)]
#[kani::proof]
#[kani::unwind(11)]
fn nano_sc_cohort() {
    let limit: u64 = kani::any();
    let old: usize = kani::any();
    let hits: usize = kani::any();
    let charge = super::decode_budget::LARGE;
    if let Some(cap) = window_slots(limit) {
        assert!((TOP..=112).contains(&cap));
        assert!(cap as u64 * charge <= limit);
        assert!(cap == 112 || (cap as u64 + 1) * charge > limit);
        let kept = super::retain_experts(cap, old, hits);
        assert_eq!(kept.is_some(), old <= cap && hits <= TOP && hits <= old);
        if let Some(kept) = kept {
            assert!(kept + TOP <= cap && kept + hits <= old);
            assert!(kept + TOP == cap || kept + hits == old);
            kani::cover!(cap == 112 && old == 112 && hits == 0 && kept == 102);
            kani::cover!(cap == TOP && hits == TOP && kept == 0);
        }
    } else {
        assert!(limit < TOP as u64 * charge);
        kani::cover!(limit == TOP as u64 * charge - 1);
    }
    let separate: bool = kani::any();
    let k: i32 = kani::any();
    let bytes: usize = kani::any();
    if contiguous(separate, k, bytes) {
        assert!(!separate && k == 2);
        assert_eq!(bytes, 2 * (2 * (768 + 4096) + 4 + 768 * 4096 / 4));
        assert_eq!(bytes / 4, 398082);
        kani::cover!(bytes == 1592328);
    } else {
        kani::cover!(!separate && k == 2 && bytes == 1985544);
        kani::cover!(separate && k == 2 && bytes == 1592328);
    }
    let ids: [u32; TOP] = kani::any();
    let resident: [bool; TOP] = kani::any();
    let mut valid = true;
    let mut n = 0;
    for i in 0..TOP {
        valid &= ids[i] < 512;
        for j in i + 1..TOP {
            valid &= ids[i] != ids[j];
        }
        n += usize::from(!resident[i]);
    }
    let plan = cohort(&ids, resident);
    assert_eq!(plan.is_some(), valid);
    if let Some(p) = plan {
        assert!(p.count <= TOP && p.count == n);
        for r in (0..TOP).rev() {
            if resident[r] {
                assert_eq!(p.origin[r], TOP);
            } else {
                n -= 1;
                assert!(p.origin[r] == n && p.cold[n] == ids[r]);
            }
        }
        assert_eq!(n, 0);
        kani::cover!(p.count == 0);
        kani::cover!(p.count == 10);
        kani::cover!(p.count == 3 && p.cold[2] == 511 && p.origin[9] == 2);
    }
    kani::cover!(!valid && ids[0] == ids[9]);
    kani::cover!(!valid && ids[9] == u32::MAX);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paired_capacity_tracks_the_bytes_left_after_the_window_reserve() {
        let bytes = 1_638_400;
        for n in 0..=125 {
            for slack in [0, bytes - 1] {
                let expected = match n {
                    0..10 => None,
                    10..=111 => Some(n as usize),
                    _ => Some(112),
                };
                assert_eq!(window_slots(n * bytes + slack), expected);
            }
        }
        assert_eq!(window_slots(u64::MAX), Some(112));
    }

    #[test]
    fn separate_sc_ranges_require_two_complete_disjoint_records() {
        let w = 1u64 << 33;
        let s = w + 1_572_864;
        let size = s + 19_456;
        assert!(separate_ranges(w, s, size));
        assert!(separate_ranges(w + 19_456, w, size));
        assert!(!separate_ranges(w, s, size - 1));
        assert!(!separate_ranges(w + 19_456, w, size - 1));
        assert!(!separate_ranges(w, s - 1, size));
        assert!(!separate_ranges(w + 19_455, w, size));
        assert!(!separate_ranges(u64::MAX, s, u64::MAX));
        assert!(!separate_ranges(w, u64::MAX, u64::MAX));
    }

    #[test]
    fn contiguous_k2_requires_embedded_scales_and_exact_length() {
        assert!(contiguous(false, 2, 1_592_328));
        for n in [0, 1_592_327, 1_592_329, 1_985_544, usize::MAX] {
            assert!(!contiguous(false, 2, n));
        }
        assert!(!contiguous(true, 2, 1_592_328));
        assert!(!contiguous(false, 1, 1_592_328));
    }

    #[test]
    fn sc_cohort_order() {
        let mut ids = [13, 37, 0, 45, 43, 264, 511, 36, 14, 65];
        for mask in 0..1024 {
            let hot = std::array::from_fn(|i| (mask & (1 << i)) != 0);
            let c = cohort(&ids, hot).unwrap();
            let missing = ids
                .iter()
                .enumerate()
                .filter_map(|(i, id)| (!hot[i]).then_some(*id))
                .collect::<Vec<_>>();
            assert_eq!(missing, &c.cold[..c.count]);
            for (i, id) in ids.iter().enumerate() {
                assert_eq!(
                    c.origin[i],
                    missing.iter().position(|k| k == id).unwrap_or(TOP)
                );
            }
        }
        ids[9] = ids[0];
        assert!(cohort(&ids, [true; TOP]).is_none());
        ids[9] = 512;
        assert!(cohort(&ids, [false; TOP]).is_none());
    }
}

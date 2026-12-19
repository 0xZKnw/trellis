//! SC K2: preserve the two interleaved projections in file order.
use super::TOP;

#[cfg(all(feature = "mlx", feature = "chat"))]
pub(super) const BYTES: usize = 2 * (9728 + 4 + 786432);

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

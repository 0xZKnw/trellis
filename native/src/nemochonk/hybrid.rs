//! Per-request cache admission for bundled SC windows. No inter-layer transfer during a window.
use super::{EXPERTS, TOP};

pub(super) type Destination<'a, T> = (&'a [u32; TOP], &'a mut Vec<(u32, T)>);
pub(super) type Capture<'a, T> = Option<(Destination<'a, T>, Option<Destination<'a, T>>)>;

fn requested(ids: &[u32; TOP], key: u32) -> bool {
    key < EXPERTS as u32 && ids.contains(&key)
}

// B owns a shared miss. C can borrow it from B until the prefix is known.
fn owner(b: &[u32; TOP], c: Option<&[u32; TOP]>, key: u32) -> Option<usize> {
    if requested(b, key) {
        Some(1)
    } else {
        c.filter(|ids| requested(ids, key)).map(|_| 2)
    }
}

#[cfg(kani)]
#[kani::proof]
#[kani::unwind(11)]
fn nano_evicted_owner() {
    let b: [u32; TOP] = kani::any();
    let c: Option<[u32; TOP]> = kani::any();
    let key: u32 = kani::any();
    let dst = owner(&b, c.as_ref(), key);
    let in_b = b.iter().any(|&v| v == key);
    let in_c = c.as_ref().is_some_and(|r| r.iter().any(|&v| v == key));
    assert_eq!(dst.is_some(), key < 512 && (in_b || in_c));
    assert_eq!(dst == Some(1), key < 512 && in_b);
    assert_eq!(dst == Some(2), key < 512 && in_c && !in_b);
    kani::cover!(dst == Some(1) && in_c);
    kani::cover!(dst == Some(2) && key == 511);
    kani::cover!(dst.is_none() && key == 512 && in_b);
    kani::cover!(dst.is_none() && key == 0 && c.is_none());
}

// During C evaluation the cache is still at A. The only possible change
// to C's missing list on committing B is the insertion of B's evictions.
pub(super) fn reconcile<T>(
    now: &[u32],
    prior: &[u32],
    held: Vec<(u32, T)>,
    loaded: Vec<T>,
) -> Option<Vec<T>> {
    if now.len() > TOP
        || !now
            .iter()
            .filter(|id| !held.iter().any(|x| x.0 == **id))
            .eq(prior)
    {
        return None;
    }
    restore(now, held, loaded)
}

// Combine two disjoint sources in router order, consuming both completely.
pub(super) fn restore<T>(
    missing: &[u32],
    mut held: Vec<(u32, T)>,
    loaded: Vec<T>,
) -> Option<Vec<T>> {
    if held.is_empty() {
        return (loaded.len() == missing.len()).then_some(loaded);
    }
    let mut read = loaded.into_iter();
    let mut pairs = Vec::with_capacity(missing.len());
    for &id in missing {
        pairs.push(
            if let Some(i) = held.iter().position(|(key, _)| *key == id) {
                held.swap_remove(i).1
            } else {
                read.next()?
            },
        );
    }
    (held.is_empty() && read.len() == 0).then_some(pairs)
}

pub(super) fn initial(diversity: usize, mean: usize) -> usize {
    (72 + diversity).saturating_sub(mean).clamp(40, 96)
}

pub(super) fn divide(diversity: [usize; 28]) -> [usize; 28] {
    assert!(diversity.iter().all(|&n| n <= 16 * TOP));
    let mean = diversity.iter().sum::<usize>() / 28;
    let mut caps = diversity.map(|n| initial(n, mean));
    let mut sum = caps.iter().sum::<usize>();
    while sum != 2016 {
        for n in &mut caps {
            if sum > 2016 && *n > 40 {
                *n -= 1;
                sum -= 1;
            } else if sum < 2016 && *n < 96 {
                *n += 1;
                sum += 1;
            }
        }
    }
    caps
}

fn next(n: u8, active: bool, decay: bool) -> u8 {
    let n = n.saturating_add(active as u8);
    if decay { n / 2 } else { n }
}

#[derive(Clone)]
pub(super) struct History {
    last: [u32; EXPERTS],
    freq: [u8; EXPERTS],
    tick: u32,
    pub(super) decoding: bool,
}

impl History {
    pub(super) fn new() -> Self {
        Self {
            last: [0; EXPERTS],
            freq: [0; EXPERTS],
            tick: 0,
            decoding: false,
        }
    }
    pub(super) fn diversity(&self) -> usize {
        self.last
            .iter()
            .filter(|&&t| t > 0 && self.tick - t < 16)
            .count()
    }
    pub(super) fn start(&mut self) {
        self.decoding = true;
        self.tick = 0;
    }
    // Called after reserve has fetched all the missing experts and moved
    // the ten confirmed lanes to the front. The previous tail is MRU first.
    pub(super) fn update<T>(
        &mut self,
        entries: &mut Vec<(u32, T)>,
        cap: usize,
        capture: Capture<'_, T>,
    ) {
        self.tick += 1;
        for &(id, _) in &entries[..TOP] {
            let i = id as usize;
            if self.decoding {
                self.freq[i] = next(self.freq[i], true, false);
            } else {
                self.last[i] = self.tick;
            }
        }
        if !self.decoding {
            entries.truncate(cap);
            return;
        }
        if self.tick.is_multiple_of(64) {
            for n in &mut self.freq {
                *n = next(*n, false, true);
            }
        }
        if entries.len() <= cap {
            return;
        }
        // Keep the 12 most recent distinct IDs. Select the least frequent
        // outside that window, evicting older entries first on ties.
        let mut hist = [0usize; 256];
        for &(id, _) in &entries[12..] {
            hist[self.freq[id as usize] as usize] += 1;
        }
        let mut drop = entries.len() - cap;
        let mut cut = 0;
        while drop > hist[cut] {
            drop -= hist[cut];
            cut += 1;
        }
        let mut ties = hist[cut] - drop;
        let mut rank = 0;
        let mut keep = |id: u32| {
            rank += 1;
            let f = self.freq[id as usize] as usize;
            if rank <= 12 || f > cut {
                true
            } else if f == cut && ties > 0 {
                ties -= 1;
                true
            } else {
                false
            }
        };
        if let Some(((ids, held), mut third)) = capture {
            for entry in entries.extract_if(.., |(id, _)| !keep(*id)) {
                match owner(ids, third.as_ref().map(|x| x.0), entry.0) {
                    Some(1) => held.push(entry),
                    Some(2) => third.as_mut().expect("third destination").1.push(entry),
                    _ => {}
                }
            }
        } else {
            entries.retain(|&(id, _)| keep(id));
        }
        debug_assert_eq!(entries.len(), cap);
    }
}

#[cfg(kani)]
#[kani::proof]
#[kani::unwind(11)]
fn nano_hybrid_held() {
    let row: [u32; TOP] = kani::any();
    let id: u32 = kani::any();
    let i: usize = kani::any();
    let found = requested(&row, id);
    if found {
        assert!(id < 512);
        assert!(row.iter().any(|&v| v == id));
    }
    if i < TOP && row[i] == id && id < 512 {
        assert!(found);
    }
    kani::cover!(found && id == 511 && row[9] == 511 && row[0] != 511);
    kani::cover!(!found && id < 512);
    kani::cover!(!found && id == 512 && row[0] == id);
}

// Each pair consists of the ordered key of a block maximum and its index
// within a 262144-element row. u32::MAX signals any nonfinite in the block.
pub(super) fn reduced(row: &[u32]) -> Option<usize> {
    if row.is_empty() || !row.len().is_multiple_of(2) {
        return None;
    }
    let mut best = (0, usize::MAX);
    for (i, pair) in row.as_chunks::<2>().0.iter().enumerate() {
        let key = pair[0];
        let id = pair[1] as usize;
        if !(0x0080_0001..=0xff7f_ffff).contains(&key) || id / 512 != i {
            return None;
        }
        if key > best.0 {
            best = (key, id);
        }
    }
    Some(best.1)
}

#[cfg(kani)]
#[kani::proof]
fn nano_hybrid_policy() {
    let d: usize = kani::any();
    let mean: usize = kani::any();
    if d <= 160 && mean <= 160 {
        let n = initial(d, mean);
        assert!(n >= 40 && n <= 96 && n + TOP <= super::decode_budget::SLOTS);
        assert_eq!(n == 72, d == mean);
        kani::cover!(n == 40);
        kani::cover!(n == 96);
    }
    let freq: u8 = kani::any();
    let active = kani::any();
    let decay = kani::any();
    let count = (freq as u16 + u16::from(active)).min(255);
    assert_eq!(next(freq, active, decay) as u16, count >> u16::from(decay));
    kani::cover!(freq == 255 && active && decay);
}

#[cfg(kani)]
#[kani::proof]
#[kani::unwind(3)]
fn nano_hybrid_reduction() {
    let a: [u32; 4] = kani::any();
    let winner = reduced(&a);
    let ok = |x: u32| x > 0x0080_0000 && x < 0xff80_0000;
    assert_eq!(
        winner.is_some(),
        ok(a[0]) && ok(a[2]) && a[1] < 512 && a[3] >= 512 && a[3] < 1024
    );
    if let Some(id) = winner {
        assert_eq!(id, if a[2] > a[0] { a[3] } else { a[1] } as usize);
        kani::cover!(a[2] == a[0] && id == 511);
        kani::cover!(id == 1023);
    }
    kani::cover!(a[2] == u32::MAX && winner.is_none());
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn budgets() {
        for d in 0..=160 {
            let caps = divide(std::array::from_fn(|i| [d, 0, 160, 160 - d][i % 4]));
            assert_eq!(caps.iter().sum::<usize>(), 2016);
            assert!(caps.iter().all(|&n| (40..=96).contains(&n)));
        }
        assert_eq!(divide([56; 28]), [72; 28]);
    }
    #[test]
    fn admission_matches_sorted_oracle() {
        for cap in [40, 72, 96] {
            let mut h = History::new();
            let mut cache = Vec::new();
            let mut model = Vec::new();
            let mut freq = [0u32; 512];
            let mut history = Vec::new();
            for t in 0..512 {
                if t == 42 {
                    let unique = history[26 * TOP..]
                        .iter()
                        .collect::<std::collections::BTreeSet<_>>();
                    assert_eq!(h.diversity(), unique.len());
                    h.start();
                }
                let ids: [u32; TOP] =
                    std::array::from_fn(|j| ((t * t * (j + 1) + 7 * t) % 51 * 10 + j) as u32);
                history.extend(ids);
                cache.retain(|(id, _)| !ids.contains(id));
                cache.splice(0..0, ids.map(|id| (id, id)));
                let wanted: [u32; TOP] = std::array::from_fn(|i| ((t * 7 + i * 19) % 512) as u32);
                let before = cache.clone();
                let mut held = Vec::new();
                h.update(&mut cache, cap, Some(((&wanted, &mut held), None)));
                for id in ids.into_iter().rev() {
                    model.retain(|&x| x != id);
                    model.insert(0, id);
                    if t >= 42 {
                        freq[id as usize] += 1;
                    }
                }
                if t >= 42 && (t - 41) % 64 == 0 {
                    for x in &mut freq {
                        *x /= 2;
                    }
                }
                while model.len() > cap {
                    let i = (12..model.len())
                        .rev()
                        .min_by_key(|&i| freq[model[i] as usize])
                        .unwrap();
                    model.remove(i);
                }
                assert_eq!(cache, model.iter().map(|&id| (id, id)).collect::<Vec<_>>());
                let expected: Vec<_> = before
                    .into_iter()
                    .filter(|(k, _)| t >= 42 && wanted.contains(k) && !model.contains(k))
                    .collect();
                assert_eq!(held, expected);
            }
        }
    }
    #[test]
    fn third_rescue_and_order() {
        let b = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9];
        let c = [511, 9, 0, 10, 11, 12, 13, 14, 15, 16];
        let mut h = History::new();
        h.start();
        let mut cache: Vec<_> = (32..72)
            .chain([0, 9, 10, 11, 511, 99])
            .map(|id| (id, id + 512))
            .collect();
        let (mut second, mut third) = (Vec::new(), Vec::new());
        h.update(
            &mut cache,
            40,
            Some(((&b, &mut second), Some((&c, &mut third)))),
        );
        assert_eq!(second, [(0, 512), (9, 521)]);
        assert_eq!(third, [(10, 522), (11, 523), (511, 1023)]);
        assert_eq!(cache.len(), 40);
        // All 3^10 assignments: resident, already staged, evicted by B.
        for mut mask in 0..3_usize.pow(TOP as u32) {
            let (mut now, mut prior, mut held, mut loaded) = (vec![], vec![], vec![], vec![]);
            for id in c {
                match mask % 3 {
                    1 => {
                        now.push(id);
                        prior.push(id);
                        loaded.push(id + 512);
                    }
                    2 => {
                        now.push(id);
                        held.insert(0, (id, id + 512));
                    }
                    _ => {}
                }
                mask /= 3;
            }
            assert_eq!(
                reconcile(&now, &prior, held, loaded).unwrap(),
                now.iter().map(|x| x + 512).collect::<Vec<_>>()
            );
        }
        assert!(reconcile(&[0, 9], &[9, 0], vec![], vec![521, 512]).is_none());
        assert!(reconcile(&[0, 9], &[0], vec![(3, 515)], vec![512]).is_none());
        assert!(reconcile(&[0, 9], &[0], vec![(9, 521)], Vec::<u32>::new()).is_none());
        assert!(reconcile(&[0; 11], &[0; 11], vec![], vec![0; 11]).is_none());
    }
    #[test]
    fn held_order_and_failure() {
        let keys = [8, 511, 0, 47, 318, 13, 19, 32, 1, 7];
        for mask in 0..1024 {
            let mut held = Vec::new();
            let mut reads = Vec::new();
            for (i, &id) in keys.iter().enumerate() {
                if mask & (1 << i) != 0 {
                    held.insert(0, (id, id + 512));
                } else {
                    reads.push(id + 512);
                }
            }
            assert_eq!(restore(&keys, held, reads).unwrap(), keys.map(|i| i + 512));
        }
        assert!(restore(&keys, vec![(47, 1)], vec![1; 8]).is_none());
        assert!(restore(&keys, vec![(47, 1)], vec![1; 10]).is_none());
        assert!(restore(&keys, vec![(48, 1)], vec![1; 10]).is_none());
        assert!(restore(&keys, vec![(47, 1), (47, 1)], vec![1; 9]).is_none());
    }
    #[test]
    fn block_errors() {
        for row in [
            &[][..],
            &[10],
            &[u32::MAX, 0],
            &[0x80000000, 512],
            &[0x80000000, 0, 0xff800000, 512],
        ] {
            assert_eq!(reduced(row), None);
        }
        assert_eq!(reduced(&[0x80000000, 511, 0x80000000, 512]), Some(511));
    }
}

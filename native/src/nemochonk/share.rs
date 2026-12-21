//! Each expert belongs to the first of three routes on which it appears.
//! Each block binds weights in that route's original order. The first 60
//! words select scale bank and input position, followed by 7-word K2 jobs.
use super::{EXPERTS, TOP};

const ROWS: usize = 3 * TOP;
pub(super) const PREFIX: usize = 2 * ROWS;
pub(super) struct Block {
    pub words: [u32; PREFIX + 7 * 4 * TOP],
    pub jobs: usize,
    pub length: usize,
    pub banks: usize,
}

pub(super) struct Plan {
    pub blocks: [Block; 3],
    pub inverse: [u32; ROWS],
}

fn job(bank: usize, n: usize, base: usize, offset: usize) -> Option<[u32; 7]> {
    if bank >= TOP
        || !(1..=3).contains(&n)
        || base > ROWS - n
        || offset >= 4
        || !offset.is_multiple_of(4 / n)
    {
        return None;
    }
    let b = base as u32;
    Some([
        bank as u32,
        n as u32,
        b,
        b + u32::from(n >= 2),
        b + if n == 3 { 2 } else { 0 },
        b,
        offset as u32,
    ])
}

#[cfg(kani)]
#[kani::proof]
fn nano_shared_job() {
    let (bank, n, base, offset): (usize, usize, usize, usize) = kani::any();
    let entry = job(bank, n, base, offset);
    let legal = match n {
        1 => offset == 0 && base < 30,
        2 => matches!(offset, 0 | 2) && base <= 28,
        3 => offset < 4 && base <= 27,
        _ => false,
    };
    assert_eq!(entry.is_some(), bank < 10 && legal);
    if let Some([slot, count, x, y, z, out, t]) = entry {
        assert_eq!(
            (slot as usize, count as usize, out as usize, t as usize),
            (bank, n, base, offset)
        );
        assert!(x == out && x < 30 && y < 30 && z < 30);
        assert!(n < 2 || y == out + 1);
        assert!(n < 3 || z == out + 2);
        let nt = 4 / count;
        assert!(16 * nt * count <= 64 && t + nt <= 4 && out + count <= 30);
        kani::cover!(n == 1 && base == 29);
        kani::cover!(n == 2 && t == 2 && base == 28);
        kani::cover!(n == 3 && t == 3 && base == 27 && slot == 9);
    }
    kani::cover!(n == 0 && entry.is_none());
    kani::cover!(base == usize::MAX && entry.is_none());
}

pub(super) fn plan(routes: [[u32; TOP]; 3]) -> Option<Plan> {
    let mut result = Plan {
        blocks: std::array::from_fn(|_| Block {
            words: [0; PREFIX + 7 * 4 * TOP],
            jobs: 0,
            length: 0,
            banks: 0,
        }),
        inverse: [u32::MAX; ROWS],
    };
    let mut next = 0;
    for (pos, route) in routes.iter().enumerate() {
        let block = &mut result.blocks[pos];
        for (bank, &id) in route.iter().enumerate() {
            if id >= EXPERTS as u32 || route[..bank].contains(&id) {
                return None;
            }
            if result.inverse[pos * TOP + bank] != u32::MAX {
                continue;
            }
            block.banks += 1;
            let base = block.length;
            for (p, ids) in routes.iter().enumerate().skip(pos) {
                if let Some(rank) = ids.iter().position(|&x| x == id) {
                    let row = block.length;
                    block.words[row * 2] = bank as u32;
                    block.words[row * 2 + 1] = p as u32;
                    result.inverse[p * TOP + rank] = next;
                    block.length += 1;
                    next += 1;
                }
            }
            let n = block.length - base;
            for offset in (0..4).step_by(4 / n) {
                let i = PREFIX + block.jobs * 7;
                block.words[i..i + 7].copy_from_slice(&job(bank, n, base, offset)?);
                block.jobs += 1;
            }
        }
    }
    (next == ROWS as u32).then_some(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn oracle(routes: [[u32; TOP]; 3]) {
        let plan = plan(routes).unwrap();
        let mut actual = Vec::new();
        for (p, b) in plan.blocks.iter().enumerate() {
            let mut rows = vec![[None; 4]; b.length];
            let mut banks = std::collections::BTreeSet::new();
            for record in b.words[PREFIX..].as_chunks::<7>().0.iter().take(b.jobs) {
                let [bank, n, x, y, z, out, t] = record.map(|i| i as usize);
                assert!(bank < TOP && (1..=3).contains(&n));
                let id = routes[p][bank];
                assert!(routes[..p].iter().all(|route| !route.contains(&id)));
                banks.insert(bank);
                for (i, &r) in [x, y, z][..n].iter().enumerate() {
                    assert_eq!(b.words[2 * r] as usize, bank);
                    assert_eq!(r, out + i);
                    for cell in &mut rows[r][t..t + 4 / n] {
                        assert!(cell.replace((id, b.words[2 * r + 1] as usize)).is_none());
                    }
                }
            }
            assert_eq!(banks.len(), b.banks);
            actual.extend(rows);
        }
        assert_eq!(actual.len(), 30);
        for (i, &rank) in plan.inverse.iter().enumerate() {
            assert_eq!(
                actual[rank as usize],
                [Some((routes[i / TOP][i % TOP], i / TOP)); 4]
            );
        }
    }

    #[test]
    fn shared_routes_in_order() {
        let a = std::array::from_fn(|i| i as u32);
        let b = a.map(|i| 511 - i);
        oracle([a, a, a]);
        oracle([a, b, a.map(|i| i + 10)]);
        oracle([b, b, a]);
        for mask in 0..1024 {
            let mixed = std::array::from_fn(|i| if mask & (1 << i) == 0 { a[i] } else { b[i] });
            let mut perm = mixed;
            perm.rotate_left(mask % TOP);
            oracle([a, mixed, perm]);
            oracle([a, b, perm]);
        }
        for bad in [512, u32::MAX, 0] {
            let mut c = a;
            c[9] = bad;
            assert!(plan([a, b, c]).is_none() && plan([c, b, a]).is_none());
        }
        assert!(job(0, 0, 0, 0).is_none());
        assert!(job(0, 2, 0, 1).is_none());
        assert!(job(10, 1, 0, 0).is_none());
    }
}

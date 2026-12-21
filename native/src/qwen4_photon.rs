//! Experimental text-only Qwen4 prefill. The planner uses no answer key or model weights.
use serde::Deserialize;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PhotonMode {
    UltraQuality,
    Balanced,
    Fast,
}

#[cfg(any(feature = "mlx", test, kani))]
pub(crate) const TILE: usize = 64;
#[cfg(any(feature = "mlx", test, kani))]
const HEAD: usize = 512 / TILE;
#[cfg(any(feature = "mlx", test, kani))]
const TAIL: usize = 1024 / TILE;

#[cfg(any(feature = "mlx", test))]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Resolution {
    Exact,
    Pool,
    Skip,
}

#[cfg(any(feature = "mlx", test, kani))]
impl PhotonMode {
    /// Counts of tiles to skip before embedding and to pool after L2.
    /// Always keep at least 32 exact tiles and at least eight pooled tiles.
    fn budget(self, n: usize) -> (usize, usize) {
        if n < 4096 {
            return (0, 0);
        }
        let tiles = n / TILE;
        let capacity = tiles - HEAD - TAIL - 8;
        let (skip, pool) = match self {
            Self::UltraQuality => (0, tiles / 4),
            Self::Balanced => (tiles * 3 / 8, tiles / 4),
            Self::Fast => (tiles * 5 / 8, tiles / 4),
        };
        let skip = skip.min(capacity - 8);
        (skip, pool.min(capacity - skip))
    }

    /// Rank by rare matches to the question (a short final paragraph or the last 192 tokens), with a bonus for
    /// adjacent matches. Score each distinct token only once per tile. Break ties
    /// in favor of more recent tiles. A partial trailing tile is always exact.
    #[cfg(any(feature = "mlx", test))]
    pub(crate) fn plan(self, tokens: &[u32], tail: &[u32]) -> Vec<Resolution> {
        use Resolution::*;
        use std::collections::{HashMap, HashSet};
        let (skip, pool) = self.budget(tokens.len());
        let mut plan = vec![Exact; tokens.len().div_ceil(TILE)];
        if pool == 0 {
            return plan;
        }
        let query = if (12..=48).contains(&tail.len()) && tokens.ends_with(tail) {
            tail
        } else {
            &tokens[tokens.len() - 192..]
        };
        let pairs = query.windows(2).collect::<HashSet<_>>();
        let mut frequency = query
            .iter()
            .map(|&id| (id, 0usize))
            .collect::<HashMap<_, _>>();
        for token in tokens {
            if let Some(n) = frequency.get_mut(token) {
                *n += 1;
            }
        }
        // Digit strings and names often split into common tokens. Reward a rare
        // four-token match even if it straddles a tile, including nearby values.
        let mut phrases = query
            .windows(4)
            .map(|p| (p, 0u32))
            .collect::<HashMap<_, _>>();
        for phrase in tokens.windows(4) {
            if let Some(hits) = phrases.get_mut(phrase) {
                *hits += 1;
            }
        }
        let mut scores = Vec::new();
        let mut seen = HashSet::new();
        for index in HEAD..tokens.len() / TILE - TAIL {
            let start = index * TILE;
            seen.clear();
            let mut score = 0u64;
            for i in start..start + TILE {
                if let Some(&hits) = frequency.get(&tokens[i])
                    && seen.insert(tokens[i])
                {
                    let matched =
                        pairs.contains(&tokens[i - 1..=i]) || pairs.contains(&tokens[i..=i + 1]);
                    score += if matched { 4_000_000 } else { 1_000_000 } / hits as u64;
                }
            }
            let mut bonus = 0u64;
            for phrase in tokens[start - 24..start + TILE + 24].windows(4) {
                if let Some(&hits @ 2..=8) = phrases.get(phrase) {
                    bonus += 16_000_000 / u64::from(hits);
                }
            }
            scores.push((score + bonus, index));
        }
        // Preserve the explanation adjacent to a strong match. Read from
        // unmodified scores so a match cannot cascade across the document.
        if self == Self::Balanced {
            let weights: Vec<_> = scores.iter().map(|&(w, _)| w).collect();
            for (i, (score, _)) in scores.iter_mut().enumerate() {
                let left = if i == 0 { 0 } else { weights[i - 1] };
                let right = weights.get(i + 1).copied().unwrap_or_default();
                *score += left.max(right) / 2;
            }
        }
        scores.sort_unstable();
        for (rank, (_, index)) in scores.into_iter().take(skip + pool).enumerate() {
            plan[index] = if rank < skip { Skip } else { Pool };
        }
        plan
    }
}

#[cfg(kani)]
#[kani::proof]
fn photon_budgets_leave_exact_ends() {
    let n: usize = kani::any();
    let a = PhotonMode::UltraQuality.budget(n);
    let b = PhotonMode::Balanced.budget(n);
    let c = PhotonMode::Fast.budget(n);
    assert_eq!(a.0, 0);
    assert!(a.0 <= b.0 && b.0 <= c.0);
    assert!(a.1 <= b.0 + b.1 && b.0 + b.1 <= c.0 + c.1);
    if n < 4096 {
        assert!(c.0 + c.1 == 0);
    } else {
        assert!(a.1 >= 8 && b.1 >= 8 && c.1 >= 8);
        assert!(c.0 + c.1 + 32 <= n / 64);
        assert!(n - c.0 * 64 - c.1 * 56 >= 2048);
    }
    kani::cover!(n == 4095 && c.0 == 0);
    kani::cover!(n == 4096 && c.0 == 24);
    kani::cover!(n == 262144 && a.0 < b.0 && b.0 < c.0);
}

#[cfg(test)]
mod tests {
    use super::{PhotonMode::*, Resolution::*};

    #[test]
    fn photon_modes_and_boundaries() {
        for n in [0, 1, 4095, 4096, 4097, 4607, 8192, 262144] {
            let tokens = vec![1; n];
            let mut previous = vec![Exact; n.div_ceil(64)];
            for mode in [UltraQuality, Balanced, Fast] {
                let plan = mode.plan(&tokens, &[]);
                assert_eq!(plan.len(), previous.len());
                for (i, &r) in plan.iter().enumerate() {
                    assert!(previous[i] == Exact || r != Exact);
                    assert!(previous[i] != Skip || r == Skip);
                    assert!(r == Exact || (n >= 4096 && i >= 8 && (i + 1) * 64 + 1024 <= n));
                }
                if n == 8192 {
                    let expected = match mode {
                        UltraQuality => (0, 32),
                        Balanced => (48, 32),
                        Fast => (80, 16),
                    };
                    assert_eq!(
                        (
                            plan.iter().filter(|&&r| r == Skip).count(),
                            plan.iter().filter(|&&r| r == Pool).count()
                        ),
                        expected
                    );
                }
                previous = plan;
            }
        }
    }

    #[test]
    fn photon_balanced_preserves_neighboring_evidence() {
        let mut tokens = vec![0; 8192];
        tokens[12 * 64 + 32] = 99;
        tokens[8191] = 99;
        let plan = Balanced.plan(&tokens, &[]);
        assert_eq!(&plan[11..14], &[Exact; 3]);
        assert_eq!(plan[10], Skip);
    }

    #[test]
    fn photon_short_tail_excludes_spurious_matches() {
        let mut tokens = vec![0; 8192];
        for i in 0..15 {
            let j = 1024 + 256 * i;
            tokens[j..j + 4].copy_from_slice(&[11, 12, 13, 14]);
        }
        tokens[8010..8014].copy_from_slice(&[11, 12, 13, 14]);
        let tail = &tokens[8176..];
        let plan = Fast.plan(&tokens, tail);
        assert_eq!(plan[16], Skip);
        assert_eq!(Fast.plan(&tokens, &[42; 16]), Fast.plan(&tokens, &[]));
        assert_eq!(Fast.plan(&tokens, &tokens[8143..]), Fast.plan(&tokens, &[]));
        assert_eq!(Fast.plan(&tokens, &tokens[8181..]), Fast.plan(&tokens, &[]));
    }

    #[test]
    fn photon_keeps_an_interior_reserve_and_split_identifiers() {
        let mut tokens = vec![0; 6142];
        for chunk in tokens.as_chunks_mut::<8>().0 {
            chunk.copy_from_slice(&[1, 2, 0, 2, 3, 0, 3, 4]);
        }
        let start = 40 * 64 - 2;
        tokens[start..start + 4].copy_from_slice(&[1, 2, 3, 4]);
        tokens[6120..6124].copy_from_slice(&[1, 2, 3, 4]);
        for mode in [UltraQuality, Balanced, Fast] {
            let plan = mode.plan(&tokens, &[]);
            assert!(plan[39] == Exact && plan[40] == Exact);
            assert!(plan[8..79].iter().filter(|&&b| b == Exact).count() >= 8);
        }
    }

    #[test]
    fn photon_protects_rare_query_pairs() {
        let mut tokens = vec![0; 8192];
        tokens[512..514].copy_from_slice(&[42, 43]);
        assert_eq!(Fast.plan(&tokens, &[])[8], Skip);
        tokens[8190..].copy_from_slice(&[42, 43]);
        assert_eq!(Fast.plan(&tokens, &[])[8], Exact);
    }
}

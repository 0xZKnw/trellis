//! A row is eligible for sampling only after all of its proposed inputs match.
//! Publishing the cache for a triple waits for the choice between B and C.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Cursor {
    proposal: usize,
    extra: Option<usize>,
    index: Option<usize>,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Decision {
    pub(super) compared: Option<bool>,
    pub(super) commit: Option<usize>,
}

impl Cursor {
    pub(super) fn new(remaining: usize, proposal: usize, extra: Option<usize>) -> Option<Self> {
        let valid = |d: usize| d != 2 && d < 262144;
        if remaining < 2 || !valid(proposal) || extra.is_some_and(|d| remaining < 3 || !valid(d)) {
            return None;
        }
        Some(Self {
            proposal,
            extra,
            index: Some(0),
        })
    }

    pub(super) fn index(&self) -> Option<usize> {
        self.index
    }

    // Called exactly once, with the result of the ordinary target selector.
    // A terminal bonus never commits again or authorizes another choice.
    pub(super) fn selected(&mut self, token: usize) -> Option<Decision> {
        if token >= 262144 {
            return None;
        }
        let i = self.index?;
        let proposed = match i {
            0 => Some(self.proposal),
            1 => self.extra,
            _ => None,
        };
        let compared = proposed.map(|d| d == token);
        self.index = (compared == Some(true)).then_some(i + 1);
        let commit = match compared {
            Some(false) => Some(i),
            Some(true) if i == 0 && self.extra.is_some() => None,
            Some(true) => Some(i + 1),
            None => None,
        };
        Some(Decision { compared, commit })
    }
}

#[cfg(kani)]
#[kani::proof]
#[kani::unwind(5)]
fn nano_causal_choices() {
    let remaining: usize = kani::any();
    let a: usize = kani::any();
    let b: Option<usize> = kani::any();
    let valid = remaining >= 2
        && a < 262144
        && a != 2
        && (b.is_none() || (remaining >= 3 && b != Some(2) && b < Some(262144)));
    let mut c = Cursor::new(remaining, a, b);
    assert_eq!(c.is_some(), valid);
    kani::cover!(c.is_none() && remaining == 2 && b == Some(3) && a == 0);
    if let Some(ref mut c) = c {
        let ids: [usize; 3] = kani::any();
        let mut commits = 0;
        let mut prefix = 0;
        for i in 0..3 {
            let eligible = i == 0 || (a == ids[0] && (i == 1 || b == Some(ids[1])));
            assert_eq!(c.index(), eligible.then_some(i));
            let before = *c;
            let d = c.selected(ids[i]);
            if !eligible || ids[i] >= 262144 {
                assert!(d.is_none() && *c == before);
                if eligible {
                    kani::cover!(i == 1 && ids[i] == 262144);
                    return;
                }
                continue;
            }
            assert!(i < remaining);
            let d = d.unwrap();
            let expected = if i == 0 {
                Some(a == ids[0])
            } else if i == 1 {
                b.map(|x| x == ids[1])
            } else {
                None
            };
            assert_eq!(d.compared, expected);
            assert!(ids[i] != 2 || c.index().is_none());
            if let Some(n) = d.commit {
                assert!(n <= i + 1 && n <= 1 + usize::from(b.is_some()));
                commits += 1;
                prefix = n;
            }
            if i == 0 && b.is_some() && ids[0] == a {
                assert_eq!(commits, 0);
            }
        }
        assert!(c.index().is_none() && commits == 1);
        assert_eq!(
            prefix,
            if ids[0] != a {
                0
            } else if b == Some(ids[1]) {
                2
            } else {
                1
            }
        );
        kani::cover!(prefix == 0 && ids[0] == 2);
        kani::cover!(prefix == 1 && b.is_none() && remaining == 2);
        kani::cover!(prefix == 1 && b.is_some() && ids[1] == 2);
        kani::cover!(prefix == 2 && ids[2] == 2 && remaining == 3);
    }
}

#[test]
fn choices_only_follow_a_matching_prefix() {
    let vocab = [0, 2, 5, 262143];
    for remaining in [0, 1, 2, 3, 2048, usize::MAX] {
        for proposal in [0, 2, 5, 262143, 262144] {
            for extra in [None, Some(0), Some(2), Some(262143), Some(usize::MAX)] {
                let draft: Vec<_> = std::iter::once(proposal).chain(extra).collect();
                let cursor = Cursor::new(remaining, proposal, extra);
                let allowed =
                    remaining > draft.len() && draft.iter().all(|&id| id < 262144 && id != 2);
                assert_eq!(cursor.is_some(), allowed);
                let Some(start) = cursor else { continue };
                for a in vocab {
                    for b in vocab {
                        for c in vocab {
                            let mut cur = start;
                            let ids = [a, b, c];
                            let matched =
                                draft.iter().zip(&ids).take_while(|(d, x)| d == x).count();
                            let mut seen = Vec::new();
                            for (i, id) in ids.into_iter().enumerate() {
                                assert_eq!(cur.index(), (i <= matched).then_some(i));
                                let saved = cur;
                                assert!(cur.selected(262144).is_none());
                                assert_eq!(cur, saved);
                                if let Some(d) = cur.selected(id) {
                                    assert_eq!(d.compared, draft.get(i).map(|&x| x == id));
                                    seen.extend(d.commit);
                                } else {
                                    assert!(i > matched);
                                }
                            }
                            assert_eq!(seen, [matched]);
                            assert!(cur.index().is_none() && cur.selected(0).is_none());
                        }
                    }
                }
            }
        }
    }
}

//! LFM3 contracts and shared rotary layout, following LiquidAI's reference.
#[cfg(feature = "mlx")]
pub(crate) const DRAFT_LAYERS: [usize; 5] = [2, 6, 10, 18, 22];

#[cfg(feature = "mlx")]
#[path = "lfm3_dflash.rs"]
mod dflash;

#[cfg(any(feature = "mlx", kani))]
fn draft_residual_grid(rows: i32) -> Option<i32> {
    (1..=16).contains(&rows).then(|| rows * 2048)
}

#[cfg(kani)]
#[kani::proof]
fn df15_residual_bounds() {
    let (n, i): (i32, i32) = kani::any();
    let grid = draft_residual_grid(n);
    assert_eq!(grid.is_some(), (1..=16).contains(&n));
    if let Some(size) = grid
        && (0..size).contains(&i)
    {
        let d = i % 2048;
        let c = i / 2048 * 512 + 256 + d / 16;
        let b = 4096 + d;
        assert!(size == n * 2048 && size % 256 == 0 && size <= 32768);
        assert!(c >= 256 && c + 128 < n * 512 && b + 2048 < 8192);
        assert!(i < 2048 || (0..size).contains(&(i - 2048)));
        kani::cover!(n == 1 && i == 0);
        kani::cover!(n == 16 && c + 128 == 8191 && b + 2048 == 8191);
    }
}
#[cfg(all(feature = "mlx", test))]
pub(crate) use dflash::measure_draft_head;

#[cfg(any(feature = "mlx", test, kani))]
pub(crate) const SPLIT_FOUR: i32 = -4;

/// Follow at most four ancestors of the last consumed node. Sibling
/// indices in a best-first tree are not a measure of accepted depth.
#[cfg(any(feature = "mlx", test, kani))]
fn projected_width(width: usize, cap: usize, nodes: &[(u32, usize)], mut tip: usize) -> usize {
    if width < 7 {
        return width.min(3);
    }
    if width < 15 || cap != 16 || nodes.len() > 16 {
        return 7;
    }
    for _ in 0..4 {
        let Some(&(_, parent)) = nodes.get(tip) else {
            return 7;
        };
        if parent >= tip {
            return 7;
        }
        tip = parent;
    }
    15
}

#[cfg(kani)]
#[kani::proof]
#[kani::unwind(18)]
fn df18_projection_bounds() {
    let mut nodes = [(0u32, 0usize); 16];
    for node in &mut nodes {
        *node = kani::any();
    }
    let (tip, n, cap, left, room, selected): (usize, usize, usize, usize, usize, usize) =
        kani::any();
    if n <= 16 {
        let w = draft_width(left, room, selected);
        let k = projected_width(w, cap, &nodes[..n], tip);
        assert!(k <= w && k <= selected && matches!(k, 0..=3 | 7 | 15));
        assert!(k == 0 || (k < left && k < room));
        if k == 15 {
            assert!(cap == 16 && tip >= 4 && tip < n);
            let a = nodes[tip].1;
            let b = nodes[a].1;
            let c = nodes[b].1;
            assert!(tip > a && a > b && b > c && c > nodes[c].1);
        }
        kani::cover!(tip == 4 && n == 5 && k == 15);
        kani::cover!(w == 15 && cap == 16 && tip == 15 && n == 16 && k == 7);
        kani::cover!(w == 6 && k == 3);
        kani::cover!(room == 1 && k == 0);
    }
}

#[test]
fn df18_projection_edges() {
    let chain = [(0, 0), (0, 0), (0, 1), (0, 2), (0, 3)];
    for w in 0..=15 {
        let small = if w < 7 { w.min(3) } else { 7 };
        assert_eq!(projected_width(w, 16, &chain, 3), small);
        assert_eq!(projected_width(w, 16, &[(0, 0); 16], 15), small);
        assert_eq!(projected_width(w, 8, &chain, 4), small);
        assert_eq!(
            projected_width(w, 16, &chain, 4),
            if w == 15 { 15 } else { small }
        );
        assert_eq!(projected_width(w, 16, &[], 0), small);
    }
    assert_eq!(projected_width(15, 16, &[(0, 0), (0, 1)], 1), 7);
}

/// The first four rows share a fixed cost. Compare expected path lengths
/// per cost unit using integers; ties stay with the smaller prefix.
#[cfg(any(feature = "mlx", test, kani))]
fn budget_rows(groups: &[u32], cap: usize, penalty: u32) -> Option<usize> {
    if !(2..=16).contains(&groups.len()) || !matches!(cap, 8 | 16) || !matches!(penalty, 3 | 6 | 10)
    {
        return None;
    }
    let limit = groups.len().min(cap);
    let mut best = limit.min(4);
    let mut mass = 4095u32;
    let mut best_mass = 0;
    let mut best_cost = 100;
    let mut i = 1;
    while i < limit {
        // Four one-based 5-bit indices occupy the low bits.
        mass += groups[i] >> 20;
        i += 1;
        if matches!(i, 4 | 8 | 16) {
            let cost = 100 + penalty * (i as u32 - 4);
            if mass * best_cost > best_mass * cost {
                best = i;
                best_cost = cost;
                best_mass = mass;
            }
        }
    }
    Some(best)
}

#[cfg(kani)]
#[kani::proof]
#[kani::unwind(17)]
fn df17_budget_bounds() {
    let words: [u32; 16] = kani::any();
    let (n, cap, p): (usize, usize, u32) = kani::any();
    if n <= 16 {
        let result = budget_rows(&words[..n], cap, p);
        assert_eq!(
            result.is_some(),
            n >= 2 && matches!(cap, 8 | 16) && matches!(p, 3 | 6 | 10)
        );
        if let Some(r) = result {
            assert!(r <= n && r <= cap && r >= n.min(4));
            assert!(r == n.min(4) || r == 8 || r == 16);
            assert_eq!(mixed_tree_limit(cap, 0, r - 1).min(r), r);
            kani::cover!(n == 16 && r == 4);
            kani::cover!(n == 16 && r == 8 && cap == 16);
            kani::cover!(r == 16);
            kani::cover!(n == 3 && r == 3);
        }
    }
}

#[test]
fn df17_budget_edges() {
    let mut g = [0xfffff; 16];
    for n in 2..=16 {
        assert_eq!(budget_rows(&g[..n], 16, 3), Some(n.min(4)));
    }
    g.fill(u32::MAX);
    for (n, want) in [(2, 2), (5, 4), (7, 4), (8, 8), (15, 8), (16, 16)] {
        assert_eq!(budget_rows(&g[..n], 16, 10), Some(want));
    }
    assert_eq!(budget_rows(&g, 8, 6), Some(8));
    assert_eq!(budget_rows(&g, 4, 6), None);
    assert_eq!(budget_rows(&g, 16, u32::MAX), None);
    assert_eq!(budget_rows(&[0; 17], 16, 6), None);
    assert_eq!(budget_rows(&[], 16, 6), None);
    g[4..].fill(0);
    // Spread the exact break-even mass over four 12-bit entries.
    g[4..8].fill(1638 << 20);
    assert_eq!(budget_rows(&g, 16, 10), Some(4));
    g[7] += 1 << 20;
    assert_eq!(budget_rows(&g, 16, 10), Some(8));
}

#[cfg(any(feature = "mlx", test, kani))]
pub(crate) fn mixed_tree_limit(cap: usize, root: usize, width: usize) -> usize {
    match (cap, root, width) {
        (16, 0, 15) => 16,
        (8 | 16, 0, 7..=15) => 8,
        _ => 4,
    }
}

#[cfg(any(feature = "mlx", test, kani))]
pub(crate) fn mixed_verify_rows(rows: i32, cap: usize) -> bool {
    rows == 4 || (rows == 8 && matches!(cap, 8 | 16)) || (rows == 16 && cap == 16)
}

#[cfg(kani)]
#[kani::proof]
fn df16_layout() {
    let (cap, root, width, rows): (usize, usize, usize, i32) = kani::any();
    let limit = mixed_tree_limit(cap, root, width);
    assert!(mixed_verify_rows(limit as i32, cap));
    if limit > 4 {
        assert!(root == 0 && limit <= cap && width <= 15 && limit <= width + 1);
    }
    if mixed_verify_rows(rows, cap) {
        assert!(matches!(rows, 4 | 8 | 16));
        let (r, lane, sg): (i32, i32, i32) = kani::any();
        if (0..rows).contains(&r) && (0..32).contains(&lane) && (0..16).contains(&sg) {
            let col = r * 16 + sg / 8 * 8 + lane / 4;
            assert!((0..rows * 16).contains(&col) && col < 512);
            assert!((sg % 8) * rows * 16 + col < 8 * rows * 16);
            assert!((r + 1) * 2048 <= 32768);
            kani::cover!(rows == 16 && col == 255 && sg == 15);
            kani::cover!(rows == 8 && cap == 8 && col == 127);
        }
    }
    kani::cover!(limit == 4 && root == 1 && width == 15 && cap == 16);
    kani::cover!(limit == 8 && cap == 16 && width == 14);
    kani::cover!(limit == 16);
}

#[test]
fn df16_group_limits() {
    for cap in [0, 4, 8, 15, 16, 17] {
        for width in 0..=15 {
            assert_eq!(mixed_tree_limit(cap, 1, width), 4);
            let n = mixed_tree_limit(cap, 0, width);
            assert!(mixed_verify_rows(n as i32, cap));
            assert_eq!(
                n,
                if cap == 16 && width == 15 {
                    16
                } else if matches!(cap, 8 | 16) && width >= 7 {
                    8
                } else {
                    4
                }
            );
        }
    }
}

#[cfg(any(feature = "mlx", test, kani))]
pub(crate) fn mixed_four(rows: i32, bits: usize, mcg: bool, sg: i32, enabled: bool) -> bool {
    enabled && rows == 4 && (4..=6).contains(&bits) && mcg && sg == 8
}

/// DF22: one eight-column bank per workgroup, two workgroups per tile.
/// Only single FFN matrices use this layout; grouped projections and the
/// paired gate/up shader have different input addressing.
#[cfg(any(feature = "mlx", test, kani))]
pub(crate) fn ffn_bank4(rows: i32, bits: usize, elements: i32, tiles: i32) -> bool {
    rows == 4 && (4..=6).contains(&bits) && matches!((elements, tiles), (8192, 480) | (30720, 128))
}

/// Each FFN lane reads pairs at 2*j and 2*j+8 in a 16-element tile.
/// Swapping the middle axes stores those pairs as one contiguous half4.
#[cfg(any(feature = "mlx", test, kani))]
pub(crate) fn ffn_pack_shape(rows: i32, input: i32, output: i32, bits: usize) -> Option<[i32; 4]> {
    if matches!(rows, 8 | 16)
        && matches!((input, output), (2048, 7680) | (7680, 2048))
        && (4..=6).contains(&bits)
    {
        Some([rows * input / 16, 2, 4, 2])
    } else {
        None
    }
}

/// QKV has one Hadamard input per group. Keep each (row, group)
/// independent: each contains exactly 128 consecutive 16-value tiles.
#[cfg(any(feature = "mlx", test, kani))]
pub(crate) fn projection_pack_shape(
    rows: i32,
    input: i32,
    widths: &[i32],
    bits: usize,
) -> Option<[i32; 4]> {
    if input != 2048 || !matches!(rows, 8 | 16) || !(4..=6).contains(&bits) {
        return None;
    }
    let groups = match widths {
        [512 | 2048 | 6144] => 1,
        [2048, 512, 512] => 3,
        _ => return None,
    };
    Some([rows * groups * 128, 2, 4, 2])
}

#[test]
fn df26_projection_shapes() {
    for rows in 1..=24 {
        for bits in 3..=8 {
            for widths in [&[512][..], &[2048], &[6144], &[2048, 512, 512]] {
                let tiles = rows * widths.len() as i32 * 128;
                assert_eq!(
                    projection_pack_shape(rows, 2048, widths, bits),
                    (matches!(rows, 8 | 16) && (4..=6).contains(&bits)).then_some([tiles, 2, 4, 2])
                );
            }
        }
    }
    for widths in [&[][..], &[7680], &[3072], &[512, 2048, 512], &[2048, 512]] {
        assert_eq!(projection_pack_shape(16, 2048, widths, 5), None);
    }
    assert_eq!(projection_pack_shape(16, 7680, &[2048], 5), None);
}

#[cfg(kani)]
#[kani::proof]
fn df26_projection_layout() {
    let (rows, input, bits, widths): (i32, i32, usize, [i32; 3]) = kani::any();
    let n: usize = if kani::any() { 1 } else { 3 };
    if let Some([tiles, halves, lanes, pair]) =
        projection_pack_shape(rows, input, &widths[..n], bits)
    {
        assert!(input == 2048 && matches!(rows, 8 | 16) && (4..=6).contains(&bits));
        assert!(if n == 1 {
            matches!(widths[0], 512 | 2048 | 6144)
        } else {
            widths == [2048, 512, 512]
        });
        assert_eq!(tiles * halves * lanes * pair, rows * n as i32 * input);
        let (t, l, j): (i32, i32, i32) = kani::any();
        if (0..tiles).contains(&t) && (0..lanes).contains(&l) && (0..4).contains(&j) {
            let src = ((t * halves + j / pair) * lanes + l) * pair + j % pair;
            let dst = ((t * lanes + l) * halves + j / pair) * pair + j % pair;
            assert!(src / input == dst / input && src / input == t / 128);
            assert!(src == t * 16 + l * 2 + (j / 2) * 8 + j % 2);
            assert!(dst == t * 16 + l * 4 + j && dst < rows * n as i32 * input);
            kani::cover!(n == 3 && rows == 16 && dst == 98303);
            kani::cover!(n == 1 && rows == 8 && dst == 16383);
        }
    }
}

#[cfg(kani)]
#[kani::proof]
fn df25_pack_layout() {
    let (rows, input, output, bits) = kani::any();
    if let Some([tiles, halves, lanes, pair]) = ffn_pack_shape(rows, input, output, bits) {
        assert!(rows == 8 || rows == 16);
        assert!(bits >= 4 && bits <= 6);
        assert!(tiles * halves * lanes * pair == rows * input);
        let (tile, lane, j): (i32, i32, i32) = kani::any();
        if (0..tiles).contains(&tile) && (0..lanes).contains(&lane) && (0..4).contains(&j) {
            let src = ((tile * halves + j / pair) * lanes + lane) * pair + j % pair;
            let dst = ((tile * lanes + lane) * halves + j / pair) * pair + j % pair;
            assert!(src == tile * 16 + 2 * lane + (j / 2) * 8 + j % 2);
            assert!(dst == tile * 16 + 4 * lane + j);
            assert!(src / input == dst / input && src < rows * input && dst < rows * input);
            kani::cover!(rows == 16 && input == 7680 && dst == rows * input - 1);
            kani::cover!(rows == 8 && input == 2048 && lane == 3 && j == 2);
        }
    }
}

#[test]
fn df25_pack_shapes() {
    for (input, output) in [(2048, 7680), (7680, 2048)] {
        for rows in 1..=16 {
            for bits in 3..=8 {
                let expected = matches!(rows, 8 | 16) && (4..=6).contains(&bits);
                assert_eq!(
                    ffn_pack_shape(rows, input, output, bits),
                    expected.then_some([rows * (input / 16), 2, 4, 2])
                );
            }
        }
    }
    assert_eq!(ffn_pack_shape(16, 2048, 2048, 5), None);
    assert_eq!(ffn_pack_shape(8, 2048, 15360, 6), None);
}

/// Each half keeps its own 16x16 trellis stride. The output concatenation
/// must not change the reduction split of either projection.
#[cfg(any(feature = "mlx", kani))]
pub(crate) fn verify_pair_shape(
    input: i32,
    output: i32,
    bits: usize,
    sg: i32,
    mcg: bool,
    splits: i32,
) -> bool {
    input == 2048 && output == 7680 && splits == 1 && mixed_four(4, bits, mcg, sg, true)
}

#[cfg(kani)]
#[kani::proof]
fn df14_seven() {
    let (rows, input, output, k, enabled) = kani::any();
    let Some(cols) = verify_seven_width(rows, input, output, k, enabled) else {
        return;
    };
    assert!(enabled && matches!(rows, 4 | 8 | 16) && input == 2048 && k == 7 && cols == output);
    assert!(cols == 512 || cols == 2048);
    let (t, n, i): (usize, i32, i32) = kani::any();
    if t < 256 && (0..cols).contains(&n) && (0..input).contains(&i) {
        let base = ((i / 16) * (cols / 16) + n / 16) * 56;
        let end = (t + 1) * 7;
        let last = (end - 1) / 32;
        let shift = 32 * (last + 1) - end;
        let prev = if last == 0 { 55 } else { last - 1 };
        assert!(base >= 0 && base + 55 < 128 * (cols / 16) * 56 && last < 56 && prev < 56);
        assert!(
            shift < 32
                && (rows - 1) * input + i < rows * input
                && (rows - 1) * cols + n < rows * cols
        );
        kani::cover!(cols == 512 && t == 0 && prev == 55);
        kani::cover!(cols == 2048 && i == 2047 && n == 2047 && last == 55);
    }
}

#[cfg(any(feature = "mlx", kani))]
pub(crate) fn verify_seven_width(
    rows: i32,
    input: i32,
    output: i32,
    k: usize,
    enabled: bool,
) -> Option<i32> {
    (enabled
        && matches!(rows, 4 | 8 | 16)
        && input == 2048
        && matches!(output, 512 | 2048)
        && k == 7)
        .then_some(output)
}

#[cfg(kani)]
#[kani::proof]
fn df14_pair() {
    let (input, output, k, sg, mcg, splits) = kani::any();
    let ok = verify_pair_shape(input, output, k, sg, mcg, splits);
    assert_eq!(
        ok,
        input == 2048 && output == 7680 && (4..=6).contains(&k) && sg == 8 && mcg && splits == 1
    );
    let (tile, shard, word): (usize, usize, usize) = kani::any();
    if ok && tile < 960 && shard < 128 && word < 64 {
        let end = (word + 1) * 4 * k;
        let last = (end - 1) / 32;
        let prev = if last == 0 { 8 * k - 1 } else { last - 1 };
        let shift = (last + 1) * 32 - end;
        let base = (shard * 480 + tile % 480) * 8 * k;
        assert!(base + last < 128 * 480 * 8 * k && base + prev < 128 * 480 * 8 * k);
        assert!(shift + 3 * k + 16 <= 64);
        assert!(tile * 16 + 15 < 2 * output as usize);
        kani::cover!(tile == 479 && k == 4 && last == 0);
        kani::cover!(tile == 480 && k == 5 && shift > 0);
        kani::cover!(tile == 959 && k == 6 && shard == 127 && word == 63);
    }
}

#[cfg(kani)]
#[kani::proof]
fn df12_scope() {
    let (lfm3, bpw, m5, enabled): (bool, Option<f64>, bool, bool) = kani::any();
    let offered = dflash_target(lfm3, bpw, m5, enabled);
    if offered && bpw != Some(8.) {
        assert!(lfm3 && bpw == Some(5.) && m5 && enabled);
    }
    if lfm3 && bpw == Some(8.) {
        assert!(offered);
    }
    let (rows, bits, mcg, sg): (i32, usize, bool, i32) = kani::any();
    if mixed_four(rows, bits, mcg, sg, enabled) {
        assert!(enabled && mcg && sg == 8 && rows == 4 && matches!(bits, 4..=6));
        assert!(8 * bits <= 48 && 256 * bits == 32 * (8 * bits));
        kani::cover!(bits == 5 && offered && bpw == Some(5.));
        kani::cover!(bits == 6);
    }
    kani::cover!(!offered && lfm3 && bpw == Some(5.) && !enabled && m5);
}

#[test]
fn df12_exact_overrides() {
    for flag in [false, true] {
        assert!(dflash_target(true, Some(8.), false, flag));
        assert_eq!(dflash_target(true, Some(5.), true, flag), flag);
        assert!(!dflash_target(false, Some(5.), true, flag));
        assert!(!dflash_target(true, Some(5.), false, flag));
        assert!(!dflash_target(true, None, true, flag));
        for k in 1..=8 {
            for n in 1..=16 {
                assert_eq!(
                    mixed_four(n, k, true, 8, flag),
                    flag && n == 4 && matches!(k, 4..=6)
                );
                assert!(!mixed_four(n, k, false, 8, flag));
                assert!(!mixed_four(n, k, true, 4, flag));
            }
        }
    }
}

// The tensor path changes the reduction order. Restrict it to full trees;
// tails keep the exact E4/MB2 implementation.
#[cfg(any(feature = "mlx", test, kani))]
pub(crate) fn tensor_tree(rows: i32, enabled: bool, supported: bool) -> bool {
    rows == 16 && enabled && supported
}

// Extra attention groups each read 1024 uint4s. The grid is rectangular:
// truncate the stripe to a multiple of the row count, never round it up.
#[cfg(any(feature = "mlx", test, kani))]
pub(crate) fn prefetch_groups(rows: i32, words: i32) -> i32 {
    if !(1..=16).contains(&rows) || words < 4096 {
        return 0;
    }
    (words / 4096).min(256) / rows
}

#[cfg(kani)]
#[kani::proof]
fn lfm3_v6_verify_and_prefetch_bounds() {
    let rows: i32 = kani::any();
    let words: i32 = kani::any();
    let enabled: bool = kani::any();
    let supported: bool = kani::any();
    let n = prefetch_groups(rows, words);
    assert!((0..=256).contains(&n));
    if n != 0 {
        assert!((1..=16).contains(&rows));
        assert!(n * rows * 4096 <= words && n * rows <= 256);
        assert!((16 + n) * 1024 <= 278528);
    }
    let t = tensor_tree(rows, enabled, supported);
    assert_eq!(t, (rows, enabled, supported) == (16, true, true));
    kani::cover!(n == 0 && words == 4095);
    kani::cover!(rows == 4 && n == 64);
    kani::cover!(t && n == 16);
    kani::cover!(rows == 16 && enabled && !t);
}

#[test]
fn lfm3_v6_grid_edges() {
    for rows in 1..=16 {
        assert_eq!(prefetch_groups(rows, rows * 4096 - 1), 0);
        assert_eq!(prefetch_groups(rows, rows * 4096), 1);
        assert_eq!(prefetch_groups(rows, i32::MAX), 256 / rows);
        assert_eq!(tensor_tree(rows, true, true), rows == 16);
        assert!(!tensor_tree(rows, false, true));
        assert!(!tensor_tree(rows, true, false));
    }
    for rows in [i32::MIN, 0, 17, i32::MAX] {
        assert_eq!(prefetch_groups(rows, i32::MAX), 0);
    }
}

#[cfg(any(feature = "mlx", test, kani))]
pub(crate) fn split_columns(rows: i32, cap: i32) -> bool {
    (rows == 16 && cap == 16) || (rows == 4 && cap == SPLIT_FOUR)
}

#[cfg(any(feature = "mlx", test, kani))]
pub(crate) fn fallback_cap(cap: i32) -> i32 {
    match cap {
        16 | SPLIT_FOUR => 2,
        other => other,
    }
}

/// One M5 threadgroup has 256 threads. With one output tile per group
/// each of the at most eight rows needs 16 threads for the final reduction.
#[cfg(any(feature = "mlx", test, kani))]
pub(crate) fn verify_layout(rows: i32, cap: i32) -> Option<(i32, i32)> {
    if !(2..=16).contains(&rows) || !matches!(cap, 2 | 4 | 8) {
        return None;
    }
    let groups = (rows + cap - 1) / cap;
    Some(((rows + groups - 1) / groups, groups))
}

#[cfg(kani)]
#[kani::proof]
fn lfm3_verify_groups_cover_each_row() {
    let rows: i32 = kani::any();
    let cap: i32 = kani::any();
    let split = split_columns(rows, cap);
    if split {
        assert!(rows == 4 || rows == 16);
        assert!(rows * 16 <= 512 && rows * 16 * 8 * 4 <= 32768);
        assert!(fallback_cap(cap) == 2);
    }
    if cap == SPLIT_FOUR {
        assert!(split == (rows == 4));
        if (2..=16).contains(&rows) && !split {
            assert!(verify_layout(rows, fallback_cap(cap)) == Some((2, (rows + 1) / 2)));
        }
    }
    kani::cover!(cap == SPLIT_FOUR && split);
    kani::cover!(cap == SPLIT_FOUR && rows == 3 && !split);
    if let Some((mb, groups)) = verify_layout(rows, cap) {
        assert!(mb >= 2 && mb <= cap && groups >= 1 && groups <= 8);
        assert!(16 * mb <= 256 && mb * groups >= rows && mb * (groups - 1) < rows);
        kani::cover!(groups == 2 && mb == 8);
        kani::cover!(groups * mb > rows);
    } else {
        assert!(!(2..=16).contains(&rows) || !matches!(cap, 2 | 4 | 8));
    }
}

#[test]
fn lfm3_verify_layout_checks_tails() {
    for rows in 1..=17 {
        assert_eq!(split_columns(rows, SPLIT_FOUR), rows == 4);
        assert_eq!(split_columns(rows, 16), rows == 16);
        assert!(!split_columns(rows, 4));
        assert_eq!(
            verify_layout(rows, fallback_cap(SPLIT_FOUR)),
            verify_layout(rows, 2)
        );
    }
    for cap in [2, 4, 8] {
        for rows in 2..=16 {
            let (mb, groups) = verify_layout(rows, cap).unwrap();
            assert!((2..=cap).contains(&mb));
            assert_eq!(
                (0..groups)
                    .flat_map(|g| g * mb..((g + 1) * mb).min(rows))
                    .collect::<Vec<_>>(),
                (0..rows).collect::<Vec<_>>()
            );
        }
    }
    for (rows, cap) in [(i32::MAX, 8), (1, 4), (5, 0), (9, 16), (2, i32::MIN)] {
        assert!(verify_layout(rows, cap).is_none());
    }
}

#[cfg(any(feature = "mlx", test, kani))]
pub(crate) fn path_mask(path: &[i32]) -> Option<u32> {
    if path.is_empty() || path.len() > 16 || path[0] != 0 {
        return None;
    }
    let mut mask = 0u32;
    for &r in path {
        if !(0..16).contains(&r) || (1u32 << r) <= mask {
            return None;
        }
        mask |= 1u32 << r;
    }
    Some(mask)
}

#[cfg(kani)]
#[kani::proof]
#[kani::unwind(18)]
fn lfm3_dflash_mask_bounds() {
    let p: [i32; 16] = kani::any();
    let n: usize = kani::any();
    kani::assume(n <= 16);
    if let Some(mask) = path_mask(&p[..n]) {
        assert!(mask <= 65535 && mask & 1 == 1 && mask.count_ones() as usize == n);
        for &r in &p[..n] {
            assert!(r >= 0 && r < 16 && mask & (1 << r) != 0);
        }
        kani::cover!(n == 16);
        kani::cover!(mask == 32769);
    }
}

#[test]
fn lfm3_dflash_mask_rejects_bad_order() {
    assert_eq!(path_mask(&[0, 2, 15]), Some(32773));
    for p in [&[][..], &[0, 1, 1], &[0, 2, 1], &[1], &[0, -1], &[0, 16]] {
        assert_eq!(path_mask(p), None);
    }
}

/// Validate a parent chain before using its indices in cache gathers.
#[cfg(any(feature = "mlx", test, kani))]
pub(crate) fn tree_path(parents: &[usize], mut row: usize) -> Option<Vec<i32>> {
    if parents.len() > 16 || row >= parents.len() || parents[0] != 0 {
        return None;
    }
    let mut path = vec![row as i32];
    while row != 0 {
        let parent = parents[row];
        if parent >= row {
            return None;
        }
        row = parent;
        path.push(row as i32);
    }
    path.reverse();
    Some(path)
}

#[cfg(kani)]
#[kani::proof]
#[kani::unwind(18)]
fn lfm3_dflash_path_bounds() {
    let parents: [u8; 16] = kani::any();
    let row: u8 = kani::any();
    if let Some(path) = tree_path(&parents.map(usize::from), row as usize) {
        assert!(path.len() <= 16 && path[0] == 0);
        assert_eq!(path.last(), Some(&i32::from(row)));
        for i in 1..path.len() {
            assert!(path[i] > path[i - 1] && path[i] < 16);
            assert_eq!(parents[path[i] as usize], path[i - 1] as u8);
        }
        kani::cover!(path.len() == 16);
        kani::cover!(path.len() == 2 && row == 15);
    }
}

#[test]
fn lfm3_dflash_tree_path_checks_ancestry() {
    assert_eq!(tree_path(&[0, 0, 0, 1, 2], 4), Some(vec![0, 2, 4]));
    for (parents, row) in [
        (&[][..], 0),
        (&[1], 0),
        (&[0, 1], 1),
        (&[0, 2, 1], 2),
        (&[0], 1),
        (&[0; 17], 1),
    ] {
        assert!(tree_path(parents, row).is_none());
    }
}

/// A block consumes its anchor and at most fifteen proposals. Reserve one
/// output draw per row, including the bonus draw after a complete match.
#[cfg(any(feature = "mlx", test, kani))]
fn draft_width(remaining: usize, room: usize, selected: usize) -> usize {
    remaining.min(room).saturating_sub(1).min(selected).min(15)
}

#[cfg(any(feature = "mlx", test, kani))]
fn draft_capacity(start: i32, rows: i32) -> Option<i32> {
    let end = start.checked_add(rows)?;
    (start >= 0 && rows > 0 && end <= 32768).then(|| (end + 255) & !255)
}

// Each sample covers a complete GPU pair, including a wasted second
// cycle if its certificate failed. No timing state crosses a reset.
#[cfg(any(feature = "mlx", test, kani))]
#[derive(Default)]
struct PairCosts {
    seen: [u32; 3],
    ns: [u64; 3],
    positions: [u64; 3],
    pending: Option<(usize, i32, u64)>,
}

#[cfg(any(feature = "mlx", test, kani))]
impl PairCosts {
    fn finish(&mut self, end: i32) {
        let Some((width, start, ns)) = self.pending.take() else {
            return;
        };
        let i = match width {
            3 => 0,
            7 => 1,
            15 => 2,
            _ => return,
        };
        let delta = i64::from(end) - i64::from(start);
        if !(1..=2 * (width as i64 + 1)).contains(&delta) || ns == 0 {
            return;
        }
        if self.seen[i] != 0 {
            self.ns[i] = self.ns[i].saturating_add(ns);
            self.positions[i] = self.positions[i].saturating_add(delta as u64);
        }
        self.seen[i] = self.seen[i].saturating_add(1);
    }

    fn choose(&self, max_width: usize) -> usize {
        let count = match max_width {
            0..=2 => return max_width,
            3..=6 => return 3,
            7..=14 => 2,
            _ => 3,
        };
        let widths = [3, 7, 15];
        let mut best = 0;
        let mut total = 0u64;
        for (i, &width) in widths.iter().enumerate().take(count) {
            if self.seen[i] < 2 {
                return width;
            }
            total += u64::from(self.seen[i]);
            if u128::from(self.ns[i]) * u128::from(self.positions[best])
                < u128::from(self.ns[best]) * u128::from(self.positions[i])
            {
                best = i;
            }
        }
        if total.is_multiple_of(12) {
            best = (total / 12) as usize % count;
        }
        widths[best]
    }
}

#[cfg(kani)]
#[kani::proof]
#[kani::unwind(5)]
fn df20_bounds() {
    let (start, rows, end, width, ns) = kani::any();
    if let Some(cap) = draft_capacity(start, rows) {
        assert!(start >= 0 && rows > 0 && start + rows <= cap && cap <= 32768);
        assert!(cap % 256 == 0 && cap - (start + rows) < 256);
        kani::cover!(start == 32752 && rows == 16);
    }
    let mut costs = PairCosts {
        seen: kani::any(),
        pending: Some((width, start, ns)),
        ..Default::default()
    };
    costs.finish(end);
    assert!(costs.pending.is_none());
    kani::cover!(costs.positions[2] == 32);
    let selected = costs.choose(width);
    assert!(selected <= width && selected <= 15);
    kani::cover!(selected == 7);
    kani::cover!(selected == 15);
}

#[test]
fn df20_policy() {
    assert_eq!(draft_capacity(i32::MAX, 1), None);
    assert_eq!(draft_capacity(0, 0), None);
    assert_eq!(draft_capacity(-1, 10), None);
    assert_eq!(draft_capacity(32768, 1), None);
    assert_eq!(draft_capacity(256, 1), Some(512));
    let mut c = PairCosts::default();
    for (width, positions, ns) in [(3, 2, 20), (7, 8, 24), (15, 10, 50)] {
        for time in [u64::MAX, ns] {
            assert_eq!(c.choose(15), width);
            c.pending = Some((width, 12, time));
            c.finish(12 + positions);
        }
    }
    assert_eq!(c.ns, [20, 24, 50]);
    assert_eq!(c.choose(15), 7);
    assert_eq!(c.choose(6), 3);
    c.pending = Some((3, 50, 1));
    c.finish(59);
    assert_eq!(c.seen, [2; 3]);
    c.seen = [8; 3];
    assert_eq!(c.choose(15), 15);
}

/// Number of accepted proposals, excluding the anchor, across twelve
/// completed trees. A four-row Q5 verifier plus draft costs about two AR
/// steps. Wider trees need extra groups, so require sustained saturation.
#[cfg(any(feature = "mlx", test, kani))]
#[derive(Clone, Copy, Debug, Default)]
struct DraftBudget {
    wide: bool,
    blocks: u8,
    hits: u8,
    pause: u8,
}

#[cfg(any(feature = "mlx", test, kani))]
impl DraftBudget {
    const MAX_PAUSE: u8 = 96;

    // DF22: sample only short blocks. Seven matches in eight blocks
    // yield 1.875 tokens/block, close to the observed break-even point.
    // Keep borderline windows active to avoid paying for frequent resumes.
    fn observe_short(&mut self, accepted: usize) {
        self.wide = false;
        self.hits = self.hits.saturating_add(accepted.min(3) as u8);
        self.blocks = self.blocks.saturating_add(1);
        if self.blocks >= 8 {
            self.pause = 16 * 7u8.saturating_sub(self.hits).min(4);
            self.blocks = 0;
            self.hits = 0;
        }
    }

    fn observe(&mut self, accepted: usize) {
        self.hits = self.hits.saturating_add(accepted.min(7) as u8);
        self.blocks = self.blocks.saturating_add(1);
        if self.blocks >= 12 {
            if self.wide {
                self.wide = self.hits >= 21;
            } else if self.hits < 11 {
                // A small deficit warrants an early probe. With repeated
                // misses amortize the next probe over a longer AR interval.
                self.pause = 24 * (11 - self.hits).min(Self::MAX_PAUSE / 24);
            } else {
                self.wide = self.hits >= 24;
            }
            self.hits = 0;
            self.blocks = 0;
        }
    }

    fn select(&mut self, cap: usize) -> usize {
        if self.pause > 0 {
            self.pause -= 1;
            return 0;
        }
        cap.min(if self.wide { 7 } else { 3 })
    }
}

#[cfg(kani)]
#[kani::proof]
fn df22_short_budget() {
    let mut budget = DraftBudget {
        blocks: kani::any(),
        hits: kani::any(),
        ..Default::default()
    };
    let accepted: usize = kani::any();
    let cap: usize = kani::any();
    kani::assume(budget.blocks < 8 && budget.hits <= 3 * budget.blocks);
    kani::assume(accepted <= 3 && (3..=15).contains(&cap));
    let old = budget;
    budget.observe_short(accepted);
    assert!(budget.blocks < 8 && budget.hits <= 3 * budget.blocks);
    assert!(budget.pause <= 64 && budget.pause <= DraftBudget::MAX_PAUSE);
    let pause = budget.pause;
    let width = budget.select(cap);
    if old.blocks == 7 && usize::from(old.hits) + accepted < 7 {
        assert!(width == 0 && budget.pause + 1 == pause);
    } else {
        assert!(width == 3 && pause == 0);
    }
    kani::cover!(pause == 64);
    kani::cover!(pause == 16);
    kani::cover!(old.blocks == 7 && width == 3);
}

#[cfg(kani)]
#[kani::proof]
fn df22_bank_layout() {
    let (rows, bits, elements, tiles) = kani::any();
    if !ffn_bank4(rows, bits, elements, tiles) {
        return;
    }
    assert!(rows == 4 && (4..=6).contains(&bits));
    let (group, lane): (i32, i32) = kani::any();
    if (0..tiles * 2).contains(&group) && (0..32).contains(&lane) {
        let word = lane * 2 + group % 2;
        let output = (group / 2) * 16 + (group % 2) * 8 + lane / 4;
        assert!((0..64).contains(&word) && (0..tiles * 16).contains(&output));
        assert!(output == group * 8 + lane / 4);
        let end = (word as usize + 1) * 4 * bits;
        let last = (end - 1) / 32;
        let shift = 32 * (last + 1) - end;
        assert!(last < 8 * bits && shift <= 28 && 3 * bits < 32);
        kani::cover!(group == 959 && word == 63);
        kani::cover!(tiles == 128 && shift == 28);
    }
}

#[test]
fn df22_short_windows() {
    for total in 0..=24 {
        let mut b = DraftBudget::default();
        for i in 0..8 {
            assert_eq!(b.select(15), 3);
            b.observe_short((total + 7 - i) / 8);
        }
        let pause = match total {
            0..=3 => 64,
            4 => 48,
            5 => 32,
            6 => 16,
            _ => 0,
        };
        for _ in 0..pause {
            assert_eq!(b.select(3), 0);
        }
        assert_eq!((b.select(15), b.blocks, b.hits), (3, 0, 0));
    }
}

#[test]
fn df22_bank_shapes() {
    for (input, output) in [(2048, 7680), (7680, 2048)] {
        for k in 4..=6 {
            assert!(ffn_bank4(4, k, input * 4, output / 16));
        }
        assert!(!ffn_bank4(4, 7, input * 4, output / 16));
        assert!(!ffn_bank4(8, 5, input * 4, output / 16));
        assert!(!ffn_bank4(4, 5, input * 4, output / 8));
    }
}

#[cfg(kani)]
#[kani::proof]
fn df13_policy() {
    let mut b = DraftBudget {
        wide: kani::any(),
        blocks: kani::any(),
        hits: kani::any(),
        pause: 0,
    };
    let old = b;
    let (hits, cap, remaining, room): (usize, usize, usize, usize) = kani::any();
    b.observe(hits);
    assert!(b.blocks < 12 && b.pause <= DraftBudget::MAX_PAUSE);
    if old.blocks == 11 && !old.wide {
        let total = usize::from(old.hits) + hits.min(7);
        assert_eq!(
            b.pause,
            match total {
                0..=7 => 96,
                8 => 72,
                9 => 48,
                10 => 24,
                _ => 0,
            }
        );
    }
    let selected = b.select(cap);
    let width = draft_width(remaining, room, selected);
    assert!(selected <= 7 && selected <= cap && width <= selected);
    if width > 0 {
        assert!(width < remaining && width < room);
    }
    if old.blocks == 11 && !old.wide && cap >= 7 {
        let total = usize::from(old.hits) + hits.min(7);
        assert_eq!(
            selected,
            if total < 11 {
                0
            } else if total >= 24 {
                7
            } else {
                3
            }
        );
    }
    kani::cover!(old.blocks == 11 && selected == 7 && width == 7 && !old.wide);
    kani::cover!(old.blocks == 11 && b.pause == 23);
    kani::cover!(old.blocks == 11 && b.pause == 95);
    kani::cover!(old.blocks == 11 && old.wide && width == 3 && !b.wide);
    b.pause = kani::any();
    let pause = b.pause;
    let next = b.select(cap);
    if pause > 0 {
        assert!(next == 0 && b.pause == pause - 1);
    }
    kani::cover!(pause == 1 && b.pause == 0);
}

#[test]
fn df13_thresholds() {
    for total in 0..=36 {
        let mut b = DraftBudget::default();
        for i in 0..12 {
            assert_eq!(b.select(15), 3);
            b.observe((total + 11 - i) / 12);
        }
        let duration = match total {
            0..=7 => 96,
            8 => 72,
            9 => 48,
            10 => 24,
            _ => 0,
        };
        for _ in 0..duration {
            assert_eq!(b.select(15), 0);
        }
        for cap in 1..=15 {
            assert_eq!(b.select(cap), cap.min(if total >= 24 { 7 } else { 3 }));
        }
        for _ in 0..12 {
            b.observe(1);
        }
        assert_eq!(b.select(15), 3);
    }
}

#[cfg(any(feature = "mlx", test, kani))]
fn pair_fits(remaining: usize, room: usize, width: usize, rows: usize) -> bool {
    (1..=15).contains(&width)
        && (2..=width + 1).contains(&rows)
        && remaining > width + rows
        && room >= 16 + rows
}

#[cfg(kani)]
#[kani::proof]
fn lfm3_dflash_pair_budget() {
    let remaining = kani::any();
    let room = kani::any();
    let width = kani::any();
    let rows = kani::any();
    let used: usize = kani::any();
    if pair_fits(remaining, room, width, rows) && used > 0 && used <= rows {
        assert!(used + 16 <= room && rows * 2 <= 32 && used + width < remaining);
        assert_eq!(draft_width(remaining - used, room - used, width), width);
        kani::cover!(rows == 16 && used == 16 && room == 32);
        kani::cover!(rows == 2 && remaining == 4);
    }
}

#[test]
fn lfm3_dflash_pair_limits() {
    for w in 1..=15 {
        for n in 2..=w + 1 {
            assert!(pair_fits(w + n + 1, n + 16, w, n));
            assert!(!pair_fits(w + n, n + 16, w, n));
            assert!(!pair_fits(w + n + 1, n + 15, w, n));
        }
    }
    assert!(!pair_fits(usize::MAX, usize::MAX, usize::MAX, 16));
}

#[cfg(kani)]
#[kani::proof]
fn lfm3_dflash_width_never_overruns() {
    let remaining: usize = kani::any();
    let room: usize = kani::any();
    let selected: usize = kani::any();
    let width = draft_width(remaining, room, selected);
    assert!(width <= 15 && width <= selected);
    if width > 0 {
        assert!(width + 1 <= remaining && width + 1 <= room);
    }
    assert_eq!(width == 0, selected == 0 || remaining < 2 || room < 2);
    kani::cover!(width == 15);
    kani::cover!(width == 0 && remaining == usize::MAX);
}

#[test]
fn lfm3_dflash_width_respects_both_budgets() {
    for a in (0..18).chain([usize::MAX]) {
        for b in (0..18).chain([usize::MAX]) {
            for w in 1..=15 {
                assert_eq!(
                    draft_width(a, b, w),
                    (2..=w + 1).filter(|&n| n <= a && n <= b).count()
                );
            }
        }
    }
}
// Reference: LiquidAI/LFM3-1.7B and LFM3-VL-2B (Apache-2.0 model code).

/// The sliding window counts the query itself. Subtract only after ordering.
pub fn window_contains(query: u32, key: u32, window: u32) -> bool {
    key <= query && query - key < window
}

#[cfg(any(feature = "mlx", test, kani))]
pub(crate) fn unmasked_step(time: i32, keys: i32, window: i32) -> bool {
    time == 1 && keys > 0 && keys <= window
}

/// Submit the first layer immediately, then each full block before the last layer.
#[cfg(any(feature = "mlx", test, kani))]
pub(crate) fn ar_submit(index: usize, layers: usize, stride: usize) -> bool {
    matches!(stride, 4 | 8)
        && index < layers
        && index + 1 < layers
        && (index == 0 || (index + 1).is_multiple_of(stride))
}

#[cfg(any(feature = "mlx", test, kani))]
pub(crate) fn ar_tile(nt: i32, tiles: i32, bits: usize, mcg: bool, sg: i32, enabled: bool) -> i32 {
    if enabled && nt == 4 && tiles > 0 && tiles % 4 == 0 && bits == 8 && mcg && sg == 8 {
        2
    } else {
        nt
    }
}

#[cfg(kani)]
#[kani::proof]
fn lfm3_ar_tile_bounds() {
    let (nt, tiles, bits, mcg, sg, enabled): (i32, i32, usize, bool, i32, bool) = kani::any();
    let selected = ar_tile(nt, tiles, bits, mcg, sg, enabled);
    if selected != nt {
        assert!(enabled && mcg && bits == 8 && sg == 8 && nt == 4 && selected == 2);
        assert!(tiles > 0 && tiles / selected * selected == tiles);
        assert_eq!(tiles / selected, (tiles / nt) * 2);
        kani::cover!(tiles == 960);
        kani::cover!(tiles == 128);
    }
    kani::cover!(!enabled && nt == 4 && selected == 4);
}

#[test]
fn ar_tile_only_halves_full_mcg8_groups() {
    for tiles in [-4, 0, 1, 2, 3, 4, 128, 960, i32::MAX] {
        let expected = if matches!(tiles, 4 | 128 | 960) { 2 } else { 4 };
        assert_eq!(ar_tile(4, tiles, 8, true, 8, true), expected);
        assert_eq!(ar_tile(4, tiles, 8, true, 8, false), 4);
        assert_eq!(ar_tile(4, tiles, 8, false, 8, true), 4);
        assert_eq!(ar_tile(4, tiles, 4, true, 8, true), 4);
        assert_eq!(ar_tile(1, tiles, 8, true, 8, true), 1);
    }
}

#[cfg(kani)]
#[kani::proof]
fn lfm3_ar_submission_bounds() {
    let (index, layers, stride): (usize, usize, usize) = kani::any();
    let submit = ar_submit(index, layers, stride);
    if submit {
        assert!(index < layers && layers - index > 1);
        assert!(stride == 4 || stride == 8);
        assert!(index == 0 || (index & (stride - 1)) == stride - 1);
    }
    kani::cover!(submit && index == 0 && stride == 4);
    kani::cover!(submit && index == 15 && stride == 8);
    kani::cover!(!submit && index == 23 && layers == 24 && stride == 4);
}

#[test]
fn ar_submission_schedule() {
    let indices = |stride| {
        (0..26)
            .filter(|&i| ar_submit(i, 24, stride))
            .collect::<Vec<_>>()
    };
    assert_eq!(indices(4), [0, 3, 7, 11, 15, 19]);
    assert_eq!(indices(8), [0, 7, 15]);
    assert!(indices(0).is_empty() && indices(3).is_empty());
    assert!(!ar_submit(usize::MAX, usize::MAX, 4));
}

#[cfg(kani)]
#[kani::proof]
fn lfm3_ar_window_covers_all_keys() {
    let (time, keys, window, key): (i32, i32, i32, u32) = kani::any();
    if unmasked_step(time, keys, window) {
        assert!(time == 1 && keys > 0 && window > 0);
        if key < keys as u32 {
            assert!(window_contains((keys - 1) as u32, key, window as u32));
            kani::cover!(keys == 256 && window == 256 && key == 0);
        }
    }
    kani::cover!(time == 1 && keys == 257 && window == 256 && !unmasked_step(time, keys, window));
}

#[test]
fn ar_mask_only_skips_all_visible_rows() {
    for keys in [1, 2, 255, 256, 257, 512] {
        for time in [1, 2, 24] {
            let all = time == 1 && (0..keys).all(|k| window_contains(keys - 1, k, 256));
            assert_eq!(unmasked_step(time, keys as i32, 256), all);
        }
    }
    assert!(!unmasked_step(1, 0, 256));
    assert!(!unmasked_step(1, 1, 0));
}

#[cfg(any(feature = "mlx", test, kani))]
pub(crate) fn reconstruction_elements(input: i32, output: i32, bits: usize) -> Option<i32> {
    if bits != 8
        || !matches!(
            (input, output),
            (2048, 7680) | (7680, 2048) | (2048, 6144) | (2048, 2048)
        )
    {
        return None;
    }
    input.checked_mul(output)
}

#[cfg(any(feature = "mlx", test, kani))]
pub(crate) fn reconstructed_prefill_allowed(
    rows: i32,
    input: i32,
    output: i32,
    bits: usize,
) -> bool {
    rows <= 256
        && rows >= if output == 2048 { 128 } else { 256 }
        && reconstruction_elements(input, output, bits).is_some()
}

#[cfg(any(feature = "mlx", test, kani))]
pub(crate) fn grouped_prefill_layout(rows: i32, input: i32, widths: &[i32]) -> Option<[i32; 3]> {
    if rows < 24 || input != 2048 || (widths != [7680, 7680] && widths != [2048, 512, 512]) {
        return None;
    }
    let groups = i32::try_from(widths.len()).ok()?;
    let output = widths
        .iter()
        .try_fold(0i32, |sum, width| sum.checked_add(*width))?;
    let padded = rows.checked_add(31)? / 32 * 32;
    padded.checked_mul(input)?.checked_mul(groups)?;
    padded.checked_mul(output)?;
    Some([padded, output, groups])
}

#[test]
fn prefill_prototypes_reject_invalid_shapes_and_overflow() {
    assert_eq!(reconstruction_elements(2048, 7680, 8), Some(15728640));
    assert!(reconstructed_prefill_allowed(128, 7680, 2048, 8));
    assert!(!reconstructed_prefill_allowed(127, 7680, 2048, 8));
    assert!(!reconstructed_prefill_allowed(128, 2048, 6144, 8));
    assert!(reconstructed_prefill_allowed(256, 2048, 6144, 8));
    assert!(!reconstructed_prefill_allowed(257, 2048, 6144, 8));
    assert!(reconstruction_elements(2048, 7680, 7).is_none());
    assert!(reconstruction_elements(i32::MAX - 127, 2048, 8).is_none());
    assert_eq!(
        grouped_prefill_layout(66, 2048, &[2048, 512, 512]),
        Some([96, 3072, 3])
    );
    assert!(grouped_prefill_layout(23, 2048, &[7680, 7680]).is_none());
    assert!(grouped_prefill_layout(256, 2048, &[7680, 512]).is_none());
    assert!(grouped_prefill_layout(i32::MAX, 2048, &[7680, 7680]).is_none());
}

#[cfg(kani)]
#[kani::proof]
fn lfm3_reconstruction_grid_and_trellis_bounds_are_checked() {
    let input: i32 = kani::any();
    let output: i32 = kani::any();
    let bits: usize = kani::any();
    let rows: i32 = kani::any();
    assert_eq!(
        reconstructed_prefill_allowed(rows, input, output, bits),
        rows <= 256
            && rows >= if output == 2048 { 128 } else { 256 }
            && bits == 8
            && matches!(
                (input, output),
                (2048, 7680) | (7680, 2048) | (2048, 6144) | (2048, 2048)
            )
    );
    let elements = reconstruction_elements(input, output, bits);
    let count = i64::from(input) * i64::from(output);
    assert_eq!(
        elements.is_some(),
        bits == 8
            && matches!(
                (input, output),
                (2048, 7680) | (7680, 2048) | (2048, 6144) | (2048, 2048)
            )
            && count <= i64::from(i32::MAX)
    );
    if let Some(elements) = elements {
        let index: u32 = kani::any();
        if index < elements as u32 {
            let row = index / output as u32;
            let col = index % output as u32;
            assert!(row < input as u32 && col < output as u32);
            let tile = (row / 16) * (output as u32 / 16) + col / 16;
            assert!(u64::from(tile) * 64 + 63 < elements as u64 / 4);
        }
        kani::cover!(input == 2048 && output == 7680);
    }
    kani::cover!(input == 2048 && output == 2048 && bits == 7 && elements.is_none());
}

#[cfg(kani)]
#[kani::proof]
#[kani::unwind(13)]
fn lfm3_grouped_prefill_keeps_all_groups_tiles_and_padding_in_bounds() {
    let rows: i32 = kani::any();
    let input: i32 = kani::any();
    let a: i32 = kani::any();
    let b: i32 = kani::any();
    let c: i32 = kani::any();
    let triple: bool = kani::any();
    let widths = [a, b, c];
    let selected = &widths[..if triple { 3 } else { 2 }];
    let result = grouped_prefill_layout(rows, input, selected);
    let padded_wide = (i64::from(rows) + 31) / 32 * 32;
    let groups_wide = if triple { 3 } else { 2 };
    let output_wide = if triple { 3072 } else { 15360 };
    let valid = rows >= 24
        && input == 2048
        && (selected == [7680, 7680] || selected == [2048, 512, 512])
        && i64::from(rows) + 31 <= i64::from(i32::MAX)
        && padded_wide * 2048 * groups_wide <= i64::from(i32::MAX)
        && padded_wide * output_wide <= i64::from(i32::MAX);
    assert_eq!(result.is_some(), valid);
    if let Some([padded, output, groups]) = result {
        assert!(rows >= 24 && padded >= rows && padded - rows < 32 && padded % 32 == 0);
        assert!(
            input == 2048 && ((groups == 2 && output == 15360) || (groups == 3 && output == 3072))
        );
        assert!(i64::from(padded) * i64::from(input) * i64::from(groups) <= i64::from(i32::MAX));
        assert!(i64::from(padded) * i64::from(output) <= i64::from(i32::MAX));
        kani::cover!(rows == 66 && groups == 3 && padded == 96);
        kani::cover!(rows == 256 && groups == 2 && padded == 256);
    }
    kani::cover!(rows == 1 && grouped_prefill_layout(rows, input, &widths).is_none());
}

#[cfg(any(feature = "mlx", test, kani))]
pub(crate) fn short_conv_sizes(dim: i32) -> Option<[i32; 2]> {
    if dim <= 0 {
        return None;
    }
    dim.checked_mul(7)?;
    Some([dim.checked_mul(3)?, dim.checked_mul(6)?])
}

#[cfg(any(feature = "mlx", test, kani))]
pub(crate) fn attention_gate_sizes(time: i32, heads: i32, dim: i32) -> Option<[i32; 2]> {
    if time <= 0 || heads <= 0 || dim <= 0 {
        return None;
    }
    let gates = time.checked_mul(heads)?;
    Some([gates, gates.checked_mul(dim)?])
}

/// Raster coordinates to the merge-block order used by the vision checkpoint.
pub fn patch_index(row: u32, column: u32, height: u32, width: u32, merge: u32) -> Option<u32> {
    if merge == 0
        || height == 0
        || width == 0
        || !height.is_multiple_of(merge)
        || !width.is_multiple_of(merge)
        || row >= height
        || column >= width
    {
        return None;
    }
    height.checked_mul(width)?;
    Some(
        ((row / merge) * (width / merge) + column / merge) * merge * merge
            + (row % merge) * merge
            + column % merge,
    )
}

/// Decoded, normalized patches; no device arrays or retained file handles.
pub struct PreparedImage {
    pub height: u32,
    pub width: u32,
    pub patches: Vec<f32>,
}
impl PreparedImage {
    pub fn token_count(&self) -> usize {
        (u64::from(self.height) * u64::from(self.width) / 4) as usize
    }

    /// SPEED-2026-12-07-QWEN4-IMAGE-PCACHE: SHA-256 of the grid and of every patch value's bits,
    /// so that a prompt state computed from this image is resumed only for the same image (its
    /// placeholder tokens alone do not tell two images apart).
    pub fn digest(&self) -> [u8; 32] {
        use sha2::{Digest, Sha256};
        let mut hasher = Sha256::new();
        hasher.update(self.height.to_le_bytes());
        hasher.update(self.width.to_le_bytes());
        hasher.update((self.patches.len() as u64).to_le_bytes());
        let mut bytes = Vec::with_capacity(self.patches.len().min(1 << 16) * 4);
        for chunk in self.patches.chunks(1 << 16) {
            bytes.clear();
            bytes.extend(chunk.iter().flat_map(|value| value.to_bits().to_le_bytes()));
            hasher.update(&bytes);
        }
        hasher.finalize().into()
    }
}

#[cfg(feature = "mlx")]
mod runtime {
    use super::PreparedImage;
    use crate::{
        array::{Array, Dtype},
        checkpoint::Checkpoint,
        lfm2::Lfm2,
        lfm3_vision::Vision,
    };
    use anyhow::{Context, Result, ensure};
    use serde_json::Value;

    pub(crate) struct Rope {
        inverse: Vec<f32>,
        dim: i32,
    }

    // Scoped to a single host tree or decode step, fixing offset and depths.
    // Sliding and full attention may use different frequency tables.
    #[derive(Default)]
    pub(crate) struct TreeRotations(std::cell::RefCell<Vec<(Vec<f32>, Array, Array)>>);

    impl TreeRotations {
        pub(crate) fn apply(
            &self,
            rope: &Rope,
            q: &Array,
            k: &Array,
            offset: i32,
            depths: &[usize],
        ) -> Result<(Array, Array)> {
            ensure!(rope.dim == 128 && depths.len() == q.shape()[1] as usize);
            let mut tables = self.0.borrow_mut();
            if let Some((_, cos, sin)) = tables.iter().find(|(freq, _, _)| *freq == rope.inverse) {
                return crate::lfm3_kernels::tree_rope(q, k, cos, sin);
            }
            let angles = rope.depth_angles(offset, depths);
            ensure!(angles.iter().all(|v| v.is_finite()));
            let (cos, sin) = rotation(&angles, depths.len() as i32, 128)?;
            let pair = crate::lfm3_kernels::tree_rope(q, k, &cos, &sin)?;
            tables.push((rope.inverse.clone(), cos, sin));
            Ok(pair)
        }
    }
    impl Rope {
        pub(crate) fn from_config(value: &Value, kind: &str, dim: i32) -> Result<Self> {
            let params = &value[kind];
            ensure!(
                params["rope_type"] == "default",
                "unsupported LFM3 RoPE type"
            );
            let theta = params["rope_theta"]
                .as_f64()
                .context("missing LFM3 RoPE theta")?;
            let factor = params
                .get("partial_rotary_factor")
                .map_or(Some(1.), Value::as_f64)
                .context("invalid LFM3 partial rotary factor")?;
            ensure!(
                theta.is_finite()
                    && theta > 0.
                    && factor.is_finite()
                    && factor > 0.
                    && factor <= 1.,
                "invalid LFM3 RoPE parameters"
            );
            ensure!(dim > 0 && dim % 2 == 0, "invalid LFM3 rotary dimensions");
            let count = (factor * f64::from(dim)) as i32 / 2;
            let inverse = (0..dim / 2)
                .map(|i| {
                    if i < count {
                        theta.powf(-f64::from(2 * i) / f64::from(dim)) as f32
                    } else {
                        0.
                    }
                })
                .collect();
            Ok(Self { inverse, dim })
        }
        pub(crate) fn apply(&self, x: &Array, offset: i32) -> Result<Array> {
            let time = x.shape()[2];
            let angles = (0..time)
                .flat_map(|t| self.inverse.iter().map(move |f| (offset + t) as f32 * f))
                .collect::<Vec<_>>();
            rotate(x, &angles, self.dim)
        }

        pub(crate) fn apply_device_depths(
            &self,
            x: &Array,
            offset: i32,
            indices: &Array,
        ) -> Result<Array> {
            let angles = (0..32)
                .flat_map(|t| self.inverse.iter().map(move |f| (offset + t) as f32 * f))
                .collect::<Vec<_>>();
            let (cos, sin) = rotation(&angles, 32, self.dim)?;
            rotate_with(x, &cos.take(indices, 2)?, &sin.take(indices, 2)?, self.dim)
        }

        pub(crate) fn apply_depths(
            &self,
            x: &Array,
            offset: i32,
            depths: &[usize],
        ) -> Result<Array> {
            rotate(x, &self.depth_angles(offset, depths), self.dim)
        }

        fn depth_angles(&self, offset: i32, depths: &[usize]) -> Vec<f32> {
            depths
                .iter()
                .flat_map(|&t| {
                    self.inverse
                        .iter()
                        .map(move |f| (offset + t as i32) as f32 * f)
                })
                .collect()
        }
    }

    /// Half-split pairing over the full head: partial RoPE zeroes the tail
    /// frequencies, rather than pairing the prefix as a smaller rotary head.
    pub(crate) fn rotate(x: &Array, angles: &[f32], dim: i32) -> Result<Array> {
        ensure!(
            x.shape().len() == 4 && x.shape()[3] == dim && dim > 0 && dim % 2 == 0,
            "invalid rotary input"
        );
        let time = x.shape()[2];
        ensure!(
            angles.len() == time as usize * (dim / 2) as usize
                && angles.iter().all(|a| a.is_finite()),
            "invalid rotary angles"
        );
        let (cos, sin) = rotation(angles, time, dim)?;
        rotate_with(x, &cos, &sin, dim)
    }

    /// The `[1, 1, time, dim / 2]` cosines and sines of `angles` that [`rotate_with`] reads.
    pub(crate) fn rotation(angles: &[f32], time: i32, dim: i32) -> Result<(Array, Array)> {
        let cos = Array::from_f32(
            &angles.iter().map(|a| a.cos()).collect::<Vec<_>>(),
            &[1, 1, time, dim / 2],
        )?;
        let sin = Array::from_f32(
            &angles.iter().map(|a| a.sin()).collect::<Vec<_>>(),
            &[1, 1, time, dim / 2],
        )?;
        Ok((cos, sin))
    }

    /// SPEED-2026-12-07-QWEN4-VISION-EXACT: [`rotate`] with its cosines and sines built once
    /// ([`rotation`]), for inputs rotated by the same angles.
    pub(crate) fn rotate_with(x: &Array, cos: &Array, sin: &Array, dim: i32) -> Result<Array> {
        ensure!(
            x.shape().len() == 4
                && x.shape()[3] == dim
                && dim > 0
                && dim % 2 == 0
                && cos.shape() == [1, 1, x.shape()[2], dim / 2]
                && sin.shape() == cos.shape(),
            "invalid rotary input"
        );
        let a = x.slice(3, 0, dim / 2)?.astype(Dtype::Float32)?;
        let b = x.slice(3, dim / 2, dim)?.astype(Dtype::Float32)?;
        let left = a.mul(cos)?.add(&b.mul(sin)?.negative()?)?;
        let right = b.mul(cos)?.add(&a.mul(sin)?)?;
        Array::concatenate(&[&left, &right], 3)?.astype(x.dtype())
    }

    pub(crate) fn sliding_mask(time: i32, keys: i32, window: i32) -> Result<Array> {
        ensure!(
            time > 0 && keys >= time && window > 0,
            "invalid LFM3 sliding attention shape"
        );
        let count = (time as usize)
            .checked_mul(keys as usize)
            .context("attention mask overflow")?;
        let mut mask = Vec::with_capacity(count);
        for row in 0..time {
            for key in 0..keys {
                mask.push(
                    if super::window_contains((keys - time + row) as u32, key as u32, window as u32)
                    {
                        0.
                    } else {
                        f32::NEG_INFINITY
                    },
                );
            }
        }
        Array::from_f32(&mask, &[time, keys])
    }

    /// LFM3-PLD: greedy decoding that verifies prompt-lookup continuations on
    /// the target. Every emitted ID is the target's T1 argmax; only the number
    /// of weight reads changes.
    pub struct PromptLookup {
        history: Vec<u32>,
        queue: std::collections::VecDeque<u32>,
        /// L4+L3 (`v2`): whole-context n-gram index, two-ID matches.
        index: Option<crate::speculative::NgramIndex>,
        /// L4+L3: steps without a proposal use the certified greedy head.
        certified_steps: bool,
        pub blocks: usize,
        pub proposed: usize,
        pub accepted: usize,
        /// Certified-head steps without a proposal: `[certified, fallback]`.
        pub certified: [usize; 2],
    }

    impl PromptLookup {
        pub fn new(prompt: &[u32]) -> Self {
            Self {
                history: prompt.to_vec(),
                queue: Default::default(),
                index: None,
                certified_steps: false,
                blocks: 0,
                proposed: 0,
                accepted: 0,
                certified: [0; 2],
            }
        }

        /// L4+L3: proposals from `NgramIndex` instead of the 7+1-ID match
        /// over the last 1024 IDs.
        pub fn new_v2(prompt: &[u32]) -> Self {
            Self {
                index: Some(crate::speculative::NgramIndex::new(prompt)),
                ..Self::new(&[])
            }
        }

        /// L4+L3: steps without a proposal run `forward_greedy_certified`
        /// (the certified head must be enabled on the model).
        pub fn use_certified_head(&mut self) {
            self.certified_steps = true;
        }

        fn push(&mut self, id: u32) {
            match &mut self.index {
                Some(index) => index.push(id),
                None => self.history.push(id),
            }
        }

        /// Next ID after `anchor`, which was just emitted. `remaining` counts
        /// the IDs that may still be emitted including the returned one, so a
        /// block never commits a token the caller cannot emit. Accepted IDs
        /// stop before an end ID, which T1 decoding would never forward.
        pub fn advance(
            &mut self,
            model: &mut Lfm3,
            anchor: u32,
            remaining: usize,
            eos: &[u32],
            allow_context: impl Fn(&[u32]) -> bool,
        ) -> Result<u32> {
            ensure!(remaining > 0, "prompt lookup has no token budget");
            if let Some(next) = self.queue.pop_front() {
                self.push(anchor);
                return Ok(next);
            }
            let room =
                usize::try_from(model.context_limit() - model.language.position()).unwrap_or(0);
            let width = remaining
                .min(room)
                .saturating_sub(1)
                .min(crate::lfm2::LFM3_VERIFY_MAX_ROWS as usize - 1);
            let draft = match &mut self.index {
                Some(index) => {
                    index.push(anchor);
                    index.lookup(width).map(<[u32]>::to_vec)
                }
                None => {
                    let draft = (width > 0)
                        .then(|| {
                            crate::speculative::prompt_lookup(
                                &self.history,
                                anchor,
                                width,
                                allow_context,
                            )
                            .map(<[u32]>::to_vec)
                        })
                        .flatten();
                    self.history.push(anchor);
                    draft
                }
            }
            .filter(|draft| !draft.is_empty());
            let Some(draft) = draft else {
                if self.certified_steps {
                    let (id, certified) = model.forward_greedy_certified(anchor)?;
                    self.certified[usize::from(!certified)] += 1;
                    return Ok(id);
                }
                return greedy(&model.forward(&[anchor])?);
            };
            let mut rows = Vec::with_capacity(draft.len() + 1);
            rows.push(anchor);
            rows.extend_from_slice(&draft);
            let (logits, verification) = match model.verify_rows(&rows) {
                Ok(result) => result,
                Err(error) => {
                    model.reset();
                    return Err(error.context("LFM3 prompt-lookup verification failed"));
                }
            };
            let ids = row_greedy(&logits, rows.len())?;
            let accepted = draft
                .iter()
                .zip(&ids)
                .take_while(|(draft, target)| draft == target && !eos.contains(target))
                .count();
            model.commit_verified(verification, accepted as i32 + 1)?;
            self.blocks += 1;
            self.proposed += draft.len();
            self.accepted += accepted;
            self.queue.extend(&draft[..accepted]);
            self.queue.push_back(ids[accepted]);
            Ok(self.queue.pop_front().expect("queued target ID"))
        }
    }

    /// The bridge's greedy rule: argmax of log-probabilities of one row.
    fn greedy(logits: &Array) -> Result<u32> {
        logits
            .chat_greedy_ids()?
            .first()
            .copied()
            .context("model returned no logits")
    }

    /// `greedy` on each `[1, 1, vocab]` row, read back with one synchronization.
    fn row_greedy(logits: &Array, rows: usize) -> Result<Vec<u32>> {
        let vocab = *logits.shape().last().context("empty verification logits")?;
        ensure!(
            logits.shape() == [rows as i32, vocab],
            "verification logits have the wrong shape"
        );
        let ids = (0..rows as i32)
            .map(|row| {
                logits
                    .slice(0, row, row + 1)?
                    .reshape(&[1, 1, vocab])?
                    .log_probs()?
                    .argmax()?
                    .reshape(&[1])
            })
            .collect::<Result<Vec<_>>>()?;
        let ids = Array::concatenate(&ids.iter().collect::<Vec<_>>(), 0)?.to_u32()?;
        ensure!(
            ids.len() == rows,
            "verification returned the wrong ID count"
        );
        Ok(ids)
    }

    pub struct Lfm3 {
        pub(crate) language: Lfm2,
        pub(super) draft: Option<Box<super::dflash::Draft>>,
        vision: Option<Vision>,
        audio: Option<crate::lfm3_audio::AudioEncoder>,
        images: Vec<(usize, Array)>,
        image_token: u32,
    }
    impl Lfm3 {
        pub fn from_checkpoint(checkpoint: &Checkpoint) -> Result<Self> {
            let config: Value =
                serde_json::from_slice(&std::fs::read(checkpoint.path.join("config.json"))?)?;
            let omni = checkpoint.model_type == "lfm3_omni";
            let vl = omni || checkpoint.model_type == "lfm3_vl";
            ensure!(
                vl || checkpoint.model_type == "lfm3",
                "expected LFM3 checkpoint"
            );
            crate::array::set_default_cache_limit(512 << 20)?;
            let text = if vl { &config["text_config"] } else { &config };
            let language = Lfm2::from_config(
                checkpoint,
                serde_json::from_value(text.clone())?,
                if vl { "model.language_model" } else { "model" },
            )?;
            let vision = vl.then(|| Vision::load(checkpoint, &config)).transpose()?;
            let audio = omni
                .then(|| {
                    let hidden = i32::try_from(
                        config["text_config"]["hidden_size"]
                            .as_i64()
                            .context("missing LFM3 hidden size")?,
                    )?;
                    crate::lfm3_audio::AudioEncoder::load(checkpoint, &config, hidden)
                })
                .transpose()?;
            let image_token = if vl {
                u32::try_from(
                    config["image_token_id"]
                        .as_u64()
                        .context("missing image token")?,
                )?
            } else {
                0
            };
            Ok(Self {
                language,
                draft: None,
                vision,
                audio,
                images: Vec::new(),
                image_token,
            })
        }
        pub fn supports_audio(&self) -> bool {
            self.audio.is_some()
        }
        /// A clip's features in the language model's space, `[tokens, hidden]`.
        pub fn audio_features(&self, clip: &crate::lfm3_audio::Clip) -> Result<Array> {
            self.audio
                .as_ref()
                .context("this LFM3 checkpoint does not take audio")?
                .features(clip)
        }
        /// Encoder output and projected features in float32, for parity checks.
        pub fn audio_features_f32(&self, clip: &crate::lfm3_audio::Clip) -> Result<(Array, Array)> {
            self.audio
                .as_ref()
                .context("this LFM3 checkpoint does not take audio")?
                .features_f32(clip)
        }
        /// Media features `[count, hidden]` placed at token positions of the next sequence:
        /// each item fills `count` consecutive tokens from its start. Replaces any earlier media.
        pub fn place_features(&mut self, placements: Vec<(usize, Array)>) -> Result<()> {
            ensure!(
                self.language.position() == 0,
                "media require an empty model cache"
            );
            let mut spans: Vec<(usize, usize)> = placements
                .iter()
                .map(|(start, features)| (*start, *start + features.shape()[0] as usize))
                .collect();
            spans.sort_unstable();
            ensure!(
                spans.windows(2).all(|w| w[0].1 <= w[1].0)
                    && placements
                        .iter()
                        .all(|(_, f)| f.shape().len() == 2 && f.shape()[0] > 0),
                "media features overlap or are empty"
            );
            self.images = placements;
            Ok(())
        }
        pub fn supports_images(&self) -> bool {
            self.vision.is_some()
        }
        pub fn image_features(&self, image: &PreparedImage) -> Result<Array> {
            self.vision
                .as_ref()
                .context("this LFM3 checkpoint does not support images")?
                .forward(image)
        }
        pub fn prepare_images(&mut self, tokens: &[u32], images: &[PreparedImage]) -> Result<()> {
            ensure!(
                self.language.position() == 0,
                "images require an empty model cache"
            );
            self.images.clear();
            let vision = self
                .vision
                .as_ref()
                .context("this LFM3 checkpoint does not support images")?;
            let positions = tokens
                .iter()
                .enumerate()
                .filter_map(|(i, &t)| (t == self.image_token).then_some(i))
                .collect::<Vec<_>>();
            ensure!(
                positions.len() == images.iter().map(PreparedImage::token_count).sum::<usize>(),
                "image token/feature count mismatch"
            );
            let mut used = 0;
            let mut prepared = Vec::new();
            for image in images {
                let count = image.token_count();
                ensure!(
                    count > 0
                        && positions[used..used + count]
                            .windows(2)
                            .all(|p| p[1] == p[0] + 1),
                    "image tokens must be contiguous"
                );
                let features = vision.forward(image)?;
                ensure!(
                    features.shape()[0] as usize == count,
                    "invalid projected image feature count"
                );
                features.eval()?;
                prepared.push((positions[used], features));
                used += count;
            }
            self.images = prepared;
            Ok(())
        }
        pub fn forward(&mut self, tokens: &[u32]) -> Result<Array> {
            let hidden = self.embedded(tokens)?;
            let result = if let Some(draft) = &mut self.draft {
                draft.prefill(&mut self.language, tokens, hidden)
            } else {
                self.language.forward_embedded(tokens, Some(hidden))
            };
            match result {
                Ok(logits) => Ok(logits),
                Err(error) => {
                    self.reset();
                    Err(error)
                }
            }
        }
        /// One d1 decision sequence under `set` attention: final hidden states `[1, T, D]`.
        /// Media prepared by `prepare_images` fill their placeholders and stay prepared for
        /// the request's next sequence (same prefix); the caller resets the model when done.
        pub fn decide_hidden(
            &mut self,
            tokens: &[u32],
            state: usize,
            mask: &[f32],
        ) -> Result<Array> {
            self.language.reset();
            let result = self.embedded(tokens).and_then(|hidden| {
                self.language
                    .decide_hidden(tokens, Some(hidden), state, mask)
            });
            if result.is_err() {
                self.reset();
            }
            result
        }
        /// Vocabulary logits of final hidden rows `[S, D]`.
        pub fn project_rows(&self, rows: &Array) -> Result<Array> {
            self.language.project_rows(rows)
        }
        /// LFM3-CERT-HEAD: see `Lfm2::enable_certified_head`.
        pub fn enable_certified_head(&mut self) -> Result<bool> {
            self.language.enable_certified_head()
        }
        /// LFM3-CERT-HEAD with the chosen screening copy.
        pub fn enable_certified_head_kind(
            &mut self,
            kind: crate::lfm2::CertScreenKind,
        ) -> Result<bool> {
            self.language.enable_certified_head_kind(kind)
        }
        /// LFM3-CERT-HEAD: one decode step returning the greedy ID of
        /// `forward` and whether the screening head certified it.
        pub fn forward_greedy_certified(&mut self, token: u32) -> Result<(u32, bool)> {
            let step = self.forward_greedy_checked(token, false)?;
            Ok((step.id, step.certified))
        }
        /// `forward_greedy_certified` with the optional full-head oracle.
        pub fn forward_greedy_checked(
            &mut self,
            token: u32,
            check: bool,
        ) -> Result<crate::lfm2::CertifiedStep> {
            let tokens = [token];
            let hidden = self.embedded(&tokens)?;
            match self
                .language
                .forward_certified_checked(&tokens, Some(hidden), check)
            {
                Ok(value) => Ok(value),
                Err(error) => {
                    self.reset();
                    Err(error)
                }
            }
        }
        /// L1: one decode step returning the log probabilities for
        /// `sampler.distribution(.., history, &[])`; see
        /// `Lfm2::forward_sampled_embedded`.
        pub fn forward_sampled_certified(
            &mut self,
            token: u32,
            sampler: &crate::sampling::Sampler,
            history: &crate::sampling::History,
            check: bool,
        ) -> Result<crate::lfm2::SampledStep> {
            Ok(self
                .sampled_row(token, sampler, history, check, None, None)?
                .row()?
                .0)
        }

        pub fn forward_sampled_law(
            &mut self,
            token: u32,
            sampler: &crate::sampling::Sampler,
            history: &crate::sampling::History,
            check: bool,
        ) -> Result<crate::lfm2::SampledLaw> {
            let (step, ids) = self
                .sampled_row(token, sampler, history, check, None, None)?
                .row()?;
            Ok(crate::lfm2::SampledLaw {
                distribution: sampler.certified_distribution(step.values, ids, history)?,
                certified: step.certified,
                reference: step.reference,
            })
        }

        /// A draw certificate applies only to this state, never to the whole law.
        pub fn forward_sampled_draw(
            &mut self,
            token: u32,
            sampler: &crate::sampling::Sampler,
            history: &crate::sampling::History,
            check: bool,
            random: &mut u64,
        ) -> Result<crate::lfm2::CertifiedStep> {
            self.draw_with_capture(token, sampler, history, check, random, None)
        }

        pub(super) fn draw_with_capture(
            &mut self,
            token: u32,
            sampler: &crate::sampling::Sampler,
            history: &crate::sampling::History,
            check: bool,
            random: &mut u64,
            taps: Option<&mut Vec<Array>>,
        ) -> Result<crate::lfm2::CertifiedStep> {
            use crate::lfm2::{CertifiedStep, SampleOutput};
            let oracle = |row| -> Result<crate::sampling::Distribution> {
                Ok(sampler.distribution(row, history, &[])?.canonical())
            };
            match self.sampled_row(token, sampler, history, check, Some(*random), taps)? {
                SampleOutput::Draw(draw, reference) => {
                    let mut state = *random;
                    let expected = reference
                        .map(oracle)
                        .transpose()?
                        .map(|law| (law.sample(&mut state), state));
                    let (id, mismatch) = crate::sampling::commit_draw(random, draw, expected);
                    Ok(CertifiedStep {
                        id,
                        certified: true,
                        mismatch,
                    })
                }
                SampleOutput::Row(step, ids) => {
                    let mut law = sampler.certified_distribution(step.values, ids, history)?;
                    let mut mismatch = false;
                    if let Some(row) = step.reference {
                        let expected = oracle(row)?;
                        if expected != law {
                            mismatch = true;
                            law = expected;
                        }
                    }
                    Ok(CertifiedStep {
                        id: law.sample(random),
                        certified: step.certified,
                        mismatch,
                    })
                }
            }
        }

        fn sampled_row(
            &mut self,
            token: u32,
            sampler: &crate::sampling::Sampler,
            history: &crate::sampling::History,
            check: bool,
            rng: Option<u64>,
            taps: Option<&mut Vec<Array>>,
        ) -> Result<crate::lfm2::SampleOutput> {
            let tokens = [token];
            let hidden = self.embedded(&tokens)?;
            match self.language.forward_sampled_embedded(
                &tokens,
                Some(hidden),
                sampler,
                history,
                (check, rng),
                taps,
            ) {
                Ok(value) => Ok(value),
                Err(error) => {
                    self.reset();
                    Err(error)
                }
            }
        }
        /// Token embeddings with the prepared image features spliced in.
        fn embedded(&self, tokens: &[u32]) -> Result<Array> {
            let begin = self.language.position() as usize;
            let end = begin
                .checked_add(tokens.len())
                .context("LFM3 position overflow")?;
            let mut hidden = self.language.embed_tokens(tokens)?;
            for (start, features) in &self.images {
                let left = begin.max(*start);
                let right = end.min(*start + features.shape()[0] as usize);
                if left < right {
                    let prefix = hidden.slice(1, 0, (left - begin) as i32)?;
                    let image = features
                        .slice(0, (left - start) as i32, (right - start) as i32)?
                        .reshape(&[1, (right - left) as i32, features.shape()[1]])?;
                    let suffix = hidden.slice(1, (right - begin) as i32, tokens.len() as i32)?;
                    hidden = Array::concatenate(&[&prefix, &image, &suffix], 1)?;
                }
            }
            Ok(hidden)
        }
        /// LFM3-PLD: logits `[rows, vocab]` of successive T1 steps over
        /// `tokens`, leaving the caches unchanged until `commit_verified`.
        pub fn verify_rows(
            &self,
            tokens: &[u32],
        ) -> Result<(Array, crate::lfm2::Lfm3Verification)> {
            let begin = self.language.position() as usize;
            anyhow::ensure!(
                self.images
                    .iter()
                    .all(|(start, features)| start + features.shape()[0] as usize <= begin),
                "LFM3 verification cannot cover image positions"
            );
            self.language
                .verify_rows(tokens, self.language.embed_tokens(tokens)?, None)
        }
        /// Commits the first `accepted` verified rows; resets on failure.
        pub fn commit_verified(
            &mut self,
            verification: crate::lfm2::Lfm3Verification,
            accepted: i32,
        ) -> Result<()> {
            let result = self.language.commit_verified(verification, accepted);
            if result.is_err() {
                self.reset();
            }
            result
        }
        pub fn reset(&mut self) {
            self.language.reset();
            if let Some(draft) = &mut self.draft {
                draft.reset();
            }
            self.images.clear();
        }
        pub fn context_limit(&self) -> i32 {
            self.language.context_limit()
        }
        pub fn state_arrays(&self) -> Vec<(String, &Array)> {
            self.language.state_arrays()
        }
        pub fn name(&self) -> &'static str {
            if self.supports_images() {
                "LFM3-VL"
            } else {
                "LFM3"
            }
        }
    }
}
#[cfg(feature = "mlx")]
pub use runtime::Lfm3;
#[cfg(feature = "mlx")]
pub use runtime::PromptLookup;
#[cfg(feature = "mlx")]
pub(crate) use runtime::{Rope, TreeRotations, rotate, rotation, sliding_mask};

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(feature = "mlx")]
    #[test]
    #[ignore = "physical Apple GPU; run alone, allocator override absent or 0/1 MiB"]
    fn loading_selects_bounded_allocator_cache_and_preserves_live_arrays() -> anyhow::Result<()> {
        use crate::{
            array::{self, Array, Dtype},
            checkpoint::Checkpoint,
        };
        let limit = match std::env::var("MLXL3_ALLOCATOR_CACHE_MIB") {
            Ok(value) => value.parse::<u64>()?,
            Err(std::env::VarError::NotPresent) => 512,
            Err(error) => return Err(error.into()),
        } << 20;
        array::set_default_cache_limit(4096 << 20)?;
        let live = Array::from_f32(&[1.25, -3.5, 0.0], &[3])?;
        live.eval()?;
        let directory = tempfile::tempdir()?;
        for kind in ["lfm3", "lfm3_vl"] {
            {
                let temporary = Array::zeros_dtype(&[320 * 1024 * 1024], Dtype::Float16)?;
                temporary.eval()?;
            }
            // Configuration errors must propagate after the allocator is selected, without weights.
            std::fs::write(
                directory.path().join("config.json"),
                r#"{"text_config":{}}"#,
            )?;
            let checkpoint = Checkpoint {
                path: directory.path().to_owned(),
                model_type: kind.to_owned(),
                bits: None,
                size_bytes: 0,
                modules: Vec::new(),
                tensors: Default::default(),
            };
            let error = match Lfm3::from_checkpoint(&checkpoint) {
                Ok(_) => anyhow::bail!("incomplete checkpoint accepted"),
                Err(error) => error,
            };
            assert!(error.to_string().contains("missing field"), "{error:#}");
            let next = live.add(&live)?;
            next.eval()?;
            array::synchronize()?;
            assert!(array::memory_stats(false)?.mlx_cache_bytes <= limit);
            assert_eq!(next.to_f32()?, [2.5, -7.0, 0.0]);
            assert_eq!(live.to_f32()?, [1.25, -3.5, 0.0]);
        }
        Ok(())
    }

    #[test]
    fn fused_kernel_sizes_reject_invalid_and_overflowing_buffers() {
        assert_eq!(short_conv_sizes(2048), Some([6144, 12288]));
        assert_eq!(
            short_conv_sizes(i32::MAX / 7),
            Some([920350134, 1840700268])
        );
        for dim in [i32::MIN, -1, 0, i32::MAX / 7 + 1, i32::MAX] {
            assert!(short_conv_sizes(dim).is_none());
        }
        assert_eq!(attention_gate_sizes(257, 16, 128), Some([4112, 526336]));
        for shape in [
            (0, 16, 128),
            (1, -1, 128),
            (1, 16, 0),
            (i32::MAX, 2, 1),
            (1, 2, i32::MAX),
        ] {
            assert!(attention_gate_sizes(shape.0, shape.1, shape.2).is_none());
        }
        for time in 1..32 {
            for heads in 1..16 {
                for dim in [1, 7, 32, 128] {
                    let gates = i64::from(time) * i64::from(heads);
                    assert_eq!(
                        attention_gate_sizes(time, heads, dim),
                        Some([gates as i32, (gates * i64::from(dim)) as i32])
                    );
                }
            }
        }
    }
    #[test]
    fn window_counts_query_and_excludes_future() {
        for q in 0..300 {
            for k in 0..300 {
                for w in [0, 1, 2, 7, 256] {
                    assert_eq!(
                        window_contains(q, k, w),
                        k <= q && u64::from(k) + u64::from(w) > u64::from(q)
                    );
                }
            }
        }
        assert!(window_contains(u32::MAX, u32::MAX, 1));
        assert!(!window_contains(0, u32::MAX, 256));
    }
    #[test]
    fn patch_order_is_bijective_for_rectangles() {
        assert_eq!(
            (0..4)
                .flat_map(|r| (0..6).map(move |c| patch_index(r, c, 4, 6, 2).unwrap()))
                .collect::<Vec<_>>(),
            vec![
                0, 1, 4, 5, 8, 9, 2, 3, 6, 7, 10, 11, 12, 13, 16, 17, 20, 21, 14, 15, 18, 19, 22,
                23
            ]
        );
        for h in [2, 4, 6, 16] {
            for w in [2, 4, 8, 18] {
                let mut ids = (0..h)
                    .flat_map(|r| (0..w).map(move |c| patch_index(r, c, h, w, 2).unwrap()))
                    .collect::<Vec<_>>();
                ids.sort_unstable();
                assert_eq!(ids, (0..h * w).collect::<Vec<_>>());
            }
        }
        for args in [
            (0, 0, 0, 2, 2),
            (0, 0, 2, 2, 0),
            (0, 0, 3, 2, 2),
            (2, 0, 2, 2, 2),
            (0, 2, 2, 2, 2),
            (0, 0, u32::MAX, u32::MAX, 1),
        ] {
            assert!(patch_index(args.0, args.1, args.2, args.3, args.4).is_none());
        }
    }
}

#[cfg(kani)]
#[kani::proof]
fn lfm3_window_is_causal_and_bounded() {
    let q: u32 = kani::any();
    let k: u32 = kani::any();
    let w: u32 = kani::any();
    let visible = window_contains(q, k, w);
    assert_eq!(
        visible,
        k <= q && u64::from(k) + u64::from(w) > u64::from(q)
    );
    kani::cover!(visible && q > 256 && k == q - 255 && w == 256);
    kani::cover!(!visible && k > q);
}
#[cfg(kani)]
#[kani::proof]
fn lfm3_patch_index_is_in_bounds() {
    let h: u8 = kani::any();
    let w: u8 = kani::any();
    let r: u8 = kani::any();
    let c: u8 = kani::any();
    let m: u8 = kani::any();
    if let Some(i) = patch_index(r.into(), c.into(), h.into(), w.into(), m.into()) {
        assert!(i < u32::from(h) * u32::from(w));
        assert!(r < h && c < w && m > 0);
        kani::cover!(h == 4 && w == 6 && m == 2 && r == 3 && c == 5 && i == 23);
    }
}

#[cfg(kani)]
#[kani::proof]
fn lfm3_short_conv_buffers_are_bounded() {
    let dim: i32 = kani::any();
    let sizes = short_conv_sizes(dim);
    assert_eq!(
        sizes.is_some(),
        dim > 0 && i64::from(dim) * 7 <= i64::from(i32::MAX)
    );
    if let Some([input, state]) = sizes {
        assert_eq!(i64::from(input), i64::from(dim) * 3);
        assert_eq!(i64::from(state), i64::from(dim) * 6);
        assert!(state == 2 * input && state > dim);
        kani::cover!(dim == 2048);
    }
    kani::cover!(dim == i32::MAX && sizes.is_none());
}

#[cfg(kani)]
#[kani::proof]
fn lfm3_attention_gate_buffers_are_bounded() {
    let time: i32 = kani::any();
    let heads: i32 = kani::any();
    let dim: i32 = kani::any();
    let gates = i64::from(time) * i64::from(heads);
    let valid = time > 0
        && heads > 0
        && dim > 0
        && gates <= i64::from(i32::MAX)
        && gates * i64::from(dim) <= i64::from(i32::MAX);
    let sizes = attention_gate_sizes(time, heads, dim);
    assert_eq!(sizes.is_some(), valid);
    if let Some([gate_count, output]) = sizes {
        assert!(gate_count > 0 && output >= gate_count);
        assert_eq!(i64::from(output), i64::from(gate_count) * i64::from(dim));
        kani::cover!(time == 257 && heads == 16 && dim == 128);
    }
    kani::cover!(time == i32::MAX && heads == 2 && sizes.is_none());
}

#[cfg(all(kani, feature = "mlx"))]
#[kani::proof]
fn allocator_default_runtime_has_no_rust_panics() {
    let bytes: u32 = kani::any();
    let _ = crate::array::set_default_cache_limit(u64::from(bytes));
}

/// Whether Trellis offers the LFM3 DFlash2 drafter for this checkpoint.
/// 8 bpw is offered directly; 5 bpw requires the Q5 opt-in and an M5 GPU.
#[cfg(any(
    feature = "mlx",
    all(target_os = "macos", feature = "direct-metal"),
    test,
    kani
))]
pub fn dflash_target(lfm3: bool, bits: Option<f64>, m5: bool, allow_q5: bool) -> bool {
    lfm3 && (bits == Some(8.) || (allow_q5 && m5 && bits == Some(5.)))
}

#[cfg(any(feature = "mlx", test, kani))]
pub(crate) fn m5_text8(lfm3: bool, bits: Option<f64>, m5: bool) -> bool {
    lfm3 && bits == Some(8.0) && m5
}

#[cfg(any(feature = "mlx", test, kani))]
pub(crate) fn ar_model(lfm3: bool, bits: Option<f64>, m5: bool, q5: bool) -> bool {
    if q5 {
        lfm3 && m5 && bits == Some(5.)
    } else {
        m5_text8(lfm3, bits, m5)
    }
}

#[cfg(kani)]
#[kani::proof]
fn ar11_model_scope() {
    let (lfm3, bits, m5, q5): (bool, Option<f64>, bool, bool) = kani::any();
    let enabled = ar_model(lfm3, bits, m5, q5);
    assert_eq!(
        enabled,
        lfm3 && m5 && bits == Some(if q5 { 5. } else { 8. })
    );
    kani::cover!(enabled && q5);
    kani::cover!(enabled && !q5);
    kani::cover!(!enabled && q5 && bits == Some(8.) && lfm3 && m5);
}

#[cfg(any(feature = "mlx", test, kani))]
pub(crate) fn prefill_selected(qualified: bool, setting: Option<&str>) -> bool {
    qualified && matches!(setting, None | Some("1"))
}

#[test]
fn prefill_defaults_and_overrides_keep_unqualified_models_off() {
    for qualified in [false, true] {
        for value in [
            None,
            Some("0"),
            Some("1"),
            Some(""),
            Some("true"),
            Some("01"),
            Some("é"),
        ] {
            assert_eq!(
                prefill_selected(qualified, value),
                qualified && (value.is_none() || value == Some("1"))
            );
        }
    }
    assert!(m5_text8(true, Some(8.), true));
    assert!(!m5_text8(false, Some(8.), true));
    assert!(!m5_text8(true, Some(4.), true));
    assert!(!m5_text8(true, Some(8.), false));
    for bits in [
        None,
        Some(4.),
        Some(5.),
        Some(5.01),
        Some(8.),
        Some(f64::NAN),
    ] {
        assert_eq!(ar_model(true, bits, true, true), bits == Some(5.));
        assert_eq!(ar_model(true, bits, true, false), bits == Some(8.));
        assert!(!ar_model(false, bits, true, true));
        assert!(!ar_model(true, bits, false, true));
    }
}

#[cfg(kani)]
#[kani::proof]
#[kani::unwind(6)]
fn lfm3_prefill_defaults_require_qualified_hardware_and_exact_overrides() {
    let lfm3: bool = kani::any();
    let m5: bool = kani::any();
    let bits: Option<f64> = kani::any();
    let qualified = m5_text8(lfm3, bits, m5);
    assert_eq!(qualified, lfm3 && bits == Some(8.) && m5);
    let none: bool = kani::any();
    let bytes: [u8; 2] = kani::any();
    let length = (kani::any::<u8>() % 3) as usize;
    if let Ok(value) = std::str::from_utf8(&bytes[..length]) {
        let setting = if none { None } else { Some(value) };
        let selected = prefill_selected(qualified, setting);
        assert_eq!(
            selected,
            lfm3 && bits == Some(8.) && m5 && (none || value == "1")
        );
        kani::cover!(selected && none);
        kani::cover!(selected && setting == Some("1"));
        kani::cover!(!selected && qualified && setting == Some("0"));
        kani::cover!(!selected && !m5 && none);
    }
}

/// Nearest finite BF16, expressed as binary32 bits. Ties go to even.
pub fn draft_bf16(bits: u32) -> Option<u32> {
    let high = bits >> 16;
    let low = bits & 0xffff;
    let up = low > 0x8000 || (low == 0x8000 && high & 1 != 0);
    let rounded = high + u32::from(up);
    (high & 0x7f80 != 0x7f80 && rounded & 0x7f80 != 0x7f80).then_some(rounded << 16)
}

#[cfg(kani)]
#[kani::proof]
fn draft_rounding() {
    let bits: u32 = kani::any();
    let result = draft_bf16(bits);
    assert_eq!(result.is_some(), bits & 0x7fff_ffff < 0x7f7f_8000);
    if let Some(v) = result {
        assert_eq!(v >> 31, bits >> 31);
        assert_eq!(v & 0xffff, 0);
        assert!(v.abs_diff(bits) <= 0x8000);
        if v.abs_diff(bits) == 0x8000 {
            assert_eq!(v & 0x10000, 0);
        }
        assert_eq!(draft_bf16(v), Some(v));
        kani::cover!(v > bits && v - bits == 0x8000);
        kani::cover!(v < bits && bits - v == 0x8000);
    }
    kani::cover!(bits == 0x7f7f_8000 && result.is_none());
}

/// Expected allocator caps (before loading, during decode) for Studio's
/// four supported square sizes. `m5_24` excludes Pro and Max variants.
pub fn image_caps(side: u16, turbo: bool, low: bool, m5_24: bool) -> (bool, bool) {
    let before = side == 512 || (!turbo && m5_24 && (side == 768 || (low && side == 1024)));
    let decode = turbo && low && m5_24 && matches!(side, 1024 | 2048);
    (before, decode)
}

#[cfg(kani)]
#[kani::proof]
fn image_cap_windows() {
    let (side, turbo, low, device): (u16, bool, bool, bool) = kani::any();
    kani::assume(matches!(side, 512 | 768 | 1024 | 2048));
    let (a, b) = image_caps(side, turbo, low, device);
    assert!(!(a && b));
    assert_eq!(a && turbo, turbo && side == 512);
    assert_eq!(b, side >= 1024 && low && turbo && device);
    assert_eq!(
        a && !turbo,
        !turbo && (side == 512 || (device && side <= if low { 1024 } else { 768 }))
    );
    kani::cover!(b && side == 2048);
    kani::cover!(a && side == 1024);
    kani::cover!(!a && !b);
}

/// Rank in descending finite scores; ties use the original expert index.
pub fn expert_rank(scores: [f64; 4], expert: usize) -> usize {
    let mut rank = 0;
    for (i, &v) in scores.iter().enumerate() {
        if v > scores[expert] || (v == scores[expert] && i < expert) {
            rank += 1;
        }
    }
    rank
}

#[cfg(kani)]
#[kani::proof]
#[kani::unwind(5)]
fn expert_order() {
    let scores = kani::any::<[f64; 4]>();
    for v in scores {
        kani::assume(v.is_finite());
    }
    let i = kani::any::<usize>();
    let j = kani::any::<usize>();
    kani::assume(i < j && j < 4);
    let a = expert_rank(scores, i);
    let b = expert_rank(scores, j);
    assert!(a < 4 && b < 4 && a != b);
    assert_eq!(a < b, scores[i] >= scores[j]);
    kani::cover!(scores[i] == scores[j] && a == 1 && b == 2);
    kani::cover!(a == 3 && b == 0);
}

/// Row and column within the 16x16 tile for a packed trellis element.
pub fn tile_position(index: u8) -> (usize, usize) {
    let i = usize::from(index);
    (
        (i / 8 % 4) * 2 + i % 2 + (i / 2 % 2) * 8,
        i / 32 + (i / 4 % 2) * 8,
    )
}

#[cfg(kani)]
#[kani::proof]
fn tile_bijection() {
    let i = kani::any::<u8>();
    let (row, col) = tile_position(i);
    assert!(row < 16 && col < 16);
    kani::cover!(row == 15 && col == 15);
    kani::cover!(row == 0 && col == 0);
    assert_eq!(
        (col % 8) * 32 + (row % 8) / 2 * 8 + (col / 8) * 4 + (row / 8) * 2 + row % 2,
        usize::from(i)
    );
}

/// Expected number of entries in one zero-based, strided proof partition.
pub fn partition_size(total: usize, index: usize, parts: usize) -> Option<usize> {
    if index >= parts || index >= total {
        return None;
    }
    Some((total - index).div_ceil(parts))
}

#[cfg(kani)]
#[kani::proof]
fn partition_bounds() {
    let total = kani::any::<u16>() as usize;
    let index = kani::any::<u8>() as usize;
    let parts = kani::any::<u8>() as usize;
    let n = partition_size(total, index, parts);
    kani::cover!(n.is_none() && parts == 0);
    kani::cover!(n.is_none() && index >= total && index < parts);
    kani::cover!(n == Some(2) && index != 0);
    assert_eq!(n.is_some(), index < total && index < parts);
    if let Some(size) = n {
        assert!(size > 0 && size <= total);
        assert!(index + (size - 1) * parts < total);
        assert!(index + size * parts >= total);
    }
}

/// Bit pattern of the integer operand before the Mul1 affine transform.
pub fn mul1_operand(word: u16) -> u16 {
    let [a, b, c, d] = u32::from(word).wrapping_mul(0x83dc_d12d).to_le_bytes();
    0x6400 + u16::from(a) + u16::from(b) + u16::from(c) + u16::from(d)
}

#[cfg(kani)]
#[kani::proof]
fn mul1_bytes() {
    let word = kani::any::<u16>();
    let value = mul1_operand(word);
    let product = u64::from(word) * 0x83dc_d12d;
    kani::cover!(value == 0x6400);
    kani::cover!(product > 0xffff_ffff && value > 0x6600);
    assert!((0x6400..=0x67fc).contains(&value));
    assert_eq!(
        u64::from(value) - 0x6400,
        (product & 255)
            + ((product >> 8) & 255)
            + ((product >> 16) & 255)
            + ((product >> 24) & 255)
    );
}

/// Independent enumeration of the positions scored in a small teacher window.
pub fn scored_positions(length: u8, first: i16, last: i16) -> Option<usize> {
    if first < 0 || last >= i16::from(length) {
        return None;
    }
    let mut count = 0;
    for i in 0..length {
        if (first..=last).contains(&i16::from(i)) {
            count += 1;
        }
    }
    (count > 0).then_some(count)
}

#[cfg(kani)]
#[kani::proof]
#[kani::unwind(17)]
fn scoring_range() {
    let n = kani::any::<u8>();
    kani::assume(n <= 16);
    let first = kani::any::<i16>();
    let last = kani::any::<i16>();
    let count = scored_positions(n, first, last);
    kani::cover!(count == Some(16));
    kani::cover!(count == Some(1) && first > 0);
    kani::cover!(count.is_none() && last < first);
    let valid = first >= 0 && first <= last && last < i16::from(n);
    assert_eq!(count.is_some(), valid);
    if let Some(count) = count {
        assert_eq!(count, (last - first + 1) as usize);
    }
}

/// Packed Flash n-grams contain 160 four-bit symbols after the scale word.
pub fn predecessor(position: u8, lag: u8) -> Option<(usize, usize)> {
    if position >= 160 || lag >= 4 {
        return None;
    }
    let symbol = (usize::from(position) + 160 - usize::from(lag)) % 160;
    Some((1 + symbol / 4, 4 * (symbol % 4)))
}

#[cfg(kani)]
#[kani::proof]
fn circular_ngram() {
    let position = kani::any::<u8>();
    let lag = kani::any::<u8>();
    let result = predecessor(position, lag);
    kani::cover!(result.is_some() && position < lag);
    kani::cover!(result.is_some() && position == 159);
    kani::cover!(result.is_none());
    assert_eq!(result.is_some(), position < 160 && lag < 4);
    if let Some((word, shift)) = result {
        assert!(word >= 1 && word <= 40 && shift <= 12 && shift % 4 == 0);
        let restored = 4 * (word - 1) + shift / 4 + usize::from(lag);
        assert_eq!(
            restored,
            usize::from(position) + if position < lag { 160 } else { 0 }
        );
    }
}

/// Safetensors uses an eight-byte length prefix, excluded from its own count.
pub fn aligned_header(total: u64, declared: u64) -> bool {
    declared != 0 && total.is_multiple_of(8) && total.checked_sub(8) == Some(declared)
}

#[cfg(kani)]
#[kani::proof]
fn header_length() {
    let total = kani::any::<u64>();
    let declared = kani::any::<u64>();
    let valid = aligned_header(total, declared);
    kani::cover!(valid && total == 16);
    kani::cover!(!valid && total < 8);
    kani::cover!(!valid && declared == u64::MAX);
    assert_eq!(
        valid,
        declared > 0 && declared % 8 == 0 && u128::from(declared) + 8 == u128::from(total)
    );
}

/// Infer the batch size from the two input tensors, independently of the
/// dimensions that the command under test writes into its report.
pub fn batch(x: usize, scales: usize, groups: usize) -> Option<usize> {
    if x == 0 || groups == 0 || scales == 0 || !scales.is_multiple_of(groups) {
        return None;
    }
    let columns = scales / groups;
    x.is_multiple_of(columns).then_some(x / columns)
}

#[cfg(kani)]
#[kani::proof]
fn codec_shape() {
    let x = kani::any::<u8>() as usize;
    let scales = kani::any::<u8>() as usize;
    let groups = kani::any::<u8>() as usize;
    let rows = batch(x, scales, groups);
    kani::cover!(rows.is_some() && groups > 1);
    kani::cover!(rows.is_none() && groups == 0);
    kani::cover!(rows.is_none() && scales > 0 && groups == 1 && x > 0);
    if let Some(rows) = rows {
        assert!(rows > 0 && scales > 0 && groups > 0);
        assert!(scales % groups == 0 && rows * scales == x * groups);
    } else if x > 0 && scales > 0 && groups > 0 && scales % groups == 0 {
        assert!(x * groups % scales != 0);
    }
}

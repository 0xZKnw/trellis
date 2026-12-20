// SPDX-License-Identifier: GPL-3.0-or-later
const NANO_VOCAB: usize = 262_144;

fn nano_sc_end(start: u64, width: usize, bytes: u64) -> Option<u64> {
    let matrix = match width {
        32 => 786432,
        40 => 983040,
        _ => return None,
    };
    let end = start.checked_add(2 * (9728 + 4 + matrix))?;
    (start >= 16 && end <= bytes && bytes <= i64::MAX as u64).then_some(end)
}

// QAD K2: two markers, four FP16 vectors and two trellis matrices in
// separate runs. Each run must be addressable by pread on the pinned file.
fn nano_qad_ranges([tags, scales, words]: [u64; 3], bytes: u64) -> Option<[(u64, u64); 3]> {
    let tag_end = tags.checked_add(8)?;
    let scale_end = scales.checked_add(19_456)?;
    let word_end = words.checked_add(1_572_864)?;
    (tags >= 16
        && tag_end <= scales
        && scale_end <= words
        && word_end <= bytes
        && bytes <= i64::MAX as u64)
        .then_some([(tags, tag_end), (scales, scale_end), (words, word_end)])
}

#[cfg(kani)]
#[kani::proof]
fn nano_qad_bounds() {
    let [t, s, w]: [u64; 3] = kani::any();
    let bytes: u64 = kani::any();
    let ranges = nano_qad_ranges([t, s, w], bytes);
    let fits = t >= 16
        && t <= s
        && s - t >= 8
        && s <= w
        && w - s >= 4 * (768 + 4096)
        && w <= bytes
        && bytes - w >= 2 * 768 * 4096 / 4
        && bytes <= i64::MAX as u64;
    assert_eq!(ranges.is_some(), fits);
    if let Some([a, b, c]) = ranges {
        assert_eq!(a, (t, t + 8));
        assert_eq!(b, (s, s + 19456));
        assert_eq!(c, (w, w + 1572864));
        assert!(a.1 <= b.0 && b.1 <= c.0 && c.1 <= bytes);
        kani::cover!(w > u32::MAX as u64 && c.1 == bytes);
        kani::cover!(a.1 == b.0 && b.1 == c.0);
    }
    kani::cover!(w == u64::MAX && ranges.is_none());
    kani::cover!(w > s && w - s == 19455 && ranges.is_none());
}

#[test]
fn nano_sc_records_check_file_boundaries() {
    let w = (1_u64 << 32) + 1;
    let end = w + 1_572_864;
    assert_eq!(
        nano_qad_ranges([16, 24, w], end),
        Some([(16, 24), (24, 19480), (w, end)])
    );
    assert!(nano_qad_ranges([16, 23, w], end).is_none());
    assert!(nano_qad_ranges([16, w - 19455, w], end).is_none());
    assert!(nano_qad_ranges([16, 24, w], end - 1).is_none());
    assert!(nano_qad_ranges([16, 24, u64::MAX], u64::MAX).is_none());
    for (width, len) in [(32, 1592328), (40, 1985544)] {
        let start = (1_u64 << 32) + 1;
        assert_eq!(nano_sc_end(start, width, start + len), Some(start + len));
        assert_eq!(nano_sc_end(start, width, start + len - 1), None);
        assert_eq!(nano_sc_end(u64::MAX, width, u64::MAX), None);
        assert_eq!(nano_sc_end(15, width, start), None);
    }
    assert_eq!(nano_sc_end(16, 36, 1 << 33), None);
}

#[cfg(kani)]
#[kani::proof]
fn nano_sc_record_bounds() {
    let start: u64 = kani::any();
    let width: usize = kani::any();
    let bytes: u64 = kani::any();
    let end = nano_sc_end(start, width, bytes);
    if let Some(end) = end {
        assert!(matches!(width, 32 | 40));
        assert!(start >= 16 && end <= bytes && end <= i64::MAX as u64);
        assert_eq!(end - start, 19464 + 2 * 48 * 256 * width as u64 * 2);
        kani::cover!(start > u32::MAX as u64 && width == 32 && end == bytes);
        kani::cover!(width == 40 && end < bytes);
    }
    kani::cover!(start == u64::MAX && width == 32 && end.is_none());
}

// EXL3-SC stores the Q/K/V depthwise filters consecutively, four BF16s per channel.
fn nano_sc_conv([start, end]: [u64; 2], part: usize) -> Option<[u64; 2]> {
    if end.checked_sub(start)? != 16_896 * 8 {
        return None;
    }
    let (lo, hi) = match part {
        0 => (0, 3072),
        1 => (3072, 12288),
        2 => (12288, 16896),
        _ => return None,
    };
    Some([start + lo * 8, start + hi * 8])
}

fn nano_embedding_id(token: usize) -> Option<u32> {
    if token < NANO_VOCAB {
        Some(token as u32)
    } else {
        None
    }
}

fn valid_nano_embedding_rows(n: usize) -> bool {
    (1..=128).contains(&n)
}

fn valid_nano_batch(n: usize, ids: usize, scores: usize) -> bool {
    (1..=128).contains(&n) && ids == n * 10 && scores == n * 10
}

// Flatten the host inputs for up to 16 chronological blocks. Every GPU
// dispatch still uses the original 128-row scratch allocation.
fn valid_nano_span(n: usize, ids: usize, scores: usize, elements: usize) -> bool {
    (1..=2048).contains(&n) && ids == n * 10 && scores == ids && elements == n * 768
}

#[cfg(kani)]
#[kani::proof]
fn nano_buffers_fit() {
    let start: u64 = kani::any();
    let end: u64 = kani::any();
    let part: usize = kani::any();
    let slice = nano_sc_conv([start, end], part);
    assert_eq!(
        slice.is_some(),
        part < 3 && start.checked_add(135168) == Some(end)
    );
    if let Some([a, b]) = slice {
        assert!(start <= a && a < b && b <= end);
        assert_eq!(b - a, [24576, 73728, 36864][part]);
        kani::cover!(part == 0 && a == 0);
        kani::cover!(part == 1);
        kani::cover!(part == 2 && b == u64::MAX);
    }
    kani::cover!(part == 3 && slice.is_none());
    let n: usize = kani::any();
    let token: usize = kani::any();
    let row = nano_embedding_id(token);
    assert_eq!(row.is_some(), token < 262_144);
    if let Some(id) = row {
        assert_eq!(id as usize, token);
        assert!((token + 1) * HIDDEN * 2 <= 1_610_612_736);
    }
    let rows = valid_nano_embedding_rows(n);
    assert_eq!(rows, n > 0 && n <= 128);
    if rows {
        assert!(n as i32 > 0 && n * HIDDEN * 2 <= 786_432);
    }
    kani::cover!(rows && n == 128 && token == 262_143);
    kani::cover!(rows && n == 1 && token == 0);
    kani::cover!(!rows && n == 129 && token == usize::MAX);
    let ids: usize = kani::any();
    let scores: usize = kani::any();
    let valid = valid_nano_batch(n, ids, scores);
    if valid {
        assert!(n > 0 && n <= 128);
        assert!(ids == n * 10 && scores == ids && ids * 4 <= 5120);
        assert!(n * 768 * 2 <= 196608 && n * 768 * 4 <= 393216);
    }
    let elements: usize = kani::any();
    let start: usize = kani::any();
    let span = valid_nano_span(n, ids, scores, elements);
    if span {
        assert!(n > 0 && n <= 2048 && ids == scores && ids <= 20480);
        assert!(elements == n * 768 && elements * 4 <= 6291456);
        if start < n && start % 128 == 0 {
            let count = (n - start).min(128);
            assert!(valid_nano_batch(count, count * 10, count * 10));
            assert!((start + count) * 768 <= elements && (start + count) * 10 <= ids);
            assert!(start + 128 >= n || count == 128);
        }
    }
    kani::cover!(span && n == 2048 && start == 1920);
    kani::cover!(span && n == 129 && start == 128);
    kani::cover!(valid && n == 1);
    kani::cover!(valid && n == 128);
    kani::cover!(!valid && n == usize::MAX);
}

// At most eight reserved positions plus three carried over from a short block.
fn valid_nano_suffix(rows: usize) -> bool {
    (1..=11).contains(&rows)
}

fn nano_prefix(n: usize, block: usize, tail: usize) -> usize {
    if block == 0 || tail == 0 {
        return 0;
    }
    let count = n.saturating_sub(tail);
    let partial = count % block;
    if partial < 4 { count - partial } else { count }
}

// The approximate block path must not alter the target verified by MTP.
fn nano_block_allowed(block: usize, mtp: bool) -> bool {
    block <= 128 && (!mtp || block == 0)
}

// Never override an explicit size, including zero. The output budget alone
// can require paged attention, but must not switch short prompts to blocks.
fn nano_auto_block(tokens: usize, block: usize, configured: bool) -> bool {
    tokens > MTP_CONTEXT && block == 0 && !configured
}

#[test]
fn nano_auto_block_respects_prompt_boundary_and_opt_out() {
    for (tokens, auto) in [(2047, false), (2048, false), (2049, true), (131071, true)] {
        assert_eq!(nano_auto_block(tokens, 0, false), auto);
        assert!(!nano_auto_block(tokens, 0, true));
        assert!(!nano_auto_block(tokens, 128, false));
    }
}

#[cfg(kani)]
#[kani::proof]
fn nano_auto_block_policy() {
    let tokens: usize = kani::any();
    let block: usize = kani::any();
    let configured: bool = kani::any();
    let auto = nano_auto_block(tokens, block, configured);
    if configured || block != 0 || tokens <= 2048 {
        assert!(!auto);
    } else {
        assert!(auto);
        let boundary = nano_checkpoint_end(nano_prefix(tokens, 128, 8), 128);
        assert!(boundary >= 1920 && boundary <= tokens - 8);
        kani::cover!(tokens == 2049 && boundary == 1920);
        kani::cover!(tokens == 4271 && boundary == 4224);
    }
    kani::cover!(configured && block == 0 && tokens > 2048 && !auto);
}

#[test]
fn nano_blocks_and_mtp_are_exclusive() {
    for n in (0..=129).chain([usize::MAX]) {
        assert_eq!(nano_block_allowed(n, true), n == 0);
        assert_eq!(nano_block_allowed(n, false), n < 129);
    }
}

// A shorter final block can change the projection shapes on the next turn.
fn nano_checkpoint_end(prefix: usize, block: usize) -> usize {
    if block == 128 {
        prefix - prefix % 128
    } else {
        0
    }
}

// Report the executed path, including a block suffix after a full cache hit.
// Sequential snapshots can also have a nonzero offset.
fn nano_prefill_stats(batched: usize, offset: usize, paired: usize) -> (&'static str, usize) {
    if batched != 0 {
        ("blocked", batched - offset)
    } else if paired != 0 {
        ("paired", 0)
    } else {
        ("sequential", 0)
    }
}

#[test]
fn nano_prefill_counts_only_new_block_rows() {
    assert_eq!(nano_prefill_stats(0, 128, 0), ("sequential", 0));
    assert_eq!(nano_prefill_stats(0, 0, 24), ("paired", 0));
    assert_eq!(nano_prefill_stats(2312, 0, 0), ("blocked", 2312));
    assert_eq!(nano_prefill_stats(2312, 2304, 0), ("blocked", 8));
    assert_eq!(nano_prefill_stats(2304, 2304, 0), ("blocked", 0));
}

// The final prompt token must still run through step() to produce logits.
fn nano_serial_boundary(tokens: usize) -> usize {
    nano_checkpoint_end(tokens.saturating_sub(1), 128)
}

#[test]
fn nano_serial_cache_keeps_the_last_token() {
    for (n, expected) in [
        (0, 0),
        (1, 0),
        (128, 0),
        (129, 128),
        (256, 128),
        (4271, 4224),
    ] {
        assert_eq!(nano_serial_boundary(n), expected);
    }
}

#[cfg(kani)]
#[kani::proof]
fn nano_serial_cache_bounds() {
    let tokens: usize = kani::any();
    let boundary = nano_serial_boundary(tokens);
    assert_eq!(boundary % 128, 0);
    if tokens > 0 {
        assert!(boundary < tokens && tokens - boundary <= 128);
        let reused: usize = kani::any();
        if reused <= boundary {
            assert!(reused + 1 <= tokens);
            kani::cover!(tokens == 4271 && reused == 4096);
            kani::cover!(tokens == 129 && reused == 128);
        }
    } else {
        assert_eq!(boundary, 0);
    }
    kani::cover!(tokens == 128 && boundary == 0);
}

// Only the long-context path reaches the first 2048-row staging boundary.
// When it is itself the latest checkpoint, one copy is sufficient.
fn nano_save_anchor(long: bool, boundary: usize, at: usize) -> bool {
    long && boundary > 2048 && at == 2048
}

#[cfg(kani)]
#[kani::proof]
fn nano_prefix_bounds() {
    let request: usize = kani::any();
    let head: bool = kani::any();
    let allowed = nano_block_allowed(request, head);
    assert_eq!(allowed, request == 0 || (!head && request < 129));
    kani::cover!(head && request == 128 && !allowed);
    kani::cover!(!head && request == 128 && allowed);
    kani::cover!(head && allowed);
    let n: usize = kani::any();
    let block: usize = kani::any();
    let tail: usize = kani::any();
    kani::assume(n > 0 && n <= TEXT_CONTEXT && block <= 128 && tail >= 1 && tail <= 16);
    let p = nano_prefix(n, block, tail);
    assert!(p < n);
    assert!(p + 1 <= n);
    let boundary = nano_checkpoint_end(p, block);
    let at: usize = kani::any();
    let long: bool = kani::any();
    if nano_save_anchor(long, boundary, at) {
        assert!(long && block == 128 && at == 16 * block && at < p && at < n);
        kani::cover!(n == 2320 && boundary == 2304);
    }
    kani::cover!(boundary == 2048 && at == 2048 && !nano_save_anchor(long, boundary, at));
    assert!(boundary <= p && boundary % 128 == 0);
    assert!(block == 128 || boundary == 0);
    assert!(block != 128 || p - boundary < 128);
    let reused: usize = kani::any();
    if p > 0 && reused <= boundary {
        let (_, new) = nano_prefill_stats(p, reused, 0);
        assert!(new + reused == p && new < n);
        kani::cover!(n == 2320 && new == 8 && reused == 2304);
        kani::cover!(new == 0 && reused > 0);
    }
    if p == 0 {
        let paired: usize = kani::any();
        assert_eq!(nano_prefill_stats(p, reused, paired).1, 0);
        kani::cover!(paired == 0 && reused == 128);
        kani::cover!(paired == 24 && reused == 0);
    }
    if p > 0 && (tail == 4 || tail == 8) {
        let rows = n - p;
        assert!(valid_nano_suffix(rows));
        assert!(rows * 24 * 3 * 128 <= 101376);
        let row: usize = kani::any();
        if row < rows {
            assert!(row as i32 >= 0 && (row as i32 + 1) <= rows as i32);
            assert!((row + 1) * 1536 <= rows * 24 * 64);
        }
        kani::cover!(block == 128 && rows == 11 && row == 10);
        kani::cover!(block == 128 && rows == 4 && row == 0);
    }
    kani::cover!(n == 131071 && block == 128 && boundary == 130944);
    kani::cover!(n == 300000 && block == 128 && boundary == 299904);
    kani::cover!(boundary == 128 && p > boundary);
    kani::cover!(boundary == 0 && p > 0);
    assert!(p == 0 || (block > 0 && p + tail <= n && p + tail + 3 >= n));
    kani::cover!(n == 1 && p == 0);
    kani::cover!(block == 128 && p == 128 && n == 134);
}

#[test]
fn nano_embedding_inputs_are_checked_before_narrowing() {
    for token in 0..262_144 {
        assert_eq!(nano_embedding_id(token), Some(token as u32));
    }
    for token in [262_144, 1usize << 32, usize::MAX] {
        assert_eq!(nano_embedding_id(token), None);
    }
    for n in [0, 129, usize::MAX] {
        assert!(!valid_nano_embedding_rows(n));
    }
    for n in 1..=128 {
        assert!(valid_nano_embedding_rows(n));
    }
}

#[test]
fn nano_prefix_preserves_the_suffix_and_absorbs_small_remainders() {
    for n in 1..=TEXT_CONTEXT {
        for block in 0..=128 {
            let tail = if n < 32 { 4 } else { 8 };
            let prefix = nano_prefix(n, block, tail);
            assert!(prefix < n);
            let boundary = nano_checkpoint_end(prefix, block);
            assert!(boundary <= prefix && boundary.is_multiple_of(128));
            assert!(if block == 128 {
                prefix - boundary < 128
            } else {
                boundary == 0
            });
            if prefix > 0 {
                assert!(valid_nano_suffix(n - prefix));
            }
            if block == 0 || n <= tail {
                assert_eq!(prefix, 0);
            } else {
                assert!((tail..=tail + 3).contains(&(n - prefix)));
                assert!(prefix.is_multiple_of(block) || prefix % block >= 4);
            }
        }
    }
    assert_eq!(nano_prefix(138, 128, 8), 128);
    assert_eq!(nano_prefix(140, 128, 8), 132);
    assert!(valid_nano_batch(128, 1280, 1280));
    assert!(!valid_nano_batch(129, 1290, 1290));
    assert!(!valid_nano_batch(128, 1280, 1279));
}

#[test]
fn nano_span_limits_host_inputs_and_keeps_each_gpu_batch_bounded() {
    for n in 1usize..=2048 {
        assert!(valid_nano_span(n, n * 10, n * 10, n * 768));
        assert!(!valid_nano_span(n, n * 10, n * 10 - 1, n * 768));
        assert!(!valid_nano_span(n, n * 10, n * 10, n * 768 - 1));
        for offset in (0..n).step_by(128) {
            let count = (n - offset).min(128);
            assert!(valid_nano_batch(count, count * 10, count * 10));
        }
    }
    assert!(!valid_nano_span(0, 0, 0, 0));
    assert!(!valid_nano_span(2049, 20490, 20490, 2049 * 768));
    assert!(!valid_nano_span(usize::MAX, 0, 0, 0));
}

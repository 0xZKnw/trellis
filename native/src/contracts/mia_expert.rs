/// Gate and up share a bank. Both it and down must have exactly two integer
/// bits, with the checkpoint's full intermediate width.
pub(crate) fn bank(dims: [i32; 5], rates: [usize; 2], integer_mul1_silu: bool) -> bool {
    integer_mul1_silu && dims == [2048, 512, 512, 256, 8] && rates == [2, 2]
}

pub(crate) fn compact_rows(rows: i32, enabled: bool) -> bool {
    enabled && (32..64).contains(&rows)
}

#[test]
fn mia_prefill_expert_boundaries() {
    assert!(bank([2048, 512, 512, 256, 8], [2, 2], true));
    assert!(!bank([2048, 512, 510, 256, 8], [2, 2], true));
    assert!(!bank([2048, 512, 512, 256, 8], [2, 3], true));
    for (rows, use_reader) in [(31, false), (32, true), (63, true), (64, false)] {
        assert_eq!(compact_rows(rows, true), use_reader);
        assert!(!compact_rows(rows, false));
    }
}

#[cfg(kani)]
#[kani::proof]
fn mia_prefill_expert_admission() {
    let dims: [i32; 5] = kani::any();
    let rates: [usize; 2] = kani::any();
    let codec: bool = kani::any();
    let rows: i32 = kani::any();
    let selected = bank(dims, rates, codec);
    let [input, hidden, logical_hidden, experts, active] = dims;
    let compatible = codec
        && rates[0] == 2
        && rates[1] == 2
        && input == 2048
        && hidden == 512
        && logical_hidden == hidden
        && experts == 256
        && active == 8;
    assert_eq!(selected, compatible);
    assert_eq!(
        compact_rows(rows, selected),
        selected && rows >= 32 && rows <= 63
    );
    kani::cover!(selected && rows == 32);
    kani::cover!(selected && rows == 63);
    kani::cover!(!selected && rows == 48);
    kani::cover!(selected && rows == 64);
    kani::cover!(!selected && codec && rates[0] == 2 && rates[1] == 3);
}

use super::*;
use std::collections::BTreeSet;

fn cli(fault: &str, protocol: bool) -> Value {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    fixture(dir, "A", "codec", if protocol { fault } else { "" });
    if fault != "absent" {
        fixture(dir, "B", "codec", fault);
    }
    let mut cmd = python();
    cmd.current_dir(dir)
        .arg(root().join("native/check_qmm_tiles.py"))
        .args(["A", "B", "--output", "result.json"]);
    if protocol {
        cmd.args(["--request-timeout", "1.0"]);
    }
    let out = run(
        &mut cmd,
        if protocol || fault == "absent" {
            10
        } else {
            60
        },
    );
    let r = report(&dir.join("result.json"));
    assert_eq!(out.status.success(), fault.is_empty(), "{out:?}");
    if !fault.is_empty() {
        assert_eq!(r["status"], "failed");
        assert_eq!(
            r.get("parity"),
            Some(&if fault == "different" {
                json!(false)
            } else {
                Value::Null
            })
        );
        assert_eq!(r["cases"], json!([]));
        assert!(
            !out.stdout
                .contains("all FP16 outputs finite and bit-identical")
        );
        assert!(out.stderr.contains(r["error"]["message"].as_str().unwrap()));
    }
    if fault != "absent" {
        check_pids(dir, "A", 1);
        check_pids(dir, "B", 1);
    }
    r
}

#[test]
fn all_projections() {
    let r = cli("", false);
    assert_eq!(r["status"], "complete");
    assert_eq!(r["parity"], true);
    let cases = r["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 64);
    let mut seen = BTreeSet::new();
    let mut total = 0;
    for c in cases {
        let width: u64 = c["widths"]
            .as_array()
            .unwrap()
            .iter()
            .map(|w| w.as_u64().unwrap())
            .sum();
        let n = c["rows"].as_u64().unwrap() * width;
        assert!(n > 0 && c["finite_fp16_outputs"] == n && c["bit_exact"] == true);
        assert!(
            seen.insert(json!([c["k"], c["cb"], c["rows"], c["input"], c["widths"]]).to_string())
        );
        total += n;
    }
    assert_eq!(total, 1_887_232);
}

#[test]
fn invalid_outputs() {
    for (fault, msg) in [
        ("empty", "output"),
        ("nonfinite", "output FP16 words must be finite"),
        ("different", "parity differs"),
    ] {
        assert!(
            cli(fault, false)["error"]["message"]
                .as_str()
                .unwrap()
                .contains(msg)
        );
    }
    assert_eq!(cli("absent", false)["error"]["type"], "FileNotFoundError");
}

#[test]
fn protocol_errors() {
    for (fault, msg) in [
        ("silent", "timed out"),
        ("partial", "timed out"),
        ("closed_stdin", "closed stdin"),
        ("eof", "complete JSON"),
        ("invalid", "invalid JSON"),
        ("slow_invalid", "invalid JSON"),
        ("error", "fixture codec failed"),
        ("missing", "no data"),
    ] {
        let r = cli(fault, true);
        assert!(
            r["error"]["message"].as_str().unwrap().contains(msg),
            "{fault}: {r}"
        );
    }
}

#[test]
fn output_shapes_and_fp16_words() {
    let mut args = json!([
        [[0,32768,15360,48128],2,[2]],[[[0,1],[2,3,4,5]],2,[1,2]],
        [[],1,[1]],[[0],2,[1]],[[0,0],1,[1]],[[[0]],1,[1]],[null,1,[1]],[{"0":0},1,[1]],
        [[[0]],1,[1,2]],[[[0],[0,0],[0]],1,[1,2]],[[[],[0,0]],1,[1,2]],[[[0],[0]],1,[1,2]],
        [[[0],[0,0,0]],1,[1,2]],[[0,[0,0]],1,[1,2]],[[0],0,[1]],[[0],-1,[1]],[[],1,[]],[[],1,[0]],[[],1,[-1]]
    ]);
    let args = args.as_array_mut().unwrap();
    for word in json!([true, false, 0.0, "0", null, -1, 65536])
        .as_array()
        .unwrap()
    {
        args.push(json!([[word], 1, [1]]));
    }
    let start = args.len();
    let mut finite = vec![];
    for word in 0..=u16::MAX {
        if half::f16::from_bits(word).is_finite() {
            finite.push(word)
        } else {
            args.push(json!([[word], 1, [1]]));
        }
    }
    assert_eq!(finite.len(), 63488);
    args.push(json!([finite, 1, [finite.len()]]));
    let results = calls("native.check_qmm_tiles", "validate_output", args);
    assert_eq!(results[0]["ok"], args[0][0]);
    assert_eq!(results[1]["ok"], json!([0, 1, 2, 3, 4, 5]));
    for (i, r) in results.iter().enumerate().take(results.len() - 1).skip(2) {
        assert_eq!(r["error"], "ValueError", "{:?}", args[i]);
        let msg = r["message"].as_str().unwrap();
        assert!(msg.contains("output") && (i < start || msg.contains("finite")));
    }
    assert_eq!(results.last().unwrap()["ok"], json!(finite));
}

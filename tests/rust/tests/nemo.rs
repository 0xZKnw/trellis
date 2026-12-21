use super::*;
use sha2::{Digest, Sha256};

fn invoke(script: &str, input: &[u8], args: &[&str]) -> Run {
    execute(
        python().args(["-c", script]).args(args),
        input,
        Duration::from_secs(10),
    )
    .unwrap()
}

#[test]
fn draft_plan() {
    // Keep insertion order: consecutive tensors should coalesce into one read.
    let mut raw = vec![0; 8];
    raw.push(b'{');
    for i in 0..4141 {
        write!(&mut raw, r#""mtp_{i}":{{"data_offsets":[{i},{}]}},"#, i + 1).unwrap();
    }
    raw.extend_from_slice(
        br#""output":{"data_offsets":[4141,4151]},"mtp_last":{"data_offsets":[4151,1388354598]}}"#,
    );
    let script = r#"
import sys,json
from scripts import nemo_mtp as m
data=sys.stdin.buffer.read()
m.fetch=lambda *_:data
if len(sys.argv)>1: m.HEADER=sys.argv[1]
header,ranges=m.plan()
print(json.dumps(ranges))
print(header.hex())
"#;
    let err = invoke(script, &raw, &[]);
    assert!(
        !err.status.success()
            && err
                .stderr
                .contains("ValueError: unexpected safetensors header")
    );
    let out = invoke(script, &raw, &[&format!("{:x}", Sha256::digest(&raw))]);
    assert!(out.status.success(), "{out:?}");
    let (ranges, hex) = out.stdout.trim().split_once('\n').unwrap();
    let base = raw.len();
    assert_eq!(
        serde_json::from_str::<Value>(ranges).unwrap(),
        json!([[base, base + 4141], [base + 4151, base + 1388354598]])
    );
    assert!(hex.len().is_multiple_of(2));
    let header: Vec<_> = (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect();
    assert!(mlxl3_regression::aligned_header(
        header.len() as u64,
        u64::from_le_bytes(header[..8].try_into().unwrap())
    ));
    let rows: Value = serde_json::from_slice(&header[8..]).unwrap();
    assert_eq!(rows.as_object().unwrap().len(), 4142);
    assert!(rows.get("output").is_none());
    for i in 0..4141 {
        assert_eq!(rows[format!("mtp_{i}")]["data_offsets"], json!([i, i + 1]));
    }
    assert_eq!(rows["mtp_last"]["data_offsets"], json!([4141, 1388354588]));
}

#[test]
fn range_response() {
    let script = r#"
import sys,subprocess,json
from pathlib import Path
from scripts import nemo_mtp as m
def curl(args,**kw):
    print(json.dumps(kw))
    Path(args[args.index('-o')+1]).write_bytes(sys.stdin.buffer.read())
    return subprocess.CompletedProcess(args,0,stdout=sys.argv[1].encode())
subprocess.run=curl
print(m.fetch(0,3).hex())
"#;
    let good = "206 bytes 0-2/2301104020";
    for (response, data) in [
        ("", "xx"),
        ("200 ", "xx"),
        ("206 bytes 1-3/2301104020", "xx"),
        (good, "xx"),
        ("206 bytes 1-3/2301104020", "xxx"),
        (good, "xxx"),
    ] {
        let out = invoke(script, data.as_bytes(), &[response]);
        let mut lines = out.stdout.lines();
        let kw: Value = serde_json::from_str(lines.next().unwrap()).unwrap();
        assert!(kw["check"] == true && (1..=300).contains(&kw["timeout"].as_u64().unwrap()));
        if response == good && data == "xxx" {
            assert!(out.status.success());
            assert_eq!(lines.next(), Some("787878"));
        } else {
            assert!(!out.status.success() && out.stderr.contains("ValueError: bad range response"));
        }
    }
}

#[test]
fn draft_publication() {
    let tmp = tempdir().unwrap();
    let dest = tmp.path().join("draft");
    let data = b"meta\x01\x03\x06\x08";
    let digest = format!("{:x}", Sha256::digest(data));
    let script = r#"
import sys,subprocess
from pathlib import Path
from scripts import nemo_mtp as m
m.plan=lambda:(b'meta',[(1,3),(6,8)])
def fetch(start,end):
    if start==6 and sys.argv[2]=='timeout': raise subprocess.TimeoutExpired('curl',90)
    return bytes([start,end])
m.fetch=fetch
m.SHA256=sys.argv[2]
m.extract(Path(sys.argv[1]))
"#;
    for (hash, error) in [
        ("timeout", "TimeoutExpired:"),
        ("bad", "ValueError: unexpected Shelf MTP checksum"),
        (&digest[..], ""),
        (&digest, "FileExistsError:"),
    ] {
        let out = invoke(script, &[], &[dest.to_str().unwrap(), hash]);
        assert_eq!(out.status.success(), error.is_empty(), "{out:?}");
        assert!(out.stderr.contains(error), "{out:?}");
        if hash == digest {
            assert_eq!(fs::read(&dest).unwrap(), data);
        } else {
            assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 0);
        }
    }
}

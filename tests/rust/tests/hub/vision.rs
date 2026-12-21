use super::*;
const SOURCE: &str = "apps/MLXL3Studio/Resources/Image21/edit_vision.py";
const REV: &str = "235fd28de40d745382e9d7a33f008c7735ec21c2";
const CONFIG: &str = "processor/preprocessor_config.json";

fn digest(data: impl AsRef<[u8]>) -> String {
    format!("{:x}", Sha256::digest(data))
}
fn tensor(first: i32, last: i32) -> Value {
    json!({"dtype":"U8","shape":[last-first],"data_offsets":[first,last]})
}

#[test]
fn ranges() {
    let cases = [
        (206, "bytes 2-4/7", "CDE"),
        (200, "bytes 2-4/7", "CDE"),
        (206, "bytes 3-5/7", "CDE"),
        (206, "bytes 2-4/8", "CDE"),
        (206, "bytes 2-4/7", "CD"),
        (206, "bytes 2-4/7", "CDEF"),
    ];
    let args = cases.map(|(code, origin, body)| json!([SOURCE, code, origin, body]));
    let rows = batch(
        r#"
import io,json,sys,runpy
from unittest.mock import Mock
for source,code,origin,body in json.load(sys.stdin):
    get=runpy.run_path(source)['_get_range']
    r=io.BytesIO(body.encode())
    r.status=code
    r.headers={'Content-Range':origin}
    get.__globals__['urlopen']=op=Mock(return_value=r)
    out=io.BytesIO()
    try: get('text_encoder/1.safetensors',7,2,5,out)
    except OSError as e: result=str(e)
    else: result=None
    req=op.call_args.args[0]
    print(json.dumps([result,out.getvalue().decode(),req.full_url,req.get_header('Range'),req.get_header('Authorization'),op.call_args.kwargs]))
"#,
        &args,
    );
    assert_eq!(
        rows[0],
        json!([null,"CDE",format!("https://huggingface.co/OsaurusAI/Qwen-Image-2.1-mflux-4bit/resolve/{REV}/text_encoder/1.safetensors"),"bytes=2-4",null,{"timeout":45}])
    );
    for (r, reason) in rows[1..].iter().zip([
        "did not honor",
        "did not honor",
        "did not honor",
        "Incomplete",
        "Oversized",
    ]) {
        assert!(r[0].as_str().unwrap().contains(reason), "{r}");
    }
}

#[test]
fn packing() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    let mut pins = json!({});
    for (name, header, payload) in [
        (
            "first",
            json!({"visual.b":tensor(5,7),"language_model.a":tensor(2,5),"visual.a":tensor(0,2),"visual.c":tensor(7,8)}),
            "abX!?cde",
        ),
        (
            "second",
            json!({"lm_head.weight":tensor(0,3),"visual.d":tensor(3,7)}),
            "???fghi",
        ),
    ] {
        let bytes = serde_json::to_vec(&header).unwrap();
        let mut raw = (bytes.len() as u64).to_le_bytes().to_vec();
        raw.extend(bytes);
        pins[name] = json!([raw.len() + payload.len(), raw.len(), digest(&raw)]);
        raw.extend(payload.as_bytes());
        fs::write(dir.join(name), raw).unwrap();
    }
    let rows = batch(
        r#"
import json,sys,runpy
from pathlib import Path
for source,folder,pins in json.load(sys.stdin):
    root=Path(folder)
    ranges=[]
    def fetch(name,size,start,end,out):
        ranges.append([name,size,start,end])
        out.write((root/name).read_bytes()[start:end])
    extract=runpy.run_path(source)['_extract_vision']
    extract.__globals__.update(SHARDS=pins,VISION_BYTES=9,VISION_TENSORS=4,_get_range=fetch)
    extract(root/'result')
    print(json.dumps(ranges))
"#,
        &[json!([SOURCE, dir, pins])],
    );
    let a = pins["first"][1].as_u64().unwrap();
    let b = pins["second"][1].as_u64().unwrap();
    assert_eq!(
        rows[0],
        json!([
            ["first", a + 8, 0, a],
            ["second", b + 7, 0, b],
            ["first", a + 8, a, a + 2],
            ["first", a + 8, a + 5, a + 8],
            ["second", b + 7, b + 3, b + 7]
        ])
    );
    let bytes = fs::read(dir.join("result")).unwrap();
    let size = u64::from_le_bytes(bytes[..8].try_into().unwrap());
    assert!(mlxl3_regression::aligned_header(
        (bytes.len() - 9) as u64,
        size
    ));
    let end = 8 + size as usize;
    assert_eq!(
        serde_json::from_slice::<Value>(&bytes[8..end]).unwrap(),
        json!({"visual.a":tensor(0,2),"visual.b":tensor(2,4),"visual.c":tensor(4,5),"visual.d":tensor(5,9)})
    );
    assert_eq!(&bytes[end..], b"abcdefghi");
    for r in calls(
        SOURCE,
        "_plan_vision",
        &[
            json!([[["a",12,4,{"visual.bad":tensor(-1,2)}]]]),
            json!([[["a",12,4,{"visual.bad":tensor(4,9)}]]]),
            json!([[["a",12,4,{"visual.x":tensor(0,4),"visual.y":tensor(3,7)}]]]),
            json!([[["a",12,4,{"visual.x":tensor(0,4)}],["b",12,4,{"visual.x":tensor(0,4)}]]]),
        ],
    ) {
        assert_eq!(r["error"], "ValueError");
    }
}

#[test]
fn repair() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    let cache = |name: &str| root.join(name).join("mlxl3-image21-vision").join(REV);
    let config = json!({CONFIG:[8,digest("metadata")]});
    let mut args = Vec::new();
    for (folder, offline, corrupt) in [
        ("good", false, false),
        ("good", false, false),
        ("good", true, true),
        ("good", false, false),
        ("good", true, false),
        ("bad", false, false),
    ] {
        let good = folder == "good";
        args.push(json!([
            SOURCE,
            root.join(folder),
            offline,
            corrupt,
            if good { config.clone() } else { json!({}) },
            if good { "lens" } else { "fake" },
            digest(if good { "lens" } else { "real" })
        ]));
    }
    let rows = batch(
        r#"
import contextlib,io,json,sys,runpy,types
from pathlib import Path
for source,folder,offline,corrupt,configs,payload,digest in json.load(sys.stdin):
    constants=types.SimpleNamespace(HF_HUB_OFFLINE=offline,HF_ASSETS_CACHE='/fixture')
    sys.modules['huggingface_hub']=types.SimpleNamespace(constants=constants)
    sys.modules['huggingface_hub.constants']=constants
    prepare=runpy.run_path(source)['prepare_edit_vision']
    ctx=prepare.__globals__
    calls=[]
    def config(name,size,checksum,path):
        calls.append([name,size,checksum])
        path.write_bytes(b'metadata')
    def extract(path):
        calls.append('weights')
        path.write_bytes(payload.encode())
    ctx.update(CONFIGS=configs,VISION_FILE_BYTES=4,VISION_SHA256=digest,_download_config=config,_extract_vision=extract)
    if corrupt: (Path(folder)/'mlxl3-image21-vision'/ctx['REVISION']/ctx['VISION_FILE']).write_bytes(b'fake')
    try:
        with contextlib.redirect_stdout(io.StringIO()): result=str(prepare(folder))
    except (FileNotFoundError,ValueError) as e: result=[type(e).__name__,str(e)]
    print(json.dumps([result,calls]))
"#,
        &args,
    );
    for i in [0, 1, 3, 4] {
        assert_eq!(rows[i][0], json!(cache("good")));
    }
    assert_eq!(
        rows[0][1],
        json!([[CONFIG, 8, digest("metadata")], "weights"])
    );
    for i in [1, 2, 4] {
        assert_eq!(rows[i][1], json!([]));
    }
    assert_eq!(rows[2][0][0], "FileNotFoundError");
    assert_eq!(rows[3][1], json!(["weights"]));
    assert_eq!(
        fs::read(cache("good").join("vision.safetensors")).unwrap(),
        b"lens"
    );
    assert_eq!(fs::read(cache("good").join(CONFIG)).unwrap(), b"metadata");
    assert_eq!(rows[5][0][0], "ValueError");
    assert!(
        rows[5][0][1]
            .as_str()
            .unwrap()
            .contains("checksum mismatch")
    );
    assert!(!cache("bad").join("vision.safetensors").exists());
    assert!(!cache("bad").join(".download").exists());
}

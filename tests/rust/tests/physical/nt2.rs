use super::*;
const NT: &str = "physical_flash_nt2";

fn record(key: Value, counts: Value) -> Value {
    json!({"static_key":key,"static_submissions":counts})
}
fn counts(key: usize) -> Value {
    json!([0, 1, 2, 3, 4].map(|i| usize::from(i == key)))
}
fn evidence(key: Value, count: Value) -> Value {
    json!([{"static_k":true,"cases":[record(key,count.clone())],"static_submissions":count},true])
}
#[test]
fn submission_counts() {
    let rows = calls(
        NT,
        "words",
        &[
            json!([[0x3c00, 0x4000], [0x3c00, 0x4000]]),
            json!([[], []]),
            json!([[0x3c00], [0x3c00, 0]]),
            json!([[0x7c00], [0x7c00]]),
            json!([[0], [0]]),
            json!([[0x4000], [0x3c00]]),
            json!([[1.0], [1]]),
            json!([[65536], [1]]),
        ],
    );
    assert_eq!(rows[0]["ok"], 2);
    for r in &rows[1..] {
        assert_eq!(r["error"], "AssertionError");
    }
    let mut args: Vec<_> = (0..5).map(|i| evidence(json!(i), counts(i))).collect();
    args.extend([
        evidence(Value::Null, counts(5)),
        evidence(json!(0), counts(5)),
        evidence(json!(5), counts(5)),
        evidence(json!(-1), counts(5)),
        evidence(json!(true), counts(1)),
        evidence(json!(0), json!([1])),
        evidence(json!(0), json!([1.0, 0, 0, 0, 0])),
        evidence(Value::Null, counts(0)),
    ]);
    for value in [counts(5), json!([true, 0, 0, 0, 0])] {
        let mut bad = args[0].clone();
        bad[0]["static_submissions"] = value;
        args.push(bad);
    }
    let mut disabled = args[0].clone();
    disabled[1] = json!(false);
    args.push(disabled);
    for (i, row) in calls(NT, "static_counts", &args).iter().enumerate() {
        if i < 6 {
            assert_eq!(row["ok"], counts(i));
        } else {
            assert_eq!(row["error"], "AssertionError", "{i}");
        }
    }
    let cases = json!([{"fixed_key":0,"prefix":"real.index_qk_proj"},{"fixed_key":1,"prefix":"real.down_proj"}]);
    let entries=[0,1].map(|i|json!({"fixed_key":i,"fixed_submissions":[1-i,i],"static_key":null,"static_submissions":counts(5)}));
    let base = json!([{"fixed_dims":true,"fixed_submissions":[1,1],"cases":entries},cases,true]);
    let mut args = vec![base.clone()];
    for i in 0..7 {
        let mut bad = base.clone();
        let first = &mut bad[0]["cases"][0];
        match i {
            0 => bad[0]["fixed_submissions"] = json!([0, 0]),
            1 => {
                first["fixed_key"] = Value::Null;
                first["fixed_submissions"] = json!([0, 0]);
            }
            2 => {
                first["static_key"] = json!(0);
                first["static_submissions"] = counts(0);
            }
            3 => first["fixed_key"] = json!(1),
            4 => bad[0]["fixed_dims"] = json!(false),
            5 => bad[0]["cases"] = json!([]),
            _ => bad[1] = json!([{"fixed_key":0},{"fixed_key":1}]),
        }
        args.push(bad);
    }
    let rows = calls(NT, "fixed_counts", &args);
    assert_eq!(rows[0]["ok"], json!([1, 1]));
    for r in &rows[1..] {
        assert_eq!(r["error"], "AssertionError");
    }
}

fn response(enabled: usize, static_k: bool, fault: &str) -> Value {
    let mut records: Vec<_> = (0..5)
        .map(|i| {
            let mut row = if static_k {
                record(json!(i), counts(i))
            } else {
                record(Value::Null, counts(5))
            };
            row["case"] = json!(i);
            row["nt"] = json!(enabled + 1);
            row["nt2_submissions"] = json!(enabled);
            row["words"] = json!(2);
            row
        })
        .collect();
    let mut total = [usize::from(static_k); 5];
    if fault == "fifth" {
        records[4]["static_key"] = Value::Null;
        records[4]["static_submissions"] = counts(5);
        total[4] = 0;
    }
    let mut result = json!({"parity":true,"unequal":0,"cases":records,"nt2_submissions":5*enabled,
        "static_k":static_k,"static_submissions":total});
    if enabled == 1 {
        match fault {
            "parity" => result["parity"] = json!(false),
            "empty" => result["cases"] = json!([]),
            "nt" => result["cases"][0]["nt"] = json!(1),
            "count" => result["cases"][0]["nt2_submissions"] = json!(0),
            "total" => result["nt2_submissions"] = json!(0),
            "words" => result["cases"][0]["words"] = json!(1),
            _ => (),
        }
    }
    result
}

#[test]
fn verification() {
    let tmp = tempdir().unwrap();
    let cases = vec![json!({"generic":false,"candidate_nt":2,"control_nt":1,"words":2}); 5];
    let mut args = Vec::new();
    for fault in [
        "ok",
        "on",
        "off",
        "parity",
        "empty",
        "nt",
        "count",
        "total",
        "words",
        "default",
        "fifth",
        "static_default",
    ] {
        let dir = tmp.path().join(fault);
        fs::create_dir(&dir).unwrap();
        fs::write(
            dir.join("stock.json"),
            json!(vec![[0x3c00, 0x4000]; 5]).to_string(),
        )
        .unwrap();
        fs::write(
            dir.join("invalid-flag.json"),
            r#"{"rejected":true,"fc_hidden_nt":1,"generic_unchanged":true}"#,
        )
        .unwrap();
        fs::write(
            dir.join("static-invalid-flag.json"),
            r#"{"rejected":true,"fc_hidden":true,"fallbacks":true}"#,
        )
        .unwrap();
        let setting = match fault {
            "on" | "fifth" => Some(1),
            "off" => Some(0),
            _ => None,
        };
        let modes = ["0", "1", "default"].map(|v| {
            let enabled = usize::from(v != "0" && !(v == "default" && fault == "default"));
            json!([
                enabled,
                response(enabled, !matches!(fault, "off" | "static_default"), fault)
            ])
        });
        args.push(json!([dir, setting, cases, modes]));
    }
    let rows = memory::batch(
        r#"
import sys,json
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch
sys.path.insert(0,'tests')
import physical_flash_nt2 as driver
for folder,k,cases,modes in json.load(sys.stdin):
    root=Path(folder)
    calls=[]
    def process(cmd,env,log):
        calls.append([cmd[0],env.get('MLXL3_NATIVE_FLASH_NT2'),env.get('MLXL3_NATIVE_FLASH_STATIC_K')])
        if cmd[0]=='stock' or 'true' in calls[-1]: return ''
        dest=Path(env['MLXL3_NT2_FIXTURES'])
        enabled,reply=modes.pop(0)
        (dest/f'native-{enabled}.json').write_text(json.dumps(reply))
        for i in range(5): (dest/f'native-{enabled}-{i}.bin').write_bytes(b'\x00\x3c\x00\x40')
        return 'dyld[1]: /System/Library/Frameworks/Metal.framework/Metal'
    args=SimpleNamespace(model=root,native=Path('native'),stock=Path('stock'),static_k=k)
    report={'status':'started','parity':False}
    with patch.object(driver,'fixtures',return_value=cases),patch.object(driver,'process',side_effect=process):
        try: driver.verify(args,root,report)
        except (AssertionError,FileNotFoundError) as e: error=type(e).__name__
        else: error=None
    print(json.dumps([error,report,calls]))
"#,
        &args,
    );
    for (i, row) in rows.iter().enumerate() {
        let r = &row[1];
        if i >= 3 {
            assert_eq!(
                row[0],
                if i == 9 {
                    "FileNotFoundError"
                } else {
                    "AssertionError"
                },
                "{i}"
            );
            assert_eq!(r["parity"], false);
            continue;
        }
        assert!(row[0].is_null() && r["status"] == "verified" && r["parity"] == true);
        assert_eq!(r["compared"], 30);
        assert_eq!(
            r["static_submissions"],
            json!(vec![if i == 2 { 0 } else { 3 }; 5])
        );
        assert_eq!(r["invalid_flag_recovery"], true);
        if i != 0 {
            assert_eq!(r["static_invalid_flag_recovery"], true);
        }
        let modes = r["modes"].as_array().unwrap();
        assert_eq!(modes.len(), 3);
        for (j, setting) in [json!(0), json!(1), Value::Null].iter().enumerate() {
            assert_eq!(modes[j].get("setting"), Some(setting));
            assert_eq!(
                row[2][1 + j][1],
                json!(setting.as_i64().map(|n| n.to_string()))
            );
            assert_eq!(
                row[2][1 + j][2],
                json!(args[i][1].as_i64().map(|n| n.to_string()))
            );
        }
    }
}

#[test]
fn failure_evidence() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    let rows = memory::batch(
        r#"
import sys,subprocess,json
from pathlib import Path
from unittest.mock import patch
sys.path.insert(0,'tests')
import physical_flash_nt2 as d
for path,silent in json.load(sys.stdin):
    with patch.object(d.subprocess,'run') as run:
        if silent: run.side_effect=subprocess.TimeoutExpired('child',240,'partial','error')
        else: run.return_value=subprocess.CompletedProcess('child',1,'1 passed; 0 failed','bad exit')
        try: d.process(['child'],{},Path(path))
        except Exception as e: print(json.dumps(type(e).__name__))
"#,
        &[
            json!([dir.join("silent"), true]),
            json!([dir.join("failure"), false]),
        ],
    );
    assert_eq!(
        rows,
        json!(["TimeoutExpired", "AssertionError"])
            .as_array()
            .unwrap()
            .clone()
    );
    for (name, msg) in [("silent", "partial"), ("failure", "bad exit")] {
        assert!(fs::read_to_string(dir.join(name)).unwrap().contains(msg));
    }
    let path = dir.join("report.json");
    let mut cmd = python();
    cmd.args([
        "-c",
        r#"
import sys
sys.path.insert(0,'tests')
import physical_flash_nt2 as d
def interrupt(args,root,state):
    state['parity']=True
    raise KeyboardInterrupt
d.verify=interrupt
d.main()
"#,
    ]);
    for name in ["native", "stock"] {
        fs::write(dir.join(name), name).unwrap();
        cmd.arg(dir.join(name));
    }
    cmd.arg(dir).arg(&path);
    let out = run(&mut cmd, 10);
    assert!(!out.status.success() && out.stderr.contains("KeyboardInterrupt"));
    let saved = fs::read(&path).unwrap();
    let data = report(&path);
    assert_eq!(data["status"], "failed");
    assert_eq!(data["parity"], false);
    let out = run(&mut cmd, 10);
    assert!(!out.status.success() && out.stderr.contains("FileExistsError"));
    assert_eq!(fs::read(path).unwrap(), saved);
}

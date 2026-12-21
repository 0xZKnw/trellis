use super::*;
const DRIVER: &str = "docs/measurements/issue58-20261029/pool-speed-driver.py";
const CYCLE: &str = "scripts/analyze_flash_cycle_cache.py";

#[test]
fn golden() {
    let path = root().join("docs/measurements/sushi-20261027/gold-AR-MAIN.json");
    let gold = report(&path);
    let hash = calls(DRIVER, "token_hash", &[json!([gold["tokens"]])]);
    assert_eq!(hash[0]["ok"], "f6b5f974c6db2e7a");
    let full = json!({"token_hash":gold["token_hash"],"cache_context":gold["cache_context"],"stats":{"memory":{
        "process_footprint_bytes":5_000_000_000u64,"process_lifetime_peak_bytes":6_000_000_000u64}}});
    let mut short = full.clone();
    short["token_hash"] = json!("4b46ba2824c9f47c");
    short["cache_context"] = json!(
        gold["cache_context"]
            .as_str()
            .unwrap()
            .chars()
            .take(30)
            .collect::<String>()
    );
    let base = json!([full, gold, 128]);
    let mut args = vec![json!([short, gold, 17]), base.clone()];
    for (ptr, v) in [
        ("/0/token_hash", json!("wrong")),
        ("/0/cache_context", json!("")),
        ("/0/cache_context", short["cache_context"].clone()),
        ("/1/tokens", json!([])),
        ("/1/tokens/0", json!(true)),
        ("/1/token_hash", json!("wrong")),
        ("/0/stats/memory/process_footprint_bytes", json!(0)),
        (
            "/0/stats/memory/process_footprint_bytes",
            json!(12_000_000_000u64),
        ),
    ] {
        args.push(change(&base, ptr, v));
    }
    let rows = calls(DRIVER, "check_golden", &args);
    for r in &rows[..2] {
        assert_eq!(r, &json!({"ok":null}));
    }
    rejected(&rows[2..], "AssertionError");
    for diverge in [false, true] {
        let tmp = tempdir().unwrap();
        let dir = tmp.path();
        prepare_fixture();
        let engine = dir.join("bridge");
        fs::write(&engine,"#!/bin/sh\ncd \"$(dirname \"$0\")\" || exit 1\nexec \"$MLXL3_FIXTURE\" pool bridge ok \"$@\"\n").unwrap();
        fs::set_permissions(&engine, fs::Permissions::from_mode(0o700)).unwrap();
        let mut reply = short.clone();
        reply["stats"].as_object_mut().unwrap().extend(json!({"generated_tokens":17,"decode_tokens":16,"decode_tps":16.,"decode_seconds":1.,"ttft_seconds":1.,"prefill_tps":80.}).as_object().unwrap().clone());
        if diverge {
            reply["token_hash"] = json!("wrong");
        }
        fs::write(dir.join("reply.json"), reply.to_string()).unwrap();
        let config = dir.join("config.json");
        fs::write(&config,json!({"engine":engine,"model":dir,"output":dir.join("output"),"golden":path,"tokens":17,"repeats":1,"prompt":"MAIN"}).to_string()).unwrap();
        let mut cmd = python();
        cmd.arg(DRIVER).arg(&config);
        let out = run(&mut cmd, 15);
        assert_eq!(out.status.success(), !diverge, "{out:?}");
        if diverge {
            assert!(out.stderr.contains("AssertionError: external token oracle"));
        }
        let report_path = dir.join("output/report.json");
        let r = report(&report_path);
        assert_eq!(r["status"], if diverge { "failed" } else { "validated" });
        assert!(r["reaped"] == true && r["reader_joined"] == true);
        assert_eq!(r["runs"].as_array().unwrap().len(), usize::from(!diverge));
        let saved = fs::read(&report_path).unwrap();
        let out = run(&mut cmd, 10);
        assert!(
            !out.status.success()
                && out
                    .stderr
                    .contains("AssertionError: preserve previous results")
        );
        assert_eq!(fs::read(&report_path).unwrap(), saved);
        check_pids(dir, "bridge", 1);
    }
}

#[test]
fn physical_observations() {
    let script = r#"
import sys,math,json
from scripts import analyze_flash_cycle_cache as m
for operation,args in json.load(sys.stdin):
    try:
        if operation=='init':
            pool=m.Pool(*args)
            counts=[0,0,0]
            result=None
        elif operation=='reserve':
            result=[pool.reserve(*args),pool.keys,pool.generations,pool.weights,pool.scale,pool.cycle_observations]
        elif operation=='observe':
            result=[m.observe(pool,0,args[0],counts,args[1],True),counts]
        elif operation=='far':
            result=m.far_key(*args)
            if math.isinf(result): result='infinite'
        elif operation=='duplicate':
            result=json.loads(args[0],object_pairs_hook=m.unique_object)
        else: raise RuntimeError(operation)
        print(json.dumps({'ok':result}))
    except ValueError as e: print(json.dumps({'error':str(e)}))
"#;
    let cases = json!([
        ["init",[1,8,3]],["observe",[{"ids":[5,1,3],"slots_hit":[[2,false],[0,false],[1,false]]},false]],
        ["observe",[{"ids":[5,1,3],"slots_hit":[[1,true],[0,true],[2,true]]},true]],
        ["far",[48,0,0,1]],["far",[48,0,1,1]],["far",[48,47,0,1]],["far",[48,0,1,0.5]],["far",[48,0,1,0]],
        ["init",[2,4,3,true]],["reserve",[0,[0],false]],["reserve",[0,[0],true]],["reserve",[0,[1],true]],
        ["init",[2,8,4,true]],["reserve",[0,[0,1],true]],["reserve",[1,[0,1],true]],["reserve",[0,[0,2],true,[1],[2]]],
        ["reserve",[1,[3,4],true,[0,1,2]]],["init",[1,4,2]],["reserve",[0,[1],false,[0]]],["reserve",[0,[2],false]],
        ["init",[0,8,4]],["init",[2,false,4]],["init",[2,8,-1]],["init",[2,8,4]],
        ["reserve",[2,[0],true]],["reserve",[0,[],true]],["reserve",[0,[true],true]],["reserve",[0,[8],true]],["reserve",[0,[0,1,2,3,4],true]],
        ["far",[2,0,1,"__NAN__"]],["far",[2,0,1,"__INF__"]],["far",[2,0,1,-0.1]],["far",[2,0,1,1.01]],
        ["duplicate",["{\"status\":1,\"status\":2}"]]
    ]);
    let rows = crate::memory::batch(script, cases.as_array().unwrap());
    for (i, r) in rows.iter().enumerate() {
        if matches!(i,2|16|20..=22|24..) {
            assert!(!r["error"].as_str().unwrap().is_empty());
        } else {
            assert!(r.get("ok").is_some(), "{i} {r}");
        }
    }
    let ok = |i: usize| &rows[i]["ok"];
    assert_eq!(ok(1), &json!([0, [0, 3, 3 * BYTES]]));
    assert!(
        rows[2]["error"]
            .as_str()
            .unwrap()
            .contains("physical slot/hit")
    );
    for (i, n) in [48., 1., 1., 49.].into_iter().enumerate() {
        assert_eq!(ok(3 + i).as_f64(), Some(n));
    }
    assert_eq!(ok(7), "infinite");
    assert!(
        ok(9)[3][0]
            .as_array()
            .unwrap()
            .iter()
            .all(|v| v.as_f64() == Some(0.))
    );
    for (i, j, w) in [(10, 0, 1. / 64.), (11, 0, 63. / 4096.), (11, 1, 1. / 64.)] {
        let v = ok(i)[3][0][j].as_f64().unwrap() * ok(i)[4][0].as_f64().unwrap();
        assert!((v - w).abs() < 1e-12);
    }
    assert_eq!(ok(11)[5], 2);
    assert_eq!(ok(15)[0], json!([[0, true], [3, false]]));
    for i in [1, 2] {
        assert_eq!(ok(15)[1][i], ok(14)[1][i]);
    }
    assert_eq!(ok(15)[2][3], 2);
    assert!(rows[16]["error"].as_str().unwrap().contains("protected"));
    assert_eq!(ok(18)[0], json!([[1, false]]));
    assert_eq!(ok(19)[0], json!([[0, false]]));
}

// Evaluate every eligible slot from scratch. No resident map, heap, cached
// head, or lazy scale. Ties are settled by age and physical slot number.
#[derive(Default)]
struct Scan {
    slots: [Option<(usize, usize)>; 8],
    age: [usize; 8],
    generation: [usize; 8],
    count: [[usize; 8]; 3],
    probability: [[f64; 8]; 3],
}
impl Scan {
    fn visit(&mut self, visit: usize, ids: [usize; 2], cyclic: bool) -> [(usize, bool); 2] {
        let layer = visit % 3;
        if (visit / 3 + 1).is_multiple_of(16) {
            for n in &mut self.count[layer] {
                *n /= 2;
            }
        }
        if cyclic {
            for (id, p) in self.probability[layer].iter_mut().enumerate() {
                *p = (*p * 63. + f64::from(ids.contains(&id))) / 64.;
            }
        }
        let mut order = ids;
        order.sort();
        let mut hits = [false; 8];
        for id in order {
            let key = (layer, id);
            let slot = if let Some(s) = self.slots.iter().position(|v| *v == Some(key)) {
                hits[id] = true;
                s
            } else {
                let available = |s: &usize| {
                    !((*s == 0 && visit.is_multiple_of(13))
                        || (*s == 1 && visit.is_multiple_of(17)))
                };
                let free = (0..8).filter(available).find(|&s| self.slots[s].is_none());
                let s = free.unwrap_or_else(|| {
                    let mut best = None;
                    for l in 0..3 {
                        let eligible = (0..8).filter(available).filter(|&s| {
                            self.slots[s]
                                .is_some_and(|(k, e)| k == l && (k != layer || !ids.contains(&e)))
                        });
                        let score = |s: usize| {
                            let e = self.slots[s].unwrap().1;
                            if cyclic {
                                self.probability[l][e]
                            } else {
                                self.count[l][e] as f64
                            }
                        };
                        if let Some(s) = eligible.min_by(|&a, &b| {
                            score(a)
                                .total_cmp(&score(b))
                                .then(self.age[a].cmp(&self.age[b]))
                        }) {
                            let p = score(s);
                            let rank = if cyclic {
                                let distance = (1..=3).find(|d| (layer + d) % 3 == l).unwrap();
                                -(distance as f64 + 3. * (1. - p) / p)
                            } else {
                                p
                            };
                            let candidate = (rank, self.age[s], s);
                            if best.is_none_or(|b| candidate < b) {
                                best = Some(candidate);
                            }
                        }
                    }
                    best.unwrap().2
                });
                self.slots[s] = Some(key);
                self.generation[s] += 1;
                s
            };
            self.age[slot] = visit + 1;
            self.count[layer][id] += 1;
        }
        ids.map(|id| {
            (
                self.slots
                    .iter()
                    .position(|k| *k == Some((layer, id)))
                    .unwrap(),
                hits[id],
            )
        })
    }
}

#[test]
fn cached_heads() {
    let script = r#"
import json,random,sys
from scripts.analyze_flash_cycle_cache import Pool
r=random.Random(138)
for cycle,requests in json.load(sys.stdin):
    pool=Pool(3,8,8,cycle=cycle)
    for layer,decode,leased,pending in requests:
        ids=r.sample(range(8),2)
        result=pool.reserve(layer,ids,decode,set(leased),set(pending))
        print(json.dumps([ids,result,pool.keys,pool.generations,list(map(len,pool.resident)),len(pool.where)]))
"#;
    let requests: Vec<_> = (0..360)
        .map(|i| {
            json!([
                i % 3,
                i % 60 >= 15,
                if i % 13 == 0 { vec![0] } else { vec![] },
                if i % 17 == 0 { vec![1] } else { vec![] }
            ])
        })
        .collect();
    let input = json!([[false, requests], [true, requests]]);
    let out = execute(
        python().args(["-c", script]),
        &serde_json::to_vec(&input).unwrap(),
        Duration::from_secs(10),
    )
    .unwrap();
    assert!(out.status.success(), "{out:?}");
    assert_eq!(out.stdout.lines().count(), 720);
    let mut scan = Scan::default();
    for (i, line) in out.stdout.lines().enumerate() {
        let visit = i % 360;
        if visit == 0 {
            scan = Scan::default();
        }
        let row: Value = serde_json::from_str(line).unwrap();
        let ids = serde_json::from_value(row[0].clone()).unwrap();
        let mapped = scan.visit(visit, ids, i >= 360 && visit % 60 >= 15);
        assert_eq!(row[1], json!(mapped), "visit {i}");
        assert_eq!(row[2], json!(scan.slots));
        assert_eq!(row[3], json!(scan.generation));
        assert_eq!(
            row[4]
                .as_array()
                .unwrap()
                .iter()
                .map(|n| n.as_u64().unwrap())
                .sum::<u64>(),
            row[5].as_u64().unwrap()
        );
        assert!(row[5].as_u64().unwrap() <= 8);
    }
}

#[test]
fn failed_replay() {
    let r = calls(
        CYCLE,
        "replay",
        &[
            json!([{"phases":[{"prefill":[{"ids":[0],"slots_hit":[[0,false]]}]}]},"physical_per_layer_LFU53",0]),
        ],
    );
    assert!(
        r[0]["error"] == "TimeoutError" && r[0]["message"].as_str().unwrap().contains("deadline")
    );
    rejected(
        &calls(
            CYCLE,
            "validate_capture",
            &[json!([{"status":"complete_ar_routes"}])],
        ),
        "ValueError",
    );
    let tmp = tempdir().unwrap();
    let source = tmp.path().join("source");
    let path = tmp.path().join("report");
    fs::write(&source, "{}").unwrap();
    let mut cmd = python();
    cmd.args([CYCLE, "--capture"])
        .arg(source)
        .arg("--out")
        .arg(&path);
    let out = run(&mut cmd, 10);
    assert!(
        !out.status.success()
            && out.stderr.contains("ValueError:")
            && out.stderr.contains("SHA256")
    );
    let saved = fs::read(&path).unwrap();
    assert_eq!(report(&path)["status"], "failed");
    let out = run(&mut cmd, 10);
    assert!(!out.status.success() && out.stderr.contains("FileExistsError:"));
    assert_eq!(saved, fs::read(&path).unwrap());
}

use super::*;
use std::os::unix::fs::symlink;

const ENGINE: &str = "scripts/package_engine.py";
const INFO: &str = "scripts/build_manifest.py";
const PLIST: &str = "apps/MLXL3Studio/Resources/Info.plist";

fn project(dir: &Path, git: bool) {
    for path in [
        ENGINE,
        INFO,
        PLIST,
        "Cargo.toml",
        "LICENSE",
        "LICENSES/MTPLX-NOTICE.txt",
        "LICENSES/TensorFold-NOTICE.txt",
        "LICENSES/Apache-2.0.txt",
        "LICENSES/MLX-VLM-MIT.txt",
        "LICENSES/PonyExl3-NOTICE.txt",
    ] {
        let dest = dir.join(path);
        fs::create_dir_all(dest.parent().unwrap()).unwrap();
        fs::copy(root().join(path), dest).unwrap();
    }
    if git {
        for args in [
            &["init", "-q"][..],
            &["add", "."],
            &[
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=fixture@invalid",
                "-c",
                "commit.gpgsign=false",
                "commit",
                "-qm",
                "fixture",
            ],
        ] {
            let out = run(Command::new("git").current_dir(dir).args(args), 10);
            assert!(out.status.success(), "{out:?}");
        }
    } else {
        fs::write(
            dir.join("Cargo.toml"),
            "[package]\nname='fixture'\nversion='1.4.5'\n",
        )
        .unwrap();
        fs::write(dir.join(PLIST),"<plist version=\"1.0\"><dict><key>CFBundleShortVersionString</key><string>1.4.4</string></dict></plist>").unwrap();
    }
}

fn runtime(dir: &Path, backend: &str) -> PathBuf {
    let path = dir.join("runtime");
    fs::create_dir_all(&path).unwrap();
    fs::write(path.join("mlxl3"), b"native engine fixture").unwrap();
    if backend == "mlx" {
        for (i, name) in MLX.iter().enumerate() {
            fs::write(path.join(name), vec![i as u8 + 2; 13 * (i + 2)]).unwrap();
        }
    }
    path
}

fn cli(dir: &Path, runtime: &Path, dist: &Path, args: &[&str]) -> Run {
    run(
        python()
            .current_dir(dir.parent().unwrap())
            .arg(dir.join(ENGINE))
            .arg(runtime)
            .arg(dist)
            .args(args),
        20,
    )
}

fn inspect(path: &Path, runtime: &Path, backend: &str, version: &str) -> Value {
    let stream = flate2::read::GzDecoder::new(fs::File::open(path).unwrap());
    let mut archive = tar::Archive::new(stream);
    let mut entries = archive.entries().unwrap();
    let entry = entries.next().unwrap().unwrap();
    assert_eq!(entry.path().unwrap(), Path::new("engine.json"));
    assert!(entry.size() <= 65536);
    let manifest: Value = serde_json::from_reader(entry).unwrap();
    assert_eq!(manifest, report(&runtime.join("engine.json")));
    assert_eq!(manifest["version"], version);
    assert_eq!(manifest["bridge_protocol"], 1);
    assert_eq!(manifest["architecture"], "arm64");
    let mut names = vec!["mlxl3"];
    if backend == "metal" {
        assert_eq!(manifest["backend"], "metal");
        assert_eq!(manifest["schema"], 2);
        assert_eq!(manifest["minimum_app_version"], "2.0.0");
    } else {
        names.extend(MLX);
        assert_eq!(manifest["schema"], 1);
    }
    let notices = &manifest["notices"];
    let license = notices["MLXL3"].as_str().unwrap();
    assert!(license.starts_with("                    GNU GENERAL PUBLIC LICENSE\n                       Version 3, 29 June 2007"));
    assert_eq!(
        format!("{:x}", Sha256::digest(license)),
        "3972dc9744f6499f0f9b2dbf76696f2ae7ad8af9b23dde66d6af86c9dfb36986"
    );
    for (key, phrase) in [
        ("MTPLX", "Powered by MTPLX"),
        ("TensorFold", "TensorFold contributors"),
        ("TensorFold", "cb2ebf0540f42604e2759b2ddef497861e928248"),
        ("Apache-2.0", "Apache License"),
        ("MLX-VLM", "MIT License"),
        ("PonyExl3", "Copyright 2026 Theinruj Toranavikrai"),
    ] {
        assert!(notices[key].as_str().unwrap().contains(phrase));
    }
    assert_eq!(manifest["files"].as_object().unwrap().len(), names.len());
    for name in names {
        let mut entry = entries.next().unwrap().unwrap();
        assert_eq!(entry.path().unwrap(), Path::new(name));
        let header = entry.header();
        assert!(header.entry_type().is_file());
        assert_eq!(
            (
                header.uid().unwrap(),
                header.gid().unwrap(),
                header.mtime().unwrap()
            ),
            (0, 0, 0)
        );
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        assert_eq!(bytes, fs::read(runtime.join(name)).unwrap());
        assert_eq!(
            manifest["files"][name],
            json!({"size":bytes.len(),"sha256":format!("{:x}",Sha256::digest(&bytes))})
        );
    }
    assert!(entries.next().is_none());
    manifest
}

#[test]
fn reproducible() {
    let tmp = tempdir().unwrap();
    let mut args = Vec::new();
    for (i, (backend, version, suffix)) in [
        ("mlx", "1.2.0", None),
        ("mlx", "1.3.9", None),
        ("mlx", "1.4.0", None),
        ("mlx", "1.4.10", None),
        ("mlx", "2.0.0", None),
        ("metal", "2.0.2", None),
        ("mlx", "2.0.4", Some("-beta.1")),
        ("mlx", "2.0.4", Some("-beta.2")),
        ("mlx", "2.0.4", Some("")),
    ]
    .into_iter()
    .enumerate()
    {
        let dir = tmp.path().join(i.to_string());
        let rt = runtime(&dir, backend);
        let tag = suffix.map(|s| format!("engine-v{version}{s}"));
        let mut first = None;
        for folder in ["one", "two"] {
            let dist = dir.join(folder);
            let mut cmd = python();
            cmd.arg(ENGINE)
                .arg(&rt)
                .arg(&dist)
                .args(["--backend", backend, "--version", version]);
            if let Some(t) = &tag {
                cmd.args(["--release-tag", t]);
            }
            let out = run(&mut cmd, 20);
            assert!(out.status.success(), "{out:?}");
            let path = dist.join(format!(
                "MLXL3-Engine-v{version}{}-arm64.tar.gz",
                suffix.unwrap_or_default()
            ));
            assert_eq!(Path::new(out.stdout.trim()), path);
            let data = inspect(&path, &rt, backend, version);
            if backend == "mlx" {
                assert_eq!(
                    data["minimum_app_version"],
                    if i < 2 { "1.2.0" } else { "1.4.0" }
                );
            }
            assert_eq!(data["release_tag"], json!(tag));
            let bytes = fs::read(path).unwrap();
            if let Some(original) = &first {
                assert_eq!(original, &bytes);
            }
            first = Some(bytes);
        }
        if i == 0 {
            for tag in [
                "engine-v2.0.5",
                "engine-v2.0.4-beta.0",
                "engine-v2.0.4-beta.01",
                "engine-v2.0.4-beta.1١",
                "engine-v2.0.4/escape",
            ] {
                args.push(json!([rt, dir.join("invalid"), "2.0.4", "mlx", tag]));
            }
        }
    }
    for row in try_package(&args) {
        assert!(row.as_str().unwrap().contains("release tag"));
    }
}

fn try_package(args: &[Value]) -> Vec<Value> {
    let rows = memory::batch(
        r#"
import sys,json
from pathlib import Path
from scripts.package_engine import package
for runtime,out,*args in json.load(sys.stdin):
    try: print(json.dumps(str(package(Path(runtime),Path(out),*args))))
    except ValueError as e: print(json.dumps(str(e)))
"#,
        args,
    );
    for arg in args {
        assert!(!Path::new(arg[1].as_str().unwrap()).exists(), "{arg}");
    }
    rows
}

#[test]
fn bad_runtime() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    let mut args = Vec::new();
    let rt = runtime(dir, "mlx");
    for v in [
        "../1.2.0",
        "v1.2.0",
        "1.2",
        "01.2.0",
        "1.2.0-beta",
        "1.2.0\n",
        "1.2.0/../2.0.0",
    ] {
        args.push(json!([rt, dir.join("dist"), v]));
    }
    for name in [
        "missing",
        "empty",
        "symlink",
        "directory",
        "oversize",
        "linked",
    ] {
        let root = dir.join(name);
        let rt = runtime(&root, "mlx");
        let engine = rt.join("mlxl3");
        if name != "linked" {
            fs::remove_file(&engine).unwrap();
        }
        match name {
            "empty" => fs::write(engine, []).unwrap(),
            "symlink" => symlink(rt.join(MLX[0]), engine).unwrap(),
            "directory" => fs::create_dir(engine).unwrap(),
            "oversize" => fs::File::create(engine)
                .unwrap()
                .set_len((256 << 20) + 1)
                .unwrap(),
            "linked" => {
                fs::write(dir.join("protected"), "keep").unwrap();
                symlink(dir.join("protected"), rt.join("engine.json")).unwrap();
            }
            _ => (),
        }
        args.push(json!([rt, root.join("dist"), "1.2.0"]));
    }
    for extra in MLX.into_iter().chain(["other"]) {
        let root = dir.join(extra);
        let rt = runtime(&root, "metal");
        fs::write(rt.join(extra), "unexpected").unwrap();
        args.push(json!([rt, root.join("dist"), "2.0.2", "metal"]));
    }
    for (i, row) in try_package(&args).iter().enumerate() {
        assert!(
            row.as_str().unwrap().contains(match i {
                0..=6 => "invalid engine version",
                7 | 9 | 10 => "missing or linked",
                8 | 11 => "invalid engine file size",
                12 => "linked runtime manifest",
                _ => "unexpected file",
            }),
            "{i} {row}"
        );
    }
    assert_eq!(fs::read(dir.join("protected")).unwrap(), b"keep");
    let dist = dir.join("dist");
    let out = run(
        python()
            .arg(ENGINE)
            .arg(&rt)
            .arg(&dist)
            .args(["--version", "1.2.0"]),
        20,
    );
    assert!(out.status.success(), "{out:?}");
    let path = Path::new(out.stdout.trim());
    let saved = fs::read(path).unwrap();
    let rows = memory::batch(
        r#"
import json,sys
from pathlib import Path
from scripts import package_engine as m
real=m.manifest
def changed(path,*args):
    global calls
    calls+=1
    if calls==2: (path/'mlxl3').write_bytes(b'modified during package')
    return real(path,*args)
m.manifest=changed
for runtime,folder in json.load(sys.stdin):
    calls=0
    try: m.package(Path(runtime),Path(folder),'1.2.0')
    except ValueError as e: print(json.dumps([calls,str(e)]))
"#,
        &[json!([rt, dist])],
    );
    assert_eq!(rows[0], json!([2, "runtime changed while packaging"]));
    assert_eq!(fs::read(path).unwrap(), saved);
    assert_eq!(fs::read_dir(dist).unwrap().count(), 1);
}

#[test]
fn cli_defaults() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path().join("copied-project");
    project(&dir, false);
    let cargo = dir.join("Cargo.toml");
    let dist = dir.join("dist");
    for backend in ["mlx", "metal"] {
        let rt = runtime(&tmp.path().join(backend), backend);
        let out = cli(
            &dir,
            &rt,
            &dist,
            if backend == "mlx" {
                &[]
            } else {
                &["--backend", "metal"]
            },
        );
        assert!(out.status.success(), "{out:?}");
        let path = dist.join("MLXL3-Engine-v1.4.5-arm64.tar.gz");
        assert_eq!(Path::new(out.stdout.trim()), path);
        assert_eq!(fs::read_dir(&dist).unwrap().count(), 1);
        inspect(&path, &rt, backend, "1.4.5");
        fs::remove_dir_all(&dist).unwrap();
        if backend == "metal" {
            let out = cli(&dir, &rt, &dist, &["--backend", "unknown"]);
            assert!(out.status.code() == Some(2) && !dist.exists());
        }
    }
    let rt = runtime(tmp.path(), "mlx");
    fs::remove_file(dir.join(PLIST)).unwrap();
    for text in [None, Some("[broken"), Some("[package]\nversion='../bad'\n")] {
        if let Some(s) = text {
            fs::write(&cargo, s).unwrap();
        } else {
            fs::remove_file(&cargo).unwrap();
        }
        let out = cli(&dir, &rt, &dist, &["--version", "2.3.4"]);
        assert!(out.status.success(), "{out:?}");
        let path = dist.join("MLXL3-Engine-v2.3.4-arm64.tar.gz");
        assert_eq!(Path::new(out.stdout.trim()), path);
        inspect(&path, &rt, "mlx", "2.3.4");
        fs::remove_dir_all(&dist).unwrap();
        fs::remove_file(rt.join("engine.json")).unwrap();
    }
}

#[test]
fn bad_cli() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path().join("copied-project");
    project(&dir, false);
    let cargo = dir.join("Cargo.toml");
    let rt = runtime(tmp.path(), "mlx");
    let dist = dir.join("dist");
    let reject = |args: &[&str], reason: &str| {
        let out = cli(&dir, &rt, &dist, args);
        assert!(
            !out.status.success() && !out.stderr.is_empty() && out.stderr.contains(reason),
            "{out:?}"
        );
        assert!(!dist.exists() && !rt.join("engine.json").exists());
    };
    fs::remove_file(&cargo).unwrap();
    reject(&[], "FileNotFoundError");
    for v in ["", "v1.4.5", "../1.4.5", "1.4.5-beta"] {
        reject(&["--version", v], "invalid engine version");
    }
    for text in [
        &b"[broken"[..],
        b"\xff",
        b"",
        b"[package]\nname='fixture'\n",
        b"package=[]\n",
        b"[package]\nversion=145\n",
        b"[package]\nversion=[]\n",
        b"[package]\nversion='../1.4.5'\n",
        b"[package]\nversion='1.4'\n",
        b"[package]\nversion='01.4.5'\n",
        b"[package]\nversion=''\n",
    ] {
        fs::write(&cargo, text).unwrap();
        reject(&[], "Error");
    }
    for args in [
        &[][..],
        &["runtime"],
        &["runtime", "dist", "--version"],
        &["runtime", "dist", "--unknown"],
    ] {
        let out = run(
            python()
                .current_dir(tmp.path())
                .arg(dir.join(ENGINE))
                .args(args),
            20,
        );
        assert!(
            out.status.code() == Some(2)
                && out.stderr.contains("usage:")
                && out.stderr.contains("error:")
        );
        assert!(!dist.exists() && !tmp.path().join("dist").exists());
    }
    fs::write(cargo, "[package]\nversion='1.4.5'\n").unwrap();
    fs::remove_file(rt.join("mlxl3")).unwrap();
    reject(&[], "missing or linked engine file");
}

fn bundle(dir: &Path, backend: &str, tag: bool) -> PathBuf {
    let dest = dir.join("App/Contents/Resources");
    let rt = runtime(&dest, backend);
    let mut args = vec!["--version", "2.0.2", "--backend", backend];
    if tag {
        args.extend(["--release-tag", "engine-v2.0.2-beta.2"]);
    }
    let out = cli(dir, &rt, &dir.join("dist"), &args);
    assert!(out.status.success(), "{out:?}");
    rt
}

fn info(dir: &Path, flag: Option<&str>, sdk: &str, desktop: &Path, valid: bool) -> Value {
    let path = dir.join("App/Contents/Resources/build-info.json");
    if path.exists() {
        fs::remove_file(&path).unwrap();
    }
    let mut cmd = python();
    cmd.arg(dir.join(INFO))
        .arg(&path)
        .env("MLXL3_MACOS_SDK", sdk)
        .env("MLXL3_DESKTOP_SDK", desktop)
        .env_remove("MLXL3_ENGINE_BACKEND");
    if let Some(flag) = flag {
        cmd.env("MLXL3_ENGINE_BACKEND", flag);
    }
    let out = run(&mut cmd, 10);
    assert_eq!(out.status.success(), valid, "{out:?}");
    assert_eq!(path.exists(), valid);
    if valid {
        report(&path)
    } else {
        assert!(out.stderr.contains("Error:"));
        Value::Null
    }
}

#[test]
fn identity() {
    let invalid = [
        json!([true, null]),
        json!([0, null]),
        json!([1, "metal"]),
        json!([2, null]),
        json!([2, "mlx"]),
        json!([2, "cpu"]),
        json!([3, "metal"]),
    ];
    for r in calls(INFO, "runtime_backend", &invalid) {
        assert_eq!(r["error"], "ValueError");
    }
    for backend in ["metal", "mlx"] {
        let tmp = tempdir().unwrap();
        let dir = tmp.path();
        project(dir, true);
        let rt = bundle(dir, backend, false);
        let sdk = "/fixture/SDK";
        for flag in [None, Some("metal"), Some("mlx")] {
            let data = info(dir, flag, sdk, dir, true);
            assert_eq!(
                data["runtime"],
                if backend == "mlx" {
                    "Rust + MLX 0.32.2"
                } else {
                    "Rust + Metal"
                }
            );
            assert_eq!(
                data["engine"],
                json!({"backend":backend,"version":"2.0.2","sha256":format!("{:x}",Sha256::digest(fs::read(rt.join("mlxl3")).unwrap()))})
            );
            assert_eq!(
                data["quantizer_runtime"],
                "mlxl3-convert (Rust + MLX + Metal)"
            );
            assert_eq!(data["swift_sdk"], sdk);
            assert_eq!(data["tracked_changes"], false);
            assert!(!data["commit"].as_str().unwrap().is_empty());
        }
        bundle(dir, backend, true);
        let data = info(dir, None, sdk, dir, true);
        assert_eq!(data["engine"]["release_tag"], "engine-v2.0.2-beta.2");
        assert_eq!(data["engine"]["version"], "2.0.2");
    }
}

#[test]
fn sdk_selection() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    project(dir, true);
    bundle(dir, "mlx", false);
    let generic = dir.join("SDKs/MacOSX.sdk");
    let versioned = dir.join("SDKs/MacOSX27.2.sdk");
    fs::create_dir_all(&versioned).unwrap();
    symlink(versioned.file_name().unwrap(), &generic).unwrap();
    assert_eq!(
        info(dir, None, "", &generic, true)["swift_sdk"],
        json!(versioned.canonicalize().unwrap())
    );
    let data = info(dir, None, "/fixture/SDK", &generic, true);
    assert_eq!(data["swift_sdk"], "/fixture/SDK");
    assert_eq!(data.get("swift_sdk_version"), Some(&Value::Null));
    fs::remove_file(&generic).unwrap();
    fs::rename(&versioned, &generic).unwrap();
    symlink(generic.file_name().unwrap(), versioned).unwrap();
    for (settings, expected) in [
        (None, None),
        (
            Some(r#"{"Version":"27.2","CanonicalName":"macosx27.2"}"#),
            Some("27.2"),
        ),
        (Some(r#"{"Version":"26.5"}"#), Some("26.5")),
        (Some(r#"{"Version":""}"#), None),
        (Some(r#"{"Version":27}"#), None),
        (Some("[]"), None),
        (Some("not json"), None),
    ] {
        if let Some(s) = settings {
            fs::write(generic.join("SDKSettings.json"), s).unwrap();
        }
        let data = info(dir, None, "", &generic, true);
        assert_eq!(data["swift_sdk"], json!(generic.canonicalize().unwrap()));
        assert_eq!(data.get("swift_sdk_version"), Some(&json!(expected)));
    }
}

#[test]
fn damaged_bundle() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    project(dir, true);
    for fault in [
        "missing", "schema", "boolean", "backend", "hash", "size", "empty", "extra", "symlink",
        "json",
    ] {
        let rt = bundle(dir, "metal", false);
        let path = rt.join("engine.json");
        let mut data = report(&path);
        match fault {
            "missing" => fs::remove_file(rt.join("mlxl3")).unwrap(),
            "schema" => data["schema"] = json!(3),
            "boolean" => data["bridge_protocol"] = json!(true),
            "backend" => data["backend"] = json!("cpu"),
            "hash" => data["files"]["mlxl3"]["sha256"] = json!("a".repeat(64)),
            "size" => data["files"]["mlxl3"]["size"] = json!(true),
            "empty" => fs::write(rt.join("mlxl3"), []).unwrap(),
            "extra" => fs::write(rt.join("hidden.dylib"), "foreign").unwrap(),
            "symlink" => {
                let foreign = dir.join("foreign.json");
                fs::rename(&path, &foreign).unwrap();
                symlink(foreign, &path).unwrap();
            }
            "json" => fs::write(&path, "[").unwrap(),
            _ => unreachable!(),
        }
        if !matches!(fault, "symlink" | "json") {
            fs::write(&path, data.to_string()).unwrap();
        }
        info(dir, None, "/fixture/SDK", dir, false);
        fs::remove_dir_all(rt).unwrap();
    }
}

use super::*;
mod archive;
use sha2::{Digest, Sha256};
use std::sync::OnceLock;

const MLX: [&str; 3] = ["libmlx.dylib", "libjaccl.dylib", "mlx.metallib"];

fn packager() -> &'static Path {
    static BINARY: OnceLock<PathBuf> = OnceLock::new();
    BINARY.get_or_init(|| {
        let dir = root().join("scripts/packaging");
        let out = run(
            Command::new(env!("CARGO"))
                .current_dir(&dir)
                .args(["build", "--locked"]),
            180,
        );
        assert!(out.status.success(), "{out:?}");
        dir.join(env::var_os("CARGO_TARGET_DIR").unwrap_or_else(|| "target".into()))
            .join("debug/mlxl3-package")
    })
}

fn config() -> toml::Value {
    toml::from_str(&fs::read_to_string(root().join("Cargo.toml")).unwrap()).unwrap()
}

#[test]
fn default_engine_is_mlx() {
    assert_eq!(json!(config()["features"]["default"]), json!(["mlx"]));
}

fn build(dir: &Path, backend: &str, missing: Option<&str>, success: bool) -> Run {
    for path in [
        "scripts/build-engine.sh",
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
    let tools = dir.join("tools");
    for sub in [
        "tools",
        "target/release",
        "reference/lib",
        "build/rust-runtime",
    ] {
        fs::create_dir_all(dir.join(sub)).unwrap();
    }
    fs::write(dir.join("target/release/mlxl3-rs"), "fixture engine").unwrap();
    fs::write(dir.join("build/rust-runtime/mlxl3"), "previous runtime").unwrap();
    for name in MLX {
        if Some(name) != missing {
            fs::write(dir.join("reference/lib").join(name), name).unwrap();
        }
    }
    for (name, body) in [
        ("cargo", r#"exec "$MLXL3_FIXTURE" cargo "$@""#),
        ("uname", "echo arm64"),
        ("codesign", r#"echo "codesign $*" >> tools.log"#),
        ("lipo", r#"echo "lipo $*" >> tools.log"#),
    ] {
        let path = tools.join(name);
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
    }
    let mut cmd = Command::new("zsh");
    cmd.current_dir(dir)
        .arg("scripts/build-engine.sh")
        .env("MLXL3_FIXTURE", env!("CARGO_BIN_EXE_fixture"))
        .env("PATH", format!("{}:/usr/bin:/bin", tools.display()))
        .env("MLXL3_ENGINE_RELEASE_TAG", "")
        .env("MLXL3_ENGINE_BACKEND", backend)
        .env("MLXL3_MLX_ROOT", dir.join("reference"))
        .env("MLXL3_CARGO", tools.join("cargo"))
        .env("CARGO_TARGET_DIR", dir.join("target"));
    if success {
        cmd.env("FIXTURE_PACKAGER", packager());
    }
    run(&mut cmd, 20)
}

#[test]
fn refusal_preserves_runtime() {
    let rejected = [
        ("metal", "désactiv"),
        ("hybrid", "désactiv"),
        ("unknown", "MLXL3_ENGINE_BACKEND"),
    ];
    for (backend, missing, reason) in rejected
        .map(|(b, m)| (b, None, m))
        .into_iter()
        .chain(MLX.map(|f| ("mlx", Some(f), "MLX natif introuvable")))
    {
        let tmp = tempdir().unwrap();
        let dir = tmp.path().canonicalize().unwrap();
        let out = build(&dir, backend, missing, false);
        assert!(
            out.status.code() == Some(2) && out.stderr.contains(reason),
            "{out:?}"
        );
        assert!(!dir.join("cargo.json").exists() && !dir.join("dist").exists());
        assert_eq!(
            fs::read(dir.join("build/rust-runtime/mlxl3")).unwrap(),
            b"previous runtime"
        );
    }
}

#[test]
fn signed_bundle() {
    for backend in ["", "mlx"] {
        let tmp = tempdir().unwrap();
        let dir = tmp.path().canonicalize().unwrap();
        let out = build(&dir, backend, None, true);
        assert!(out.status.success(), "{out:?}");
        let args = report(&dir.join("cargo.json"));
        let args = args.as_array().unwrap();
        assert!(args.contains(&json!("--no-default-features")));
        for (key, value) in [("--features", "mlx,chat"), ("--bin", "mlxl3-rs")] {
            assert_eq!(args[args.iter().position(|v| v == key).unwrap() + 1], value);
        }
        let runtime = dir.join("build/rust-runtime");
        let manifest = report(&runtime.join("engine.json"));
        let config = config();
        let version = config["package"]["version"].as_str().unwrap();
        assert_eq!(manifest["version"], version);
        assert!(
            dir.join(format!("dist/MLXL3-Engine-v{version}-arm64.tar.gz"))
                .is_file()
        );
        assert!(manifest["schema"] == 1 && manifest.get("backend").is_none());
        let log = fs::read_to_string(dir.join("tools.log")).unwrap();
        let mut files = json!({});
        for name in ["mlxl3"].into_iter().chain(MLX) {
            let content = if name == "mlxl3" {
                "fixture engine"
            } else {
                name
            };
            files[name] =
                json!({"size":content.len(),"sha256":format!("{:x}",Sha256::digest(content))});
            if name != "mlx.metallib" {
                let path = runtime.join(name);
                for call in [
                    format!("codesign --force --sign - {}", path.display()),
                    format!("lipo {} -verify_arch arm64", path.display()),
                ] {
                    assert!(log.lines().any(|line| line == call), "{call} {log}");
                }
            }
        }
        assert_eq!(manifest["files"], files);
    }
}

fn snapshot(path: &str, files: &[&str]) -> Value {
    let stream = flate2::read::GzDecoder::new(fs::File::open(path).unwrap());
    let mut archive = tar::Archive::new(stream);
    let mut entries = archive.entries().unwrap();
    let mut manifest = Value::Null;
    for name in ["engine.json"].iter().chain(files) {
        let mut entry = entries.next().unwrap().unwrap();
        assert_eq!(entry.path().unwrap(), Path::new(name));
        if *name == "engine.json" {
            manifest = serde_json::from_reader(entry).unwrap();
        } else {
            let mut data = vec![];
            entry.read_to_end(&mut data).unwrap();
            assert_eq!(data, name.as_bytes());
        }
    }
    assert!(entries.next().is_none() && manifest.is_object());
    manifest
}

#[test]
fn packaging_matches_reference() {
    for backend in ["mlx", "metal"] {
        let tmp = tempdir().unwrap();
        let dir = tmp.path();
        let runtime = dir.join("runtime");
        fs::create_dir(&runtime).unwrap();
        let mut files = vec!["mlxl3"];
        if backend == "mlx" {
            files.extend(MLX);
        }
        for name in &files {
            fs::write(runtime.join(name), name).unwrap();
        }
        let launch = |cmd: &mut Command| {
            let out = run(cmd.current_dir(root()).env("MLXL3_MACOS_SDK", dir), 15);
            assert!(out.status.success(), "{out:?}");
            out.stdout.trim().to_owned()
        };
        let archive = |cmd: &mut Command| {
            let path = launch(cmd.arg(&runtime).arg(dir).args([
                "--backend",
                backend,
                "--version",
                "1.4.0",
                "--release-tag",
                "engine-v1.4.0-beta.3",
            ]));
            snapshot(&path, &files)
        };
        let expected = archive(python().arg("scripts/package_engine.py"));
        launch(
            python()
                .arg("scripts/build_manifest.py")
                .arg(dir.join("reference.json")),
        );
        fs::remove_file(runtime.join("engine.json")).unwrap();
        assert_eq!(archive(Command::new(packager()).arg("engine")), expected);
        launch(
            Command::new(packager())
                .arg("desktop")
                .arg(dir.join("rust.json")),
        );
        assert_eq!(
            report(&dir.join("rust.json")),
            report(&dir.join("reference.json"))
        );
    }
}

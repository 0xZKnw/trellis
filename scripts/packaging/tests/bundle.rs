use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{fs, io::Read, path::Path, process::Command};

fn tool() -> Command {
    Command::new(env!("CARGO_BIN_EXE_mlxl3-package"))
}

#[test]
fn helper_evidence_must_match() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let check = || {
        tool()
            .arg("check-runtime")
            .arg(dir)
            .arg("--hybrid")
            .output()
            .unwrap()
            .status
            .success()
    };
    let write = |backend: &str, commit: &str| {
        let data = serde_json::json!({"backend":backend, "mlx_enabled":backend=="mlx",
            "chat_enabled":true,"architecture":"aarch64","version":"2.1.0","commit":commit});
        fs::write(
            dir.join(format!("{backend}-runtime.json")),
            data.to_string(),
        )
        .unwrap();
    };
    for (backend, lib) in [("metal", "Metal.framework"), ("mlx", "libmlx.dylib")] {
        write(backend, "a");
        for kind in ["dependencies", "dyld"] {
            fs::write(dir.join(format!("{backend}-{kind}.txt")), lib).unwrap();
        }
    }
    assert!(check());
    write("metal", "b");
    assert!(!check());
    write("metal", "a");
    for bad in ["", "libmlx.dylib", "libjaccl.dylib", "mlx.metallib"] {
        fs::write(dir.join("metal-dyld.txt"), bad).unwrap();
        assert!(!check());
    }
}

#[test]
fn converter_identity_requires_a_working_runtime() {
    let dir = tempfile::tempdir().unwrap();
    let converter = dir.path().join("mlxl3-convert");
    let runtime = dir.path().join("runtime.json");
    let dest = dir.path().join("build-info.json");
    fs::write(&converter, "converter").unwrap();
    let run = || {
        tool()
            .arg("quantizer")
            .arg(&converter)
            .arg(&runtime)
            .output()
            .unwrap()
            .status
            .success()
    };
    fs::write(&runtime, "{}").unwrap();
    assert!(!run());
    assert!(!dest.exists());
    fs::write(&runtime, r#"{"mlx_enabled":true,"chat_enabled":true}"#).unwrap();
    assert!(run());
    let record: Value = serde_json::from_slice(&fs::read(dest).unwrap()).unwrap();
    assert_eq!(
        record["converter"]["sha256"],
        format!("{:x}", Sha256::digest("converter"))
    );
    assert_eq!(record["files"].as_object().unwrap().len(), 4);
}

fn engine(dir: &Path, version: &str, tag: &str) -> bool {
    tool()
        .arg("engine")
        .arg(dir.join("runtime"))
        .arg(dir)
        .args(["--version", version, "--release-tag", tag])
        .output()
        .unwrap()
        .status
        .success()
}

#[test]
fn reproducible_publication_and_bundle_check() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let runtime = root.join("runtime");
    fs::create_dir(&runtime).unwrap();
    let names = [
        "engine.json",
        "mlxl3",
        "libmlx.dylib",
        "libjaccl.dylib",
        "mlx.metallib",
    ];
    for name in &names[1..] {
        fs::write(runtime.join(name), name).unwrap()
    }
    let publish = || engine(root, "2.0.2", "engine-v2.0.2-beta.1");
    assert!(publish());
    let path = root.join("MLXL3-Engine-v2.0.2-beta.1-arm64.tar.gz");
    let bytes = fs::read(&path).unwrap();
    assert!(publish());
    assert_eq!(fs::read(&path).unwrap(), bytes);
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(&bytes[..]));
    let mut seen = Vec::new();
    for entry in tar.entries().unwrap() {
        let mut entry = entry.unwrap();
        let name = entry.path().unwrap().to_str().unwrap().to_owned();
        assert!(entry.header().as_ustar().is_some());
        assert_eq!(entry.header().mtime().unwrap(), 0);
        assert_eq!(
            entry.header().mode().unwrap(),
            if matches!(name.as_str(), "engine.json" | "mlx.metallib") {
                0o644
            } else {
                0o755
            }
        );
        let mut body = Vec::new();
        entry.read_to_end(&mut body).unwrap();
        assert_eq!(body, fs::read(runtime.join(&name)).unwrap());
        seen.push(name);
    }
    assert_eq!(seen, names);
    let dest = root.join("build-info.json");
    let desktop = || {
        tool()
            .env("MLXL3_MACOS_SDK", root)
            .arg("desktop")
            .arg(&dest)
            .output()
            .unwrap()
            .status
            .success()
    };
    fs::write(root.join("SDKSettings.json"), r#"{"Version":"27.1"}"#).unwrap();
    assert!(desktop());
    let info: Value = serde_json::from_slice(&fs::read(&dest).unwrap()).unwrap();
    assert_eq!(info["swift_sdk_version"], "27.1");
    assert_eq!(info["engine"]["release_tag"], "engine-v2.0.2-beta.1");
    assert!(info["engine"].get("lfm3_blood_sha256").is_none());
    fs::write(root.join("lfm3_blood"), "blood sidecar").unwrap();
    assert!(desktop());
    let updated: Value = serde_json::from_slice(&fs::read(&dest).unwrap()).unwrap();
    assert_eq!(
        updated["engine"]["lfm3_blood_sha256"],
        format!("{:x}", Sha256::digest("blood sidecar"))
    );
    assert_eq!(
        info["engine"]["sha256"],
        format!("{:x}", Sha256::digest("mlxl3"))
    );
    fs::write(runtime.join("mlxl3"), "other").unwrap();
    assert!(!desktop());
    fs::remove_file(runtime.join("mlxl3")).unwrap();
    assert!(!publish());
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("libmlx.dylib", runtime.join("mlxl3")).unwrap();
        assert!(!publish());
    }
    assert_eq!(fs::read(path).unwrap(), bytes);
}

#[test]
fn invalid_identities_never_publish() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    fs::create_dir(dir.join("runtime")).unwrap();
    for name in ["mlxl3", "libmlx.dylib", "libjaccl.dylib", "mlx.metallib"] {
        fs::write(dir.join("runtime").join(name), "test").unwrap();
    }
    for version in [
        "1.0",
        "1.0.01",
        "1.0.+1",
        "9223372036854775808.0.0",
        "1.0.0/../x",
    ] {
        assert!(!engine(dir, version, &format!("engine-v{version}")));
    }
    for tag in [
        "engine-v1.2.3",
        "engine-v1.0.0-beta.0",
        "engine-v1.0.0-beta.01",
        "engine-v1.0.0-beta.9223372036854775808",
    ] {
        assert!(!engine(dir, "1.0.0", tag));
    }
    assert_eq!(dir.read_dir().unwrap().count(), 1);
}

use super::*;
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, os::unix::fs::symlink};

fn snapshot(dir: &Path) -> BTreeMap<std::ffi::OsString, Vec<u8>> {
    fs::read_dir(dir)
        .unwrap()
        .map(|p| {
            let p = p.unwrap();
            (p.file_name(), fs::read(p.path()).unwrap())
        })
        .collect()
}

#[test]
fn installed_runtime() {
    let bad = json!([
        null,
        true,
        3,
        "",
        "1.2",
        "../2.0.2",
        "1.2.3/..",
        "2.0.2-beta"
    ]);
    let args: Vec<_> = bad.as_array().unwrap().iter().map(|v| json!([v])).collect();
    for r in calls("scripts/copy-test-runtime.py", "version", &args) {
        assert_eq!(r["error"], "ValueError");
    }
    for case in [
        "pointer",
        "keyed",
        "Trellis Desktop",
        "MLXL3 Desktop",
        "disabled",
        "hash",
        "size",
        "symlink",
        "executable",
        "schema",
        "bridge_protocol",
        "architecture",
        "minimum_app_version",
        "version",
        "extra",
    ] {
        let tmp = tempdir().unwrap();
        let home = tmp.path();
        let engines = home.join("Library/Application Support/io.mlxl3.desktop/Engines");
        let source = match case {
            "Trellis Desktop" | "MLXL3 Desktop" => home.join(format!(
                "Applications/{case}.app/Contents/Resources/runtime"
            )),
            "keyed" => engines.join(format!("engine-v2.0.2-{}", "a".repeat(64))),
            _ => engines.join("v2.0.2"),
        };
        fs::create_dir_all(&source).unwrap();
        if source.starts_with(&engines) {
            let mut active = json!({"version":"2.0.2"});
            if case == "keyed" {
                active["archiveSHA256"] = json!("a".repeat(64));
            }
            fs::write(engines.join("current.json"), active.to_string()).unwrap();
        }
        let bundle = home.join("Preview.app");
        let contents = bundle.join("Contents");
        fs::create_dir_all(&contents).unwrap();
        fs::write(contents.join("Info.plist"),"<plist><dict><key>CFBundleShortVersionString</key><string>1.4.2</string></dict></plist>").unwrap();
        let mut m = json!({"version":"2.0.2","schema":1,"bridge_protocol":1,"architecture":"arm64","minimum_app_version":"1.4.0","files":{}});
        for name in ["mlxl3", "libmlx.dylib", "libjaccl.dylib", "mlx.metallib"] {
            let data = format!("fixture-{name}");
            let file = source.join(name);
            fs::write(&file, &data).unwrap();
            fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
            m["files"][name] =
                json!({"size":data.len(),"sha256":format!("{:x}",Sha256::digest(data))});
        }
        fs::write(source.join("NOTICE.txt"), "Preserve notices").unwrap();
        let exe = source.join("mlxl3");
        match case {
            "disabled" => fs::write(source.join("disabled"), "").unwrap(),
            "hash" => fs::write(
                source.join("libmlx.dylib"),
                "X".repeat("fixture-libmlx.dylib".len()),
            )
            .unwrap(),
            "size" => m["files"]["mlxl3"]["size"] = json!(-1),
            "symlink" => {
                fs::remove_file(&exe).unwrap();
                symlink(source.join("libmlx.dylib"), &exe).unwrap();
            }
            "executable" => fs::set_permissions(&exe, fs::Permissions::from_mode(0o600)).unwrap(),
            "schema" | "bridge_protocol" => m[case] = json!(2),
            "architecture" => m[case] = json!("x86_64"),
            "minimum_app_version" => m[case] = json!("99.0.0"),
            "version" => m[case] = json!("2.0.1"),
            "extra" => m["files"]["unexpected"] = json!({"size":1,"sha256":"0".repeat(64)}),
            _ => (),
        }
        fs::write(source.join("engine.json"), m.to_string()).unwrap();
        let before = snapshot(&source);
        let copy = || {
            run(
                python()
                    .env("HOME", home)
                    .arg("scripts/copy-test-runtime.py")
                    .arg(&bundle),
                10,
            )
        };
        let dest = contents.join("Resources/runtime");
        let out = copy();
        if matches!(
            case,
            "pointer" | "keyed" | "Trellis Desktop" | "MLXL3 Desktop"
        ) {
            assert!(out.status.success(), "{case} {out:?}");
            assert_eq!(snapshot(&dest), before);
            assert_ne!(
                fs::metadata(dest.join("mlxl3"))
                    .unwrap()
                    .permissions()
                    .mode()
                    & 0o111,
                0
            );
            let repeat = copy();
            assert!(!repeat.status.success() && repeat.stderr.contains("FileExistsError:"));
            assert_eq!(snapshot(&dest), before);
        } else {
            assert!(
                !out.status.success() && out.stderr.contains("ValueError:") && !dest.exists(),
                "{case} {out:?}"
            );
        }
        assert_eq!(snapshot(&source), before);
    }
}

#[test]
fn swift_toolchain() {
    let package = fs::read_to_string(root().join("apps/MLXL3Studio/Package.swift")).unwrap();
    let major = &regex::Regex::new(r"\.macOS\(\.v(\d+)\)")
        .unwrap()
        .captures(&package)
        .unwrap()[1];
    let target = format!("-target|arm64-apple-macos{major}.0");
    assert_eq!(major, "26");
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    let xcode = dir.join("Xcode.app/Contents/Developer");
    let log = dir.join("xcrun.log");
    for (name, body) in [
        ("xcode-select", r#"printf '%s\n' "$SELECTED""#),
        (
            "xcrun",
            r#"echo "$*" >> "$LOG"
dir="${DEVELOPER_DIR:-$SELECTED}"
case "$*" in
  "--sdk macosx --show-sdk-path") printf '%s/SDKs/MacOSX.sdk\n' "$dir" ;;
  "--sdk macosx --show-sdk-version")
    if [ "$dir" = "$MLXL3_XCODE_DEVELOPER_DIR" ]; then echo "$VERSION"; else echo 27.0; fi ;;
  *) exit 64 ;;
esac"#,
        ),
    ] {
        let p = dir.join(name);
        fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(p, fs::Permissions::from_mode(0o700)).unwrap();
    }
    let script = r#"set -euo pipefail
source scripts/desktop-swift-toolchain.sh
print -r -- "${DEVELOPER_DIR:-unset}"
print -r -- "$MLXL3_DESKTOP_SDK"
print -r -- "${(j:|:)mlxl3_swift_build_args}"
print -r -- "${(j:|:)mlxl3_swiftc_args}""#;
    let clt = "/Library/Developer/CommandLineTools";
    let x = xcode.to_str().unwrap();
    let flags = "-Xswiftc|-Xclang-linker|-Xswiftc|-isysroot|-Xswiftc|-Xclang-linker|-Xswiftc";
    let alt = "/Other.app/Contents/Developer";
    let sdk_override = format!("{clt}/SDKs/MacOSX26.5.sdk");
    for mode in [
        "no_xcode",
        "auto",
        "developer",
        "selected",
        "override",
        "27",
        "27.0",
        "28.1",
        "100.0",
        "26.5",
        "9.0",
        "",
        "beta",
        ".27",
    ] {
        if mode == "auto" {
            fs::create_dir_all(&xcode).unwrap();
        }
        fs::write(&log, "").unwrap();
        let mut cmd = Command::new("zsh");
        cmd.current_dir(root())
            .args(["-f", "-c", script])
            .env_clear()
            .env("PATH", format!("{}:/usr/bin:/bin", dir.display()))
            .env("LOG", &log)
            .env("MLXL3_XCODE_DEVELOPER_DIR", x)
            .env("SELECTED", if mode == "selected" { x } else { clt })
            .env(
                "VERSION",
                match mode {
                    "auto" | "selected" => "27.2",
                    "override" => "26.5",
                    v => v,
                },
            );
        if mode == "developer" {
            cmd.env("DEVELOPER_DIR", alt);
        }
        if mode == "override" {
            cmd.env("MLXL3_MACOS_SDK", &sdk_override);
        }
        let out = run(&mut cmd, 20);
        if matches!(mode, "26.5" | "9.0" | "" | "beta" | ".27") {
            assert!(
                !out.status.success()
                    && out.stdout.is_empty()
                    && out.stderr.contains("SDK macOS 27")
                    && out.stderr.contains("MLXL3_MACOS_SDK"),
                "{mode} {out:?}"
            );
            continue;
        }
        assert!(out.status.success(), "{mode} {out:?}");
        if mode == "override" {
            let sdk = &sdk_override;
            assert_eq!(
                out.stdout,
                format!(
                    "unset\n{sdk}\n--build-system|native|--sdk|{sdk}|{flags}|{sdk}\n{target}|-sdk|{sdk}\n"
                )
            );
            assert_eq!(fs::read(&log).unwrap().len(), 0);
        } else {
            let (developer, base) = match mode {
                "no_xcode" => ("unset", clt),
                "developer" => (alt, alt),
                "selected" => ("unset", x),
                _ => (x, x),
            };
            let sdk = format!("{base}/SDKs/MacOSX.sdk");
            assert_eq!(
                out.stdout,
                format!("{developer}\n{sdk}\n{flags}|{sdk}\n{target}\n")
            );
        }
    }
}

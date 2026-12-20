use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rustc-check-cfg=cfg(mlxl3_hybrid_payload)");
    let helpers = ["MLXL3_MLX_HELPER", "MLXL3_METAL_HELPER"];
    for name in helpers {
        println!("cargo:rerun-if-env-changed={name}");
    }
    if env::var_os("CARGO_FEATURE_HYBRID_DISPATCH").is_some() {
        let supplied = helpers.map(|name| env::var_os(name).is_some());
        assert_eq!(supplied[0], supplied[1], "both hybrid helpers are required");
        if supplied[0] {
            for name in helpers {
                let path = PathBuf::from(env::var_os(name).unwrap())
                    .canonicalize()
                    .expect("missing hybrid helper");
                let size = path.metadata().expect("cannot inspect hybrid helper").len();
                assert!(size > 0 && size <= 256 * 1024 * 1024, "invalid helper size");
                let output = Command::new("/usr/bin/shasum")
                    .args(["-a", "256"])
                    .arg(&path)
                    .output()
                    .expect("cannot hash hybrid helper");
                assert!(output.status.success(), "cannot hash hybrid helper");
                let digest = String::from_utf8(output.stdout).expect("invalid digest output");
                let digest = digest.split_whitespace().next().expect("missing digest");
                assert!(
                    digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit()),
                    "invalid helper hash"
                );
                println!("cargo:rerun-if-changed={}", path.display());
                println!("cargo:rustc-env={name}={}", path.display());
                println!("cargo:rustc-env={name}_SHA256={digest}");
            }
            println!("cargo:rustc-cfg=mlxl3_hybrid_payload");
        }
    }
    // Resolve Git paths too: .git can be a file in a worktree, and HEAD itself
    // does not change when a commit advances the current branch.
    let reference = Command::new("git")
        .args(["symbolic-ref", "-q", "HEAD"])
        .output()
        .ok();
    let reference = reference
        .as_ref()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned());
    for path in [
        Some("HEAD"),
        Some("index"),
        Some("packed-refs"),
        reference.as_deref(),
    ]
    .into_iter()
    .flatten()
    {
        if let Ok(output) = Command::new("git")
            .args(["rev-parse", "--git-path", path])
            .output()
            && output.status.success()
        {
            println!(
                "cargo:rerun-if-changed={}",
                String::from_utf8_lossy(&output.stdout).trim()
            );
        }
    }
    println!("cargo:rerun-if-changed=native");
    println!("cargo:rerun-if-changed=Cargo.toml");
    println!("cargo:rerun-if-changed=Cargo.lock");
    let revision = Command::new("git")
        .args([
            "describe",
            "--always",
            "--dirty",
            "--abbrev=12",
            "--match",
            "",
        ])
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_owned())
        .filter(|revision| !revision.is_empty())
        .unwrap_or_else(|| "unknown".to_owned());
    println!("cargo:rustc-env=MLXL3_BUILD_REVISION={revision}");
    println!(
        "cargo:rustc-env=MLXL3_BUILD_PROFILE={}",
        env::var("PROFILE").unwrap_or_else(|_| "unknown".to_owned())
    );
    println!("cargo:rerun-if-env-changed=MLXL3_MLX_ROOT");
    if let Some(archives) = env::var_os("DEP_MLXL3_BRIDGE_ARCHIVES") {
        println!(
            "cargo:rustc-link-search=native={}",
            PathBuf::from(archives).display()
        );
    }
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos")
        && env::var_os("CARGO_FEATURE_DIRECT_METAL").is_some()
    {
        println!("cargo:rustc-link-lib=static=mlxl3_process_stats");
    }
    if env::var_os("CARGO_FEATURE_MLX").is_none() {
        return;
    }
    assert_eq!(
        env::var("CARGO_CFG_TARGET_OS").unwrap(),
        "macos",
        "feature mlx requires macOS"
    );
    assert_eq!(
        env::var("CARGO_CFG_TARGET_ARCH").unwrap(),
        "aarch64",
        "feature mlx requires Apple Silicon"
    );
    let root = PathBuf::from(
        env::var_os("MLXL3_MLX_ROOT")
            .expect("set MLXL3_MLX_ROOT to the installed MLX 0.32.2 package directory"),
    )
    .canonicalize()
    .expect("MLXL3_MLX_ROOT does not exist");
    for file in [
        "include/mlx/version.h",
        "include/mlx/fast.h",
        "lib/libmlx.dylib",
        "lib/libjaccl.dylib",
        "lib/mlx.metallib",
    ] {
        assert!(
            root.join(file).is_file(),
            "missing MLX component: {}",
            root.join(file).display()
        );
        println!("cargo:rerun-if-changed={}", root.join(file).display());
    }
    let version_header = std::fs::read_to_string(root.join("include/mlx/version.h"))
        .expect("cannot read MLX version header");
    let part = |name: &str| {
        version_header
            .lines()
            .find_map(|line| line.strip_prefix(&format!("#define {name} ")))
            .map(str::trim)
            .expect("missing MLX version macro")
            .to_owned()
    };
    println!(
        "cargo:rustc-env=MLXL3_MLX_VERSION={}.{}.{}",
        part("MLX_VERSION_MAJOR"),
        part("MLX_VERSION_MINOR"),
        part("MLX_VERSION_PATCH")
    );
    println!(
        "cargo:rustc-link-search=native={}",
        root.join("lib").display()
    );
    println!("cargo:rustc-link-lib=static=mlxl3_mlx_bridge");
    println!("cargo:rustc-link-lib=dylib=mlx");
    println!("cargo:rustc-link-lib=dylib=c++");
    println!("cargo:rustc-link-lib=framework=Metal");
    println!("cargo:rustc-link-lib=framework=Foundation");
    println!("cargo:rustc-link-arg=-Wl,-rpath,@executable_path");
    println!(
        "cargo:rustc-link-arg=-Wl,-rpath,{}",
        root.join("lib").display()
    );
    println!("cargo:rustc-env=MLXL3_MLX_BUILD_ROOT={}", root.display());
}

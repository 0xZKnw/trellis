use std::{env, path::PathBuf, process::Command};

fn run(command: &mut Command) {
    let status = command.status().expect("could not run native compiler");
    assert!(status.success(), "native compiler failed: {command:?}");
}

fn main() {
    // Keep this fingerprint independent of Rust source edits and Git state.
    // Watch the entire FFI tree, including transitive headers and nano sources.
    println!("cargo:rerun-if-changed=../ffi");
    for key in [
        "MLXL3_MLX_ROOT",
        "SDKROOT",
        "DEVELOPER_DIR",
        "MACOSX_DEPLOYMENT_TARGET",
        "CPATH",
        "CPLUS_INCLUDE_PATH",
    ] {
        println!("cargo:rerun-if-env-changed={key}");
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    println!("cargo::metadata=archives={}", out.display());
    let mac = env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos");
    let arm = env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("aarch64");
    if mac && env::var_os("CARGO_FEATURE_DIRECT_METAL").is_some() {
        let object = out.join("process_stats.o");
        run(Command::new("/usr/bin/clang++")
            .args([
                "-std=c++17",
                "-arch",
                if arm { "arm64" } else { "x86_64" },
                "-O2",
                "-c",
                "../ffi/process_stats.cpp",
                "-o",
            ])
            .arg(&object));
        run(Command::new("/usr/bin/ar")
            .arg("crs")
            .arg(out.join("libmlxl3_process_stats.a"))
            .arg(&object));
    }
    if env::var_os("CARGO_FEATURE_MLX").is_none() {
        return;
    }
    assert!(mac && arm, "feature mlx requires Apple Silicon macOS");
    let mut root = PathBuf::from(
        env::var_os("MLXL3_MLX_ROOT")
            .expect("set MLXL3_MLX_ROOT to the installed MLX 0.32.2 package directory"),
    );
    if root.is_relative() {
        // The engine resolves MLXL3_MLX_ROOT relative to its own manifest.
        root = PathBuf::from("../..").join(root);
    }
    let root = root.canonicalize().expect("MLXL3_MLX_ROOT does not exist");
    let include = root.join("include");
    println!("cargo:rerun-if-changed={}", include.display());
    let object = out.join("mlx_bridge.o");
    run(Command::new("/usr/bin/clang++")
        .args([
            "-std=c++20",
            "-O2",
            "-fPIC",
            "-fvisibility=hidden",
            "-c",
            "../ffi/mlx_bridge.cpp",
            "-o",
        ])
        .arg(&object)
        .arg("-I")
        .arg(&include)
        .arg("-I")
        .arg(include.join("metal_cpp")));
    let mut ar = Command::new("/usr/bin/ar");
    ar.arg("crs")
        .arg(out.join("libmlxl3_mlx_bridge.a"))
        .arg(&object);
    if env::var_os("CARGO_FEATURE_CHAT").is_some() {
        let nano = out.join("nano.o");
        run(Command::new("/usr/bin/clang++")
            .args([
                "-std=c++17",
                "-O3",
                "-fobjc-arc",
                "-fblocks",
                "-c",
                "../ffi/nano/dispatch.mm",
                "-o",
            ])
            .arg(&nano));
        ar.arg(nano);
    }
    run(&mut ar);
}

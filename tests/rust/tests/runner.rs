use super::*;

// Exercise the real entry point without recursively starting either suite.
#[test]
fn both_suites_are_required() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    fs::create_dir(dir.join("scripts")).unwrap();
    fs::create_dir_all(dir.join("tests/local")).unwrap();
    fs::copy(
        root().join("scripts/check-e2e.sh"),
        dir.join("scripts/check-e2e.sh"),
    )
    .unwrap();
    let extra = dir.join("tests/local/test_more.py");
    for (name, body) in [
        (
            "cargo",
            r#"echo "$* $RUST_TEST_THREADS" > "$LOG/cargo.args"
exit "$RUST_EXIT""#,
        ),
        (
            "python",
            r#"if [ "$1" = -c ]; then
    echo "$OPTIONAL"
elif [ "$2" = pytest ]; then
    echo "$*" > "$LOG/pytest.args"
    exit "$PY_EXIT"
fi
exit 0"#,
        ),
    ] {
        let path = dir.join(name);
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
    }
    for (jobs, rust, py, expected, with_python) in [
        ("auto", 0, 5, 0, false),
        ("0", 9, 5, 9, false),
        ("auto", 0, 0, 0, true),
        ("2", 9, 0, 9, true),
        ("2", 0, 5, 5, true),
        ("2", 0, 7, 7, true),
        ("2", 9, 7, 9, true),
        ("0", 0, 0, 0, true),
    ] {
        if with_python {
            fs::write(&extra, "def test_extra(): pass\n").unwrap();
        }
        let log = dir.join(format!("{jobs}-{rust}-{py}"));
        fs::create_dir(&log).unwrap();
        let mut cmd = Command::new("zsh");
        let optional = match jobs {
            "auto" => "transformers",
            "2" => "torch",
            _ => "",
        };
        if jobs == "auto" {
            cmd.env("MLXL3_TEST_MLX_ENGINE", "example");
        } else {
            cmd.env_remove("MLXL3_TEST_MLX_ENGINE");
        }
        let out = run(
            cmd.current_dir(dir)
                .args([
                    "scripts/check-e2e.sh",
                    if jobs == "0" {
                        "--pytest-only"
                    } else {
                        "--regression-only"
                    },
                ])
                .env("PATH", format!("{}:/usr/bin:/bin", dir.display()))
                .env("MLXL3_TEST_PYTHON", dir.join("python"))
                .env_remove("MLXL3_FLASH_ENGINE")
                .env_remove("MLXL3_FLASH_MODEL")
                .env("LOG", &log)
                .env("MLXL3_PYTEST_JOBS", jobs)
                .env("RUST_EXIT", rust.to_string())
                .env("PY_EXIT", py.to_string())
                .env("OPTIONAL", optional),
            10,
        );
        assert_eq!(out.status.code(), Some(expected), "{out:?}");
        assert_eq!(out.stdout.contains("suites passed"), expected == 0);
        let args = fs::read_to_string(log.join("cargo.args")).unwrap();
        assert!(
            args.contains("test --locked --manifest-path tests/rust/Cargo.toml --test regression")
        );
        if jobs == "0" {
            assert!(args.trim().ends_with(" 1"));
            assert!(
                !args.contains("--features torch") && !args.contains("--features transformers")
            );
        } else {
            assert!(args.contains(&format!("--features {optional}")));
        }
        assert_eq!(args.contains("--features metallib"), jobs == "auto");
        assert!(!args.contains("--features ling"));
        assert!(!args.contains("--include-ignored"));
        if !with_python {
            assert!(!log.join("pytest.args").exists());
            continue;
        }
        let args = fs::read_to_string(log.join("pytest.args")).unwrap();
        assert!(args.contains(&format!("-m pytest -q -n {jobs} --maxschedchunk=1")));
    }
}

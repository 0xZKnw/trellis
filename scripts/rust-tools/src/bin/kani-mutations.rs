use std::{env, fs, io, path::PathBuf, process::Command};

struct Probe(PathBuf);

impl Drop for Probe {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.0) {
            eprintln!("cannot remove {:?}: {error}", self.0);
        }
    }
}

fn verify(source: &str, harness: &str, fault: Option<&str>) -> io::Result<()> {
    let dir = env::temp_dir().join(format!("mlxl3-kani-{}", std::process::id()));
    fs::create_dir(&dir)?;
    let probe = Probe(dir);
    fs::write(
        probe.0.join("Cargo.toml"),
        "[package]\nname=\"probe\"\nversion=\"0.0.0\"\nedition=\"2024\"\n[lib]\npath=\"contract.rs\"\n[workspace]\n",
    )?;
    fs::write(probe.0.join("contract.rs"), source)?;
    let log = probe.0.join("proof.log");
    let stream = fs::File::create(&log)?;
    // timeout owns the verifier process group, including the compiler and CBMC.
    let status = Command::new("timeout")
        .args([
            "-k",
            "5",
            "120",
            "cargo",
            "kani",
            "--lib",
            "--harness",
            harness,
        ])
        .current_dir(&probe.0)
        .env_remove("CARGO_TARGET_DIR")
        .stdout(stream.try_clone()?)
        .stderr(stream)
        .status()?;
    let output = fs::read_to_string(log)?;
    if !mlxl3_checks::proof_verified(status.code(), &output, harness, fault) {
        return Err(io::Error::other(format!(
            "{harness}: unexpected Kani result {status}\n{output}"
        )));
    }
    Ok(())
}

fn main() -> io::Result<()> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../native/src");
    for (module, harness, original, mutant, assertion) in [
        (
            "memory_policy",
            "verification::cache_budget_never_accepts_an_overflow_or_excess",
            "|bytes| bytes <= budget",
            "|bytes| bytes < budget",
            "fits == total <= budget as u128",
        ),
        (
            "live_cache",
            "flash_agent_cache_requires_route_request_and_every_safety_gate",
            "reuse && has_tools && agent_request",
            "reuse && agent_request",
            "eligible == gates == [true; 6]",
        ),
        (
            "flash_expert_scratch",
            "native_routed_scratch_prefix_capacities_use_wide_arithmetic",
            "u64::from(partials) * 4",
            "u64::from(partials) * 2",
            "fits(extents, capacities) == expected",
        ),
        (
            "contracts/mia_expert",
            "mia_prefill_expert_admission",
            "rates == [2, 2]",
            "rates == [2, 3]",
            "selected == compatible",
        ),
    ] {
        let source = fs::read_to_string(root.join(format!("{module}.rs")))?;
        if source.matches(original).count() != 1 {
            return Err(io::Error::other(format!(
                "{module}: missing or ambiguous mutation site"
            )));
        }
        verify(&source, harness, None)?;
        verify(&source.replace(original, mutant), harness, Some(assertion))?;
        println!("{harness}: original verified, mutation detected");
    }
    Ok(())
}

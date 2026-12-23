use clap::{Parser, ValueEnum};
use flate2::{Compression, write::GzEncoder};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::Command,
};
use tempfile::NamedTempFile;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const FILES: &[&str] = &["mlxl3", "libmlx.dylib", "libjaccl.dylib", "mlx.metallib"];
const MAX: u64 = 256 << 20;

#[derive(Clone, Copy, PartialEq, ValueEnum)]
enum Backend {
    Mlx,
    Metal,
}

#[derive(Parser)]
enum Tool {
    Engine {
        runtime: PathBuf,
        output: PathBuf,
        #[arg(long)]
        version: Option<String>,
        #[arg(long, default_value = "mlx")]
        backend: Backend,
        #[arg(long)]
        release_tag: Option<String>,
    },
    Desktop {
        destination: PathBuf,
    },
    Quantizer {
        converter: PathBuf,
        runtime_info: PathBuf,
    },
    CheckReply {
        reply: String,
    },
    CheckRuntime {
        directory: PathBuf,
        #[arg(long)]
        hybrid: bool,
    },
}

fn component(s: &str) -> Result<u64> {
    let n = s.parse::<u64>()?;
    if n > i64::MAX as u64 || n.to_string() != s {
        return Err("invalid version component".into());
    }
    Ok(n)
}

fn minimum(major: u64, minor: u64, metal: bool) -> &'static str {
    if metal {
        "2.0.0"
    } else if major > 1 || (major == 1 && minor >= 4) {
        "1.4.0"
    } else {
        "1.2.0"
    }
}

#[cfg(kani)]
#[kani::proof]
fn desktop_compatibility() {
    let (a, b, m): (u64, u64, bool) = kani::any();
    let v = minimum(a, b, m);
    assert_eq!(v == "2.0.0", m);
    assert_eq!(v == "1.2.0", !m && (a, b) < (1, 4));
    kani::cover!(v == "1.4.0" && a == 1 && b == 4);
    kani::cover!(m);
    kani::cover!(v == "1.2.0");
}

fn regular(path: &Path, limit: u64) -> Result<fs::File> {
    let meta = path.symlink_metadata()?;
    if !meta.is_file() || !(1..=limit).contains(&meta.len()) {
        return Err(format!("invalid runtime file: {}", path.display()).into());
    }
    Ok(fs::File::open(path)?)
}

fn manifest(
    root: &Path,
    dir: &Path,
    version: &str,
    backend: Backend,
    tag: Option<&str>,
) -> Result<Value> {
    let parts = version
        .split('.')
        .map(component)
        .collect::<Result<Vec<_>>>()?;
    let [a, b, _] = parts[..] else {
        return Err("invalid version".into());
    };
    let metal = backend == Backend::Metal;
    if !dir.symlink_metadata()?.is_dir() {
        return Err("invalid runtime directory".into());
    }
    if metal {
        for item in dir.read_dir()? {
            if !matches!(item?.file_name().to_str(), Some("mlxl3" | "engine.json")) {
                return Err("unexpected native runtime file".into());
            }
        }
    }
    let mut data = json!({"schema":if metal {2}else{1},"version":version,"bridge_protocol":1,
        "architecture":"arm64","minimum_macos":"26.2.0","minimum_app_version":minimum(a,b,metal),
        "files":{},"notices":{}});
    if metal {
        data["backend"] = json!("metal")
    }
    if let Some(tag) = tag {
        let base = format!("engine-v{version}");
        if tag != base
            && component(
                tag.strip_prefix(&format!("{base}-beta."))
                    .ok_or("release tag mismatch")?,
            )? == 0
        {
            return Err("invalid beta".into());
        }
        data["release_tag"] = json!(tag);
    }
    for &name in if metal { &FILES[..1] } else { FILES } {
        let file = regular(&dir.join(name), MAX)?;
        let mut hash = Sha256::new();
        let n = io::copy(&mut file.take(MAX + 1), &mut hash)?;
        if !(1..=MAX).contains(&n) {
            return Err("invalid runtime size".into());
        }
        data["files"][name] = json!({"size":n,"sha256":format!("{:x}",hash.finalize())});
    }
    for (name, file) in [
        ("MLXL3", "LICENSE"),
        ("MTPLX", "LICENSES/MTPLX-NOTICE.txt"),
        ("TensorFold", "LICENSES/TensorFold-NOTICE.txt"),
        ("Apache-2.0", "LICENSES/Apache-2.0.txt"),
        ("MLX-VLM", "LICENSES/MLX-VLM-MIT.txt"),
        ("PonyExl3", "LICENSES/PonyExl3-NOTICE.txt"),
    ] {
        data["notices"][name] = json!(fs::read_to_string(root.join(file))?);
    }
    Ok(data)
}

fn append<W: Write>(tar: &mut tar::Builder<W>, name: &str, n: u64, input: impl Read) -> Result<()> {
    let mut h = tar::Header::new_ustar();
    h.set_size(n);
    h.set_mode(if matches!(name, "engine.json" | "mlx.metallib") {
        0o644
    } else {
        0o755
    });
    h.set_mtime(0);
    h.set_uid(0);
    h.set_gid(0);
    h.set_entry_type(tar::EntryType::Regular);
    tar.append_data(&mut h, name, input)?;
    Ok(())
}

fn package(
    root: &Path,
    dir: &Path,
    out: &Path,
    v: &str,
    b: Backend,
    tag: Option<&str>,
) -> Result<PathBuf> {
    let data = manifest(root, dir, v, b, tag)?;
    let path = dir.join("engine.json");
    if path.is_symlink() {
        return Err("linked manifest".into());
    }
    let bytes = format!("{data:#}\n").into_bytes();
    if bytes.len() > 65536 {
        return Err("manifest exceeds Desktop limit".into());
    }
    fs::create_dir_all(out)?;
    let id = tag.and_then(|s| s.strip_prefix("engine-v")).unwrap_or(v);
    let dest = out.join(format!("MLXL3-Engine-v{id}-arm64.tar.gz"));
    let mut tmp = NamedTempFile::new_in(out)?;
    let mut tar = tar::Builder::new(GzEncoder::new(&mut tmp, Compression::best()));
    append(&mut tar, "engine.json", bytes.len() as u64, &bytes[..])?;
    for &name in FILES {
        let record = &data["files"][name];
        if record.is_null() {
            continue;
        }
        let n = record["size"].as_u64().ok_or("missing size")?;
        let mut file = regular(&dir.join(name), MAX)?.take(n + 1);
        let mut sha = Sha256::new();
        let mut read = 0;
        // Check the actual archived stream even if a writer restores the source.
        let mut input = DigestReader {
            file: &mut file,
            sha: &mut sha,
            read: &mut read,
        };
        append(&mut tar, name, n, &mut input)?;
        if read != n || format!("{:x}", sha.finalize()) != record["sha256"] {
            return Err("runtime changed during archive".into());
        }
    }
    tar.into_inner()?.finish()?;
    if data != manifest(root, dir, v, b, tag)? {
        return Err("runtime changed during packaging".into());
    }
    let mut info = NamedTempFile::new_in(dir)?;
    info.write_all(&bytes)?;
    #[cfg(unix)]
    for f in [&info, &tmp] {
        use std::os::unix::fs::PermissionsExt;
        f.as_file()
            .set_permissions(fs::Permissions::from_mode(0o644))?;
    }
    info.persist(path)?;
    tmp.persist(&dest)?;
    Ok(dest)
}

struct DigestReader<'a, R> {
    file: &'a mut R,
    sha: &'a mut Sha256,
    read: &'a mut u64,
}
impl<R: Read> Read for DigestReader<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.file.read(buf)?;
        self.sha.update(&buf[..n]);
        *self.read += n as u64;
        Ok(n)
    }
}

fn command(root: &Path, program: &str, args: &[&str]) -> Result<String> {
    let out = Command::new(program)
        .args(args)
        .current_dir(root)
        .output()?;
    if !out.status.success() {
        return Err(format!("{program} failed: {}", String::from_utf8_lossy(&out.stderr)).into());
    }
    Ok(String::from_utf8(out.stdout)?.trim().to_owned())
}

fn desktop(root: &Path, dest: &Path) -> Result<()> {
    let dir = dest.parent().ok_or("missing parent")?.join("runtime");
    let data: Value =
        serde_json::from_reader(regular(&dir.join("engine.json"), 65536)?.take(65537))?;
    let backend = match (data["schema"].as_u64(), data.get("backend")) {
        (Some(1), None) => Backend::Mlx,
        (Some(2), Some(s)) if s == "metal" => Backend::Metal,
        _ => return Err("unknown runtime backend".into()),
    };
    let version = data["version"].as_str().ok_or("missing version")?;
    let tag = data["release_tag"].as_str();
    if data != manifest(root, &dir, version, backend, tag)? {
        return Err("packaged engine manifest or payload changed".into());
    }
    let mut engine = json!({"backend":if backend==Backend::Metal {"metal"}else{"mlx"},"version":version,"sha256":data["files"]["mlxl3"]["sha256"]});
    if let Some(tag) = tag {
        engine["release_tag"] = json!(tag)
    }
    let blood = dest.with_file_name("lfm3_blood");
    if blood.is_file() {
        engine["lfm3_blood_sha256"] = json!(sha256(&blood)?);
    }
    let plist = plist::Value::from_file(root.join("apps/MLXL3Studio/Resources/Info.plist"))?;
    let field = |k: &str| plist.as_dictionary()?.get(k)?.as_string();
    let sdk = match ["MLXL3_MACOS_SDK", "MLXL3_DESKTOP_SDK"]
        .iter()
        .find_map(|k| env::var(k).ok().filter(|s| !s.is_empty()))
    {
        Some(s) => PathBuf::from(s),
        None => PathBuf::from(command(root, "xcrun", &["--show-sdk-path"])?),
    };
    let sdk = if sdk.is_dir() {
        sdk.canonicalize()?
    } else {
        sdk
    };
    let settings = fs::read(sdk.join("SDKSettings.json"))
        .ok()
        .and_then(|v| serde_json::from_slice::<Value>(&v).ok());
    let sdk_version = settings
        .as_ref()
        .and_then(|s| s["Version"].as_str())
        .filter(|s| !s.is_empty());
    let payload = json!({"version":field("CFBundleShortVersionString").ok_or("missing version")?,
        "build":field("CFBundleVersion").ok_or("missing build")?,
        "commit":command(root,"git",&["rev-parse","HEAD"])?,
        "tracked_changes":!command(root,"git",&["diff","HEAD","--name-only"])?.is_empty(),
        "runtime":if backend==Backend::Metal {"Rust + Metal"}else{"Rust + MLX 0.32.2"},
        "engine":engine,"quantizer_runtime":"mlxl3-convert (Rust + MLX + Metal)",
        "signing":"ad-hoc; not notarized","swift_sdk":sdk,"swift_sdk_version":sdk_version});
    fs::write(dest, format!("{payload:#}\n"))?;
    Ok(())
}

fn sha256(path: &Path) -> Result<String> {
    let mut hash = Sha256::new();
    io::copy(&mut fs::File::open(path)?, &mut hash)?;
    Ok(format!("{:x}", hash.finalize()))
}

fn quantizer(root: &Path, converter: &Path, runtime_info: &Path) -> Result<()> {
    let runtime: Value = serde_json::from_slice(&fs::read(runtime_info)?)?;
    if runtime["mlx_enabled"] != true || runtime["chat_enabled"] != true {
        return Err("invalid converter runtime-info".into());
    }
    let mut files = json!({});
    for path in [
        "scripts/quantization_studio.py",
        "scripts/native_json_process.py",
        "benchmarks/eval_lfm25_quality.py",
        "native/calibration/wikitext2.txt",
    ] {
        files[path] = json!(sha256(&root.join(path))?);
    }
    let metadata = json!({
        "source": command(root, "git", &["rev-parse", "HEAD"])?,
        "converter": {
            "features": "mlx,direct-metal,chat",
            "sha256": sha256(converter)?,
            "runtime": runtime,
        },
        "files": files,
    });
    fs::write(
        converter.with_file_name("build-info.json"),
        format!("{metadata:#}\n"),
    )?;
    Ok(())
}

fn check_runtime(dir: &Path, hybrid: bool) -> Result<()> {
    let mut identity = None;
    for &name in if hybrid {
        &["mlx", "metal"][..]
    } else {
        &["native"][..]
    } {
        let mlx = name == "mlx";
        let file = |suffix: &str| dir.join(format!("{name}-{suffix}"));
        let info: Value = serde_json::from_slice(&fs::read(file("runtime.json"))?)?;
        if info["backend"] != (if mlx { "mlx" } else { "metal" })
            || info["mlx_enabled"] != mlx
            || info["chat_enabled"] != true
            || info["architecture"] != "aarch64"
        {
            return Err(format!("invalid {name} runtime capabilities").into());
        }
        if hybrid {
            let pair = (
                info.get("version").ok_or("missing version")?.clone(),
                info.get("commit").ok_or("missing commit")?.clone(),
            );
            if identity.as_ref().is_some_and(|expected| expected != &pair) {
                return Err("helper identities differ".into());
            }
            identity = Some(pair);
        }
        let linked = fs::read_to_string(file("dependencies.txt"))?.to_ascii_lowercase();
        let loaded = fs::read_to_string(file("dyld.txt"))?.to_ascii_lowercase();
        let valid = if mlx {
            linked.contains("libmlx.") && loaded.contains("libmlx.")
        } else {
            linked.contains("metal.framework")
                && !["libmlx.", "libjaccl.", "mlx.metallib"]
                    .iter()
                    .any(|lib| linked.contains(lib) || loaded.contains(lib))
        };
        if loaded.trim().is_empty() || !valid {
            return Err(format!("unexpected {name} dynamic libraries").into());
        }
    }
    Ok(())
}

fn main() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    match Tool::parse() {
        Tool::CheckRuntime { directory, hybrid } => check_runtime(&directory, hybrid)?,
        Tool::Quantizer {
            converter,
            runtime_info,
        } => quantizer(&root, &converter, &runtime_info)?,
        Tool::Desktop { destination } => desktop(&root, &destination)?,
        Tool::Engine {
            runtime,
            output,
            version,
            backend,
            release_tag,
        } => {
            let version = match version {
                Some(s) => s,
                None => {
                    let cargo: toml::Table =
                        toml::from_str(&fs::read_to_string(root.join("Cargo.toml"))?)?;
                    cargo
                        .get("package")
                        .and_then(|package| package.get("version"))
                        .and_then(toml::Value::as_str)
                        .ok_or("missing package version")?
                        .to_owned()
                }
            };
            println!(
                "{}",
                package(
                    &root,
                    &runtime,
                    &output,
                    &version,
                    backend,
                    release_tag.as_deref()
                )?
                .display()
            );
        }
        Tool::CheckReply { reply } => {
            if serde_json::from_str::<Value>(&reply)?
                != json!({"ok":false,"error":"step 1 must have exactly one of wait, press, hold, click, type or snapshot"})
            {
                return Err("unexpected automation response".into());
            }
        }
    }
    Ok(())
}

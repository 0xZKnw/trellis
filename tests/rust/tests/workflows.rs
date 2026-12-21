use super::*;
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};

const DIR: &str = ".github/workflows";
const CHECKS: [&str; 6] = [
    "check.yml",
    "rust.yml",
    "kani.yml",
    "desktop.yml",
    "quantization.yml",
    "rune-desktop.yml",
];
const DESKTOP: [&str; 3] = [
    "scripts/check-desktop.sh",
    "scripts/check-studios.sh",
    "scripts/check-studio-workspace.sh",
];
fn text(file: &str) -> String {
    fs::read_to_string(root().join(file)).unwrap()
}
fn entries(path: &Path) -> impl Iterator<Item = PathBuf> {
    fs::read_dir(path).unwrap().map(|p| p.unwrap().path())
}
fn relative(path: &Path) -> String {
    path.strip_prefix(root())
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned()
}

// Each positive rule selects a file, and a later exclusion can undo that match.
fn compile(pattern: &str) -> Regex {
    let mut re = String::from(r"\A");
    let mut chars = pattern.trim_start_matches('!').chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '*' if chars.next_if_eq(&'*').is_some() => re.push_str(".*"),
            '*' => re.push_str("[^/]*"),
            '?' => re.push_str("[^/]"),
            _ => re.push_str(&regex::escape(&c.to_string())),
        }
    }
    re.push_str(r"\z");
    Regex::new(&re).unwrap()
}
struct Filter(Vec<(bool, Regex)>);
impl Filter {
    fn new<'a>(patterns: impl IntoIterator<Item = &'a str>) -> Self {
        Self(
            patterns
                .into_iter()
                .map(|s| (!s.starts_with('!'), compile(s)))
                .collect(),
        )
    }
    fn matches(&self, path: &str) -> bool {
        self.0
            .iter()
            .rev()
            .find(|(_, re)| re.is_match(path))
            .is_some_and(|(select, _)| *select)
    }
}
#[test]
fn semantics() {
    for (pattern, path, ok) in [
        ("native/**", "native/src/lib.rs", true),
        ("tests/*.rs", "tests/fixtures/a.rs", false),
        ("tests/fixtures/**", "tests/fixtures/a/b.json", true),
        ("** !*.md", "docs/a.md", true),
        ("** !*.md", "README.md", false),
        (
            "** !docs/*.md docs/env-variables.md",
            "docs/env-variables.md",
            true,
        ),
        (
            "** !docs/*.md docs/env-variables.md",
            "docs/guide.md",
            false,
        ),
        ("tests/fake-*.py", "tests/fake-mode-engine.py", true),
        ("", "anything", false),
        ("a?c", "a/c", false),
        ("a?c", "abc", true),
        ("a.b", "axb", false),
    ] {
        assert_eq!(
            Filter::new(pattern.split_whitespace()).matches(path),
            ok,
            "{pattern} {path}"
        );
    }
}

fn any_file(path: &Path, re: &Regex) -> bool {
    entries(path).any(|p| {
        if p.file_name().unwrap() == ".git" {
            return false;
        }
        if p.is_file() {
            re.is_match(&relative(&p))
        } else {
            p.is_dir() && !p.is_symlink() && any_file(&p, re)
        }
    })
}
pub(super) fn exists(pattern: &str) -> bool {
    let prefix = pattern.split(['*', '?']).next().unwrap();
    let base = root().join(prefix);
    if base.is_file() {
        return compile(pattern).is_match(prefix);
    }
    if prefix == pattern {
        return false;
    }
    let folder = if base.is_dir() {
        base.as_path()
    } else {
        base.parent().unwrap()
    };
    folder.is_dir() && any_file(folder, &compile(pattern))
}

fn workflows() -> BTreeMap<String, Value> {
    let mut paths: Vec<_> = entries(&root().join(DIR))
        .filter(|p| p.extension().is_some_and(|s| s == "yml"))
        .collect();
    paths.sort();
    assert!(!paths.is_empty());
    // Keep the repository's YAML parser, including YAML 1.1's bare `on` key.
    let data = memory::batch(
        r#"
import sys,json,yaml
from pathlib import Path
for path in json.load(sys.stdin):
    data=yaml.safe_load(Path(path).read_text())
    if True in data: data['on']=data.pop(True)
    print(json.dumps(data,allow_nan=False))
"#,
        &paths.iter().map(|p| json!(p)).collect::<Vec<_>>(),
    );
    paths
        .into_iter()
        .zip(data)
        .map(|(p, v)| (p.file_name().unwrap().to_str().unwrap().to_owned(), v))
        .collect()
}
#[test]
fn jobs_and_triggers() {
    let workflows = workflows();
    for check in CHECKS {
        assert!(
            !workflows[check]["on"]["pull_request"]["paths"]
                .as_array()
                .unwrap()
                .is_empty(),
            "{check}"
        );
    }
    let mut patterns = BTreeSet::new();
    for (name, data) in &workflows {
        let triggers = &data["on"];
        assert!(!triggers.as_object().unwrap().is_empty(), "{name}");
        let jobs = data["jobs"].as_object().unwrap();
        assert!(!jobs.is_empty(), "{name}");
        for (job, spec) in jobs {
            assert!(spec.get("timeout-minutes").is_some(), "{name}: {job}");
            for step in spec["steps"].as_array().into_iter().flatten() {
                let Some(action) = step["uses"].as_str() else {
                    continue;
                };
                let (action, version) = action.split_once('@').unwrap_or((action, ""));
                let min = match action {
                    "actions/checkout" | "actions/setup-node" | "actions/cache" => 5,
                    "actions/setup-python" | "actions/upload-artifact" => 6,
                    "actions/download-artifact" => 7,
                    _ => continue,
                };
                let major = version
                    .trim_start_matches('v')
                    .split('.')
                    .next()
                    .unwrap()
                    .parse::<usize>()
                    .unwrap();
                assert!(major >= min, "{name}: {action}@{version}");
            }
        }
        let push = &triggers["push"]["paths"];
        let pull = &triggers["pull_request"]["paths"];
        if push.is_null() && pull.is_null() {
            continue;
        }
        if triggers.get("release").is_none() {
            assert_eq!(push, pull, "{name}");
        }
        if CHECKS.contains(&name.as_str()) {
            assert!(triggers.get("workflow_dispatch").is_some(), "{name}");
            let crons = triggers["schedule"].as_array().unwrap();
            assert!(
                !crons.is_empty()
                    && crons
                        .iter()
                        .all(|v| v["cron"].as_str().is_some_and(|s| !s.is_empty())),
                "{name}"
            );
        }
        for paths in [push, pull] {
            if paths.is_null() {
                continue;
            }
            for v in paths.as_array().unwrap() {
                let pat = v.as_str().unwrap();
                if pat != "**" && !pat.starts_with('!') && patterns.insert(pat) {
                    assert!(exists(pat), "{name}: {pat}");
                }
            }
        }
    }
    for name in ["desktop.yml", "rust.yml"] {
        let paths = workflows[name]["on"]["pull_request"]["paths"]
            .as_array()
            .unwrap();
        let filter = Filter::new(paths.iter().map(|p| p.as_str().unwrap()));
        if name == "desktop.yml" {
            desktop(&filter);
        } else {
            engine(&filter);
        }
    }
}
fn desktop(filter: &Filter) {
    let literal =
        Regex::new(r"\b(?:tests/[\w./-]+\.\w+|docs/images/[\w./-]+|scripts/[\w.-]+\.sh)").unwrap();
    let mut read = BTreeSet::new();
    for script in DESKTOP {
        for line in text(script)
            .lines()
            .filter(|s| !s.trim_start().starts_with('#'))
        {
            read.extend(literal.find_iter(line).map(|m| m.as_str().to_owned()));
        }
    }
    assert!(read.len() > 20);
    for file in read {
        assert!(filter.matches(&file), "{file}");
    }
    assert!(filter.matches("apps/MLXL3Studio/Sources/MLXL3Studio/StudioModel.swift"));
    assert!(filter.matches("tests/studio-modes-check.swift"));
    assert!(!filter.matches("native/src/lib.rs"));
}
fn engine(filter: &Filter) {
    for path in [
        "native/src/main.rs",
        "Cargo.lock",
        "build.rs",
        "tests/quantize_cli.rs",
    ] {
        assert!(filter.matches(path), "{path}");
    }
    let literal = Regex::new(r#""((?:docs|tests)/[\w./-]+)""#).unwrap();
    let mut dirs = vec![root().join("native"), root().join("tests")];
    let mut read = BTreeSet::new();
    while let Some(dir) = dirs.pop() {
        for source in entries(&dir) {
            if source.is_dir() && !source.is_symlink() && dir != root().join("tests") {
                dirs.push(source);
            } else if source.is_file() && source.extension().is_some_and(|s| s == "rs") {
                let content = fs::read_to_string(source).unwrap();
                for cap in literal.captures_iter(&content) {
                    let path = cap[1].trim_end_matches('/');
                    if root().join(path).exists() {
                        read.insert(path.to_owned());
                    }
                }
            }
        }
    }
    assert!(!read.is_empty());
    for path in read {
        assert!(filter.matches(&path), "{path}");
    }
}
#[test]
fn cbmc_inputs() {
    let workflow = text(".github/workflows/kani.yml");
    let paths = Regex::new(r"\bnative/tests/[\w./-]+\.(?:cpp|c)\b").unwrap();
    let headers = Regex::new(r#"(?m)^\s*#\s*include\s*"([^"]+)""#).unwrap();
    let mut inputs = BTreeSet::new();
    for item in paths.find_iter(&workflow) {
        let source = item.as_str();
        inputs.insert(source.to_owned());
        for header in headers.captures_iter(&text(source)) {
            let mut path = root().join(source).parent().unwrap().join(&header[1]);
            if !path.is_file() {
                path = root().join("native/ffi").join(&header[1]);
            }
            assert!(path.is_file(), "{source}: {}", &header[1]);
            inputs.insert(relative(&path.canonicalize().unwrap()));
        }
    }
    assert!(!inputs.is_empty());
    if root().join(".git").exists() {
        let git = run(
            Command::new("git")
                .current_dir(root())
                .args(["ls-files", "-z", "--", "native"]),
            10,
        );
        assert!(git.status.success(), "{git:?}");
        let tracked: BTreeSet<_> = git.stdout.split('\0').collect();
        for path in inputs {
            assert!(
                tracked.contains(path.as_str()),
                "untracked CBMC input {path}"
            );
        }
    }
}
#[test]
fn swift_checks() {
    let exceptions = [
        "image-model-fixtures.swift",
        "table-rendering-check.swift",
        "model-storage-ui-check.swift",
        "image-saving-settings-check.swift",
        "local-model-startup-check.swift",
        "streaming-performance.swift",
    ];
    let runners: String = DESKTOP
        .into_iter()
        .chain([
            ".github/workflows/desktop.yml",
            ".github/workflows/rust.yml",
        ])
        .map(text)
        .collect();
    let mut files = BTreeSet::new();
    for path in
        entries(&root().join("tests")).filter(|p| p.extension().is_some_and(|s| s == "swift"))
    {
        let name = path.file_name().unwrap().to_str().unwrap();
        assert!(
            exceptions.contains(&name) || runners.contains(name),
            "{name}"
        );
        files.insert(name.to_owned());
    }
    for name in exceptions {
        assert!(files.contains(name), "{name}");
    }
}

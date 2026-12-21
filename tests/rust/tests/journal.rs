use super::*;
use regex::Regex;
use std::collections::BTreeSet;

#[test]
fn every_note_indexed_once() {
    let dir = root().join("docs/research");
    let mut months = BTreeSet::new();
    let mut notes = BTreeSet::new();
    let mut days = BTreeSet::new();
    let month_name = Regex::new(r"^....-..\.md$").unwrap();
    for entry in dir.read_dir().unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_str().unwrap().to_owned();
        if path.is_dir() {
            for entry in path.read_dir().unwrap() {
                let note = entry.unwrap().path();
                if note.extension().is_some_and(|ext| ext == "md") {
                    notes.insert(note);
                    days.insert(name.clone());
                }
            }
        } else if month_name.is_match(&name) {
            months.insert(name);
        }
    }
    assert!(!months.is_empty() && !notes.is_empty());
    let home = fs::read_to_string(dir.join("README.md")).unwrap();
    let month_link = Regex::new(r"\]\((\d{4}-\d\d\.md)\)").unwrap();
    let heading = Regex::new(r"^## \[(\d{4}-\d\d-\d\d)\]\(([^)]+)/\)$").unwrap();
    let link = Regex::new(r"\]\((\d{4}-\d\d-\d\d/[^)]+\.md)\)").unwrap();
    for cap in month_link.captures_iter(&home) {
        let month = &cap[1];
        assert!(months.remove(month), "{month}");
        let text = fs::read_to_string(dir.join(month)).unwrap();
        let mut day = None;
        for line in text.lines() {
            if line.starts_with("## ") {
                let cap = heading
                    .captures(line)
                    .unwrap_or_else(|| panic!("{month}: {line}"));
                let date = cap.get(1).unwrap().as_str();
                assert_eq!(date, &cap[2]);
                assert!(days.remove(date) && date.starts_with(&month[..7]), "{date}");
                assert!(date.parse::<toml::value::Datetime>().is_ok() && !date.starts_with("0000"));
                day = Some(date);
            }
            for cap in link.captures_iter(line) {
                let path = &cap[1];
                assert!(
                    path.starts_with(&format!("{}/", day.unwrap()))
                        && notes.remove(&dir.join(path)),
                    "{path}"
                );
            }
        }
    }
    assert!(
        months.is_empty() && notes.is_empty() && days.is_empty(),
        "{months:?} {notes:?} {days:?}"
    );
}

use super::*;
use memory::batch;
use sha2::{Digest, Sha256};
mod calibration;
mod modal;
mod quality;
mod reference;
mod router;
mod routes;
mod settings;
mod trace;
mod tuning;

fn sha(bytes: impl AsRef<[u8]>) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn save(dir: &Path, name: &str, v: Value) {
    fs::write(dir.join(name), serde_json::to_vec(&v).unwrap()).unwrap();
}

fn outcomes(rows: &[Value], error: &str) {
    assert!(!rows.is_empty());
    for r in rows {
        assert_eq!(r["error"], error, "{r}");
    }
}

//! A small crash checkpoint between full saves. Only replay it over the
//! exact in-flight message committed before dispatching the request.
use super::*;
use std::io::Read;

const LIMIT: u64 = 8 * 1024 * 1024;

fn file(path: &Path) -> PathBuf {
    let mut name = std::ffi::OsString::from(".");
    name.push(path.file_name().unwrap_or_default());
    name.push(".trellis-stream");
    path.with_file_name(name)
}

#[derive(Serialize, Deserialize)]
struct Checkpoint {
    base: String,
    conversation: String,
    reply: Message,
    context: Option<ContextUsage>,
}

pub(super) fn restore(path: &Path, data: &[u8], ws: &mut Workspace) {
    if !ws.conversations.iter().any(|c| {
        c.messages
            .last()
            .is_some_and(|m| m.was_streaming && !m.user())
    }) {
        return;
    }
    let path = file(path);
    let Ok(meta) = std::fs::symlink_metadata(&path) else {
        return;
    };
    if !meta.is_file() || meta.len() > LIMIT {
        return;
    }
    let Ok(input) = std::fs::File::open(path) else {
        return;
    };
    let mut bytes = Vec::new();
    if input.take(LIMIT + 1).read_to_end(&mut bytes).is_err() || bytes.len() as u64 > LIMIT {
        return;
    }
    let Ok(saved) = serde_json::from_slice::<Checkpoint>(&bytes) else {
        return;
    };
    if saved.base != crate::macos::sha256_hex(data) {
        return;
    }
    if let Some(c) = ws
        .conversations
        .iter_mut()
        .find(|c| c.id == saved.conversation)
        && let Some(m) = c.messages.last_mut()
        && m.was_streaming
        && m.role == "assistant"
        && saved.reply.id == m.id
        && saved.reply.was_streaming
        && saved.reply.role == m.role
        && saved.reply.content.starts_with(&m.content)
        && saved.reply.thinking.starts_with(&m.thinking)
    {
        *m = saved.reply;
        c.context_usage = saved.context;
    }
}

pub(super) fn clear(path: &Path) {
    let _ = std::fs::remove_file(file(path));
}

/// Fall back to the normal validation, backup and error reporting on any
/// ambiguity. Never replace the main history from a partial checkpoint.
pub(crate) fn checkpoint(
    path: &Path,
    written: &Written,
    ws: &Workspace,
    active: &crate::Active,
) -> bool {
    let Some(c) = ws
        .conversations
        .iter()
        .find(|c| c.id == active.conversation)
    else {
        return false;
    };
    let Some(reply) = c.messages.last() else {
        return false;
    };
    if !reply.was_streaming
        || reply.role != "assistant"
        || reply.id != active.message
        || identity(path, &written.digest).as_ref() != Some(written)
    {
        return false;
    }
    let saved = Checkpoint {
        base: written.digest.clone(),
        conversation: c.id.clone(),
        reply: reply.clone(),
        context: c.context_usage.clone(),
    };
    let Ok(bytes) = serde_json::to_vec(&saved) else {
        return false;
    };
    bytes.len() as u64 <= LIMIT && atomic_write(&file(path), &bytes).is_ok()
}

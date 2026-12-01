//! Chat translator: appends a machine translation under incoming chat
//! messages. Uses a configurable HTTP template endpoint (default: Google's
//! public `gtx` endpoint, the same one most open-source Minecraft translator
//! mods use). One request per message on the client's async executor; nothing
//! is sent to the game server and no chat content leaves except to the
//! translation API itself.

use super::registry::{self, Id};
use super::store;
use crate::session::{ChatEntry, ChatTag};
use crate::text::Span;

const COLOR: u32 = 0x8A_8A_8A;
const MAX_CHARS: usize = 400;

/// Called for every chat line that is about to be shown.
pub fn offer(spans: &[Span]) {
    let s = store();
    if !s.enabled(Id::ChatTranslator) {
        return;
    }
    let text: String = spans.iter().map(|sp| sp.text.as_str()).collect();
    let text = text.trim().to_string();
    if text.chars().count() < 2 || text.chars().count() > MAX_CHARS {
        return;
    }
    crate::platform::executor::spawn_detached(async move {
        if let Some(out) = translate(&text).await {
            publish(out);
        }
    });
}

async fn translate(text: &str) -> Option<String> {
    let s = store();
    let template = s.text(registry::chat_translator::API_URL).trim().to_string();
    let target = s.text(registry::chat_translator::TARGET).trim().to_string();
    if template.is_empty() || target.is_empty() {
        return None;
    }
    let url = template
        .replace("{q}", &encode(text))
        .replace("{tl}", &encode(&target));
    let body = crate::platform::http::get_string(&url).await.ok()?;
    let v: serde_json::Value = serde_json::from_str(&body).ok()?;
    let segments = v.get(0)?.as_array()?;
    let mut out = String::new();
    for seg in segments {
        if let Some(piece) = seg.get(0).and_then(|p| p.as_str()) {
            out.push_str(piece);
        }
    }
    let out = out.trim().to_string();
    if out.is_empty() || out == text {
        return None;
    }
    Some(out)
}

fn publish(out: String) {
    let Some(shared) = crate::SHARED.get() else {
        return;
    };
    let entry = ChatEntry {
        spans: vec![Span::colored(format!("[T] {out}"), COLOR)],
        events: crate::text::events::Events::default(),
        tag: ChatTag::System,
        original: None,
    };
    shared.lock().unwrap().session.chat_incoming.push(entry);
}

/// Minimal percent-encoding for query values.
fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for b in text.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

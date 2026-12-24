//! OpenAI-compatible SSE parser aligned with official 0.8.58 comments:
//! a `data: {...}` line may be split across TCP chunks; `[DONE]` ends the stream.

use super::types::AiEvent;

/// Label prepended by the local HTTP fixture. Must stay visible; not a real model.
pub const HTTP_FIXTURE_LABEL: &str = "本地 HTTP 流式 fixture，不是真实模型";
pub const HTTP_FIXTURE_MODEL: &str = "native-http-fixture";
pub const HTTP_FIXTURE_TOKEN: &str = "omnipanel-native-http-fixture";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SseItem {
    Event(AiEvent),
    Done,
    Error(String),
}

#[derive(Debug, Default)]
pub struct SseParser {
    buf: String,
    session_id: String,
}

impl SseParser {
    pub fn new(session_id: impl Into<String>) -> Self {
        Self {
            buf: String::new(),
            session_id: session_id.into(),
        }
    }

    pub fn push(&mut self, chunk: &str) -> Vec<SseItem> {
        self.buf.push_str(chunk);
        let mut items = Vec::new();
        while let Some(pos) = self.buf.find('\n') {
            let mut line = self.buf[..pos].to_string();
            self.buf.drain(..=pos);
            if line.ends_with('\r') {
                line.pop();
            }
            if let Some(item) = parse_sse_line(&line, &self.session_id) {
                items.push(item);
            }
        }
        items
    }
}

fn parse_sse_line(line: &str, session_id: &str) -> Option<SseItem> {
    let line = line.trim();
    if line.is_empty() || line.starts_with(':') {
        return None;
    }
    let data = if let Some(rest) = line.strip_prefix("data:") {
        rest.trim()
    } else if line.starts_with('{') {
        // Official also accepts a bare JSON object without the `data:` prefix.
        line
    } else {
        return None;
    };
    if data == "[DONE]" {
        return Some(SseItem::Done);
    }
    parse_openai_json(data, session_id)
}

fn parse_openai_json(data: &str, session_id: &str) -> Option<SseItem> {
    let value: serde_json::Value = serde_json::from_str(data).ok()?;
    if let Some(err) = value.get("error") {
        let message = err
            .get("message")
            .and_then(|v| v.as_str())
            .unwrap_or("provider error")
            .to_string();
        return Some(SseItem::Error(message));
    }
    let choice = value.get("choices").and_then(|c| c.get(0))?;
    let delta = choice.get("delta")?;
    if let Some(text) = delta.get("reasoning_content").and_then(|v| v.as_str()) {
        if !text.is_empty() {
            return Some(SseItem::Event(AiEvent::Thinking { text: text.into() }));
        }
    }
    if let Some(text) = delta.get("content").and_then(|v| v.as_str()) {
        if !text.is_empty() {
            return Some(SseItem::Event(AiEvent::TextDelta { text: text.into() }));
        }
    }
    if choice
        .get("finish_reason")
        .and_then(|v| v.as_str())
        .is_some()
        && choice.get("finish_reason") != Some(&serde_json::Value::Null)
    {
        return Some(SseItem::Event(AiEvent::Done {
            session_id: session_id.to_string(),
        }));
    }
    None
}

pub fn map_provider_error(message: String, session_id: &str) -> AiEvent {
    AiEvent::Failed {
        session_id: session_id.to_string(),
        message,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_official_style_chunks_done_and_split_lines() {
        let mut p = SseParser::new("s1");
        let evs = p.push(r#"data: {"choices":[{"delta":{"content":"hi"},"finish_reason":null}]}"#);
        assert!(evs.is_empty(), "no newline yet: {evs:?}");
        let evs = p.push("\n");
        assert!(
            matches!(evs.as_slice(), [SseItem::Event(AiEvent::TextDelta { text })] if text == "hi")
        );

        let mut p = SseParser::new("s1");
        let evs = p.push(
            "data: {\"choices\":[{\"delta\":{\"content\":null,\"reasoning_content\":\"先想一步\"},\"finish_reason\":null}]}\n",
        );
        assert!(
            matches!(evs.as_slice(), [SseItem::Event(AiEvent::Thinking { text })] if text == "先想一步")
        );

        let mut p = SseParser::new("s1");
        let evs = p.push("data: [DONE]\n");
        assert_eq!(evs, vec![SseItem::Done]);

        // Split TCP chunks: "data: {..}" arrives in two pieces.
        let mut p = SseParser::new("s1");
        assert!(p.push("data: {\"choices\":[{\"delta\":{\"").is_empty());
        let evs = p.push("content\":\"abc\"},\"finish_reason\":null}]}\n");
        assert!(
            matches!(evs.as_slice(), [SseItem::Event(AiEvent::TextDelta { text })] if text == "abc")
        );
    }

    #[test]
    fn parses_error_payload() {
        let mut p = SseParser::new("s-err");
        let evs =
            p.push("data: {\"error\":{\"message\":\"fixture induced error（不是真实模型）\"}}\n");
        assert!(matches!(
            evs.as_slice(),
            [SseItem::Error(msg)] if msg.contains("不是真实模型")
        ));
    }
}

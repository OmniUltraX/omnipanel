//! Explicit loopback-only synthetic OpenAI protocol server, NOT an AI model.
//! Never automatically started by the normal application. Captures synthetic
//! headers/body in memory only; never logs tokens or request/response contents.
use std::sync::{Arc, Mutex};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};
pub const PUBLIC_TOKEN: &str = "PUBLIC-LOOPBACK-NOT-A-REAL-KEY-20261113";
#[derive(Clone)]
pub struct RecordedRequest {
    pub authorization: String,
    pub path: String,
    pub body: serde_json::Value,
}
pub struct ProtocolFixture {
    pub endpoint: String,
    pub requests: Arc<Mutex<Vec<RecordedRequest>>>,
    task: tokio::task::JoinHandle<()>,
}
impl Drop for ProtocolFixture {
    fn drop(&mut self) {
        self.task.abort();
    }
}
fn delta(v: serde_json::Value) -> String {
    format!(
        "data: {}\n\n",
        serde_json::json!({"choices":[{"delta":v,"finish_reason":null}]})
    )
}
pub fn public_tool_command(model: &str, round: usize) -> &'static str {
    match (model, round == 0) {
        ("public-tools-powershell", true) => "echo ('PROVIDER-' + 'FIRST')",
        ("public-tools-powershell", false) => "echo ('PROVIDER-' + 'SECOND')",
        (_, true) => "printf 'PROVIDER-%s\\n' FIRST",
        (_, false) => "printf 'PROVIDER-%s\\n' SECOND",
    }
}
#[cfg(test)]
mod shell_command_tests {
    #[test]
    fn public_sentinels_require_execution_not_command_echo() {
        for model in ["public-tools","public-tools-powershell"] {
            for (round,marker) in [(0,"PROVIDER-FIRST"),(1,"PROVIDER-SECOND")] {
                let command=super::public_tool_command(model,round);
                assert!(!command.contains(marker));
                assert!(crate::ai::is_harmless_command(command));
            }
        }
        assert!(super::public_tool_command("public-tools-powershell",0).starts_with("echo ("));
        assert!(super::public_tool_command("public-tools",0).starts_with("printf "));
    }
}
impl ProtocolFixture {
    pub async fn spawn() -> anyhow::Result<Self> {
        let listener = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).await?;
        let endpoint = format!("http://{}/v1", listener.local_addr()?);
        let requests = Arc::new(Mutex::new(Vec::new()));
        let records = requests.clone();
        let task = tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let records = records.clone();
                tokio::spawn(async move {
                    let mut raw = Vec::new();
                    let split = loop {
                        let mut b = [0; 4096];
                        let Ok(n) = socket.read(&mut b).await else {
                            return;
                        };
                        if n == 0 {
                            return;
                        }
                        raw.extend_from_slice(&b[..n]);
                        if raw.len() > 2 * 1024 * 1024 {
                            return;
                        }
                        if let Some(pos) = raw.windows(4).position(|v| v == b"\r\n\r\n") {
                            break pos + 4;
                        }
                    };
                    let headers = String::from_utf8_lossy(&raw[..split]);
                    let path = headers
                        .lines()
                        .next()
                        .and_then(|v| v.split_whitespace().nth(1))
                        .unwrap_or("")
                        .to_owned();
                    let auth = headers
                        .lines()
                        .find_map(|v| {
                            v.split_once(':')
                                .filter(|(k, _)| k.eq_ignore_ascii_case("authorization"))
                                .map(|(_, v)| v.trim().to_owned())
                        })
                        .unwrap_or_default();
                    let length = headers
                        .lines()
                        .find_map(|v| {
                            v.split_once(':')
                                .filter(|(k, _)| k.eq_ignore_ascii_case("content-length"))
                                .and_then(|(_, v)| v.trim().parse::<usize>().ok())
                        })
                        .unwrap_or(0);
                    if length > 1024 * 1024 {
                        return;
                    }
                    while raw.len() < split + length {
                        let mut b = [0; 4096];
                        let Ok(n) = socket.read(&mut b).await else {
                            return;
                        };
                        if n == 0 {
                            return;
                        }
                        raw.extend_from_slice(&b[..n]);
                    }
                    let Ok(body) =
                        serde_json::from_slice::<serde_json::Value>(&raw[split..split + length])
                    else {
                        return;
                    };
                    let model = body["model"].as_str().unwrap_or("").to_owned();
                    let tool_count = body["messages"]
                        .as_array()
                        .map(|a| a.iter().filter(|v| v["role"] == "tool").count())
                        .unwrap_or(0);
                    records.lock().unwrap().push(RecordedRequest {
                        authorization: auth.clone(),
                        path,
                        body,
                    });
                    eprintln!(
                        "[synthetic-protocol] request #{} received; headers/body/token omitted",
                        records.lock().unwrap().len()
                    );
                    if model == "public-timeout" {
                        tokio::time::sleep(std::time::Duration::from_secs(3)).await;
                        return;
                    }
                    if model == "public-late" {
                        tokio::time::sleep(std::time::Duration::from_millis(350)).await;
                    }
                    if model == "public-401" {
                        let response = format!(
                            "HTTP/1.1 401 Unauthorized\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                            auth.len(),
                            auth
                        );
                        let _ = socket.write_all(response.as_bytes()).await;
                        return;
                    }
                    let _=socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n").await;
                    let mut events = vec![
                        delta(
                            serde_json::json!({"reasoning_content":"PUBLIC协议思考；不是智力验收。"}),
                        ),
                        delta(serde_json::json!({"content":"PUBLIC真实HTTP片段甲🙂。"})),
                        delta(serde_json::json!({"content":format!("PUBLIC流式片段乙。 [PUBLIC-ROUND-{tool_count}]")})),
                    ];
                    if matches!(model.as_str(), "public-tools" | "public-tools-powershell") && tool_count < 2 {
                        // Explicit model describes the fixture shell; the host OS
                        // is not a proxy for a remote SSH session's shell.
                        let command = public_tool_command(&model, tool_count);

                        let args = serde_json::json!({"command":command}).to_string();
                        let cut = args.len() / 2;
                        events.push(delta(serde_json::json!({"tool_calls":[{"index":0,"id":format!("public-call-{tool_count}"),"type":"function","function":{"name":"omni_terminal_exec","arguments":&args[..cut]}}]})));
                        events.push(delta(serde_json::json!({"tool_calls":[{"index":0,"function":{"arguments":&args[cut..]}}]})));
                    }
                    for event in events {
                        for chunk in event.as_bytes().chunks(7) {
                            if socket.write_all(chunk).await.is_err() {
                                return;
                            }
                            tokio::time::sleep(std::time::Duration::from_millis(1)).await;
                        }
                    }
                    if model == "public-drop" {
                        return;
                    }
                    let finish = if matches!(model.as_str(), "public-tools" | "public-tools-powershell") && tool_count < 2 {
                        "tool_calls"
                    } else {
                        "stop"
                    };
                    let done = format!(
                        "data: {}\n\ndata: [DONE]\n\n",
                        serde_json::json!({"choices":[{"delta":{},"finish_reason":finish}]})
                    );
                    let _ = socket.write_all(done.as_bytes()).await;
                });
            }
        });
        Ok(Self {
            endpoint,
            requests,
            task,
        })
    }
}

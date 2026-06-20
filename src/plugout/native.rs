use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::handlers::process_message;

pub async fn run() {
    let mut stdin = tokio::io::stdin();
    let mut stdout = tokio::io::stdout();

    tracing::debug!("native connected");

    loop {
        let mut len_buf = [0u8; 4];
        if stdin.read_exact(&mut len_buf).await.is_err() {
            break;
        }
        let len = u32::from_le_bytes(len_buf) as usize;

        let mut msg_buf = vec![0u8; len];
        if stdin.read_exact(&mut msg_buf).await.is_err() {
            break;
        }

        let reply = handle_message(&msg_buf);
        let bytes = serde_json::to_vec(&reply).unwrap_or_else(|_| b"{}".to_vec());

        let out_len = (bytes.len() as u32).to_le_bytes();
        if stdout.write_all(&out_len).await.is_err()
            || stdout.write_all(&bytes).await.is_err()
            || stdout.flush().await.is_err()
        {
            break;
        }
    }

    tracing::debug!("native disconnected");
}

fn handle_message(bytes: &[u8]) -> Value {
    let req: Value = serde_json::from_slice(bytes).unwrap_or(Value::Null);

    let param = req.get("param");
    let tab_id = param
        .and_then(|p| p.get("tabId"))
        .cloned()
        .unwrap_or(Value::Null);

    let _span = tracing::info_span!("msg", tab_id = %tab_id).entered();
    tracing::debug!("native recv: {req}");

    let Some(cmd) = param.and_then(|p| p.get("cmd")).and_then(Value::as_str) else {
        return json!({});
    };

    match process_message(cmd) {
        Some(res) => json!({
            "cmd": res.cmd,
            "rslt": res.rslt,
            "svc": res.svc,
            "tabId": tab_id,
        }),
        None => json!({ "tabId": tab_id }),
    }
}

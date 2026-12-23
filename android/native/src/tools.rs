//! What the AI may use on this phone: tools it is told of, in the words of the
//! Model Context Protocol (JSON-RPC inside the talk).
use serde_json::{json, Value};

/// what the phone can do
pub trait Hands {
    /// loudness 0..100; Some: set it first
    fn volume(&self, to: Option<i32>) -> Option<i32>;
    /// percent, is it charging
    fn battery(&self) -> Option<(i32, bool)>;
}

fn list() -> Value {
    json!([
        {"name": "self.get_device_status", "description": "Tình trạng điện thoại này: pin, âm lượng. Gọi trước khi chỉnh âm lượng theo kiểu tăng/giảm.",
         "inputSchema": {"type": "object", "properties": {}}},
        {"name": "self.audio_speaker.set_volume", "description": "Đặt âm lượng của điện thoại này (0-100).",
         "inputSchema": {"type": "object", "properties": {"volume": {"type": "integer", "minimum": 0, "maximum": 100}}, "required": ["volume"]}},
    ])
}

fn call(name: &str, a: &Value, h: &dyn Hands) -> Result<String, String> {
    match name {
        "self.get_device_status" => {
            let b = h.battery();
            Ok(json!({"pin": b.map(|b| b.0), "đang sạc": b.map(|b| b.1), "âm lượng": h.volume(None)}).to_string())
        }
        "self.audio_speaker.set_volume" => {
            let v = a["volume"].as_f64().ok_or("thiếu volume")?.clamp(0.0, 100.0) as i32;
            h.volume(Some(v)).map(|v| format!("âm lượng {v}")).ok_or("không chỉnh được".into())
        }
        _ => Err(format!("không có công cụ {name}")),
    }
}

/// a message of the server; None: nothing to say to it
pub fn answer(m: &Value, h: &dyn Hands) -> Option<Value> {
    let id = m.get("id").filter(|v| !v.is_null())?;
    let r = match m["method"].as_str()? {
        "initialize" => json!({"protocolVersion": "2024-11-05", "capabilities": {"tools": {}}, "serverInfo": {"name": "deskbot-android", "version": env!("CARGO_PKG_VERSION")}}),
        "ping" => json!({}),
        "tools/list" => json!({"tools": list()}),
        "tools/call" => {
            let (text, bad) = match call(m["params"]["name"].as_str().unwrap_or(""), &m["params"]["arguments"], h) {
                Ok(t) => (t, false),
                Err(e) => (e, true),
            };
            json!({"content": [{"type": "text", "text": text}], "isError": bad})
        }
        other => return Some(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": format!("unknown method {other}")}})),
    };
    Some(json!({"jsonrpc": "2.0", "id": id, "result": r}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    struct Doll(Cell<i32>);
    impl Hands for Doll {
        fn volume(&self, to: Option<i32>) -> Option<i32> {
            if let Some(v) = to {
                self.0.set(v);
            }
            Some(self.0.get())
        }
        fn battery(&self) -> Option<(i32, bool)> {
            Some((71, true))
        }
    }

    #[test]
    fn protocol() {
        let d = Doll(Cell::new(30));
        let ask = |method: &str, params: Value| answer(&json!({"jsonrpc": "2.0", "id": 4, "method": method, "params": params}), &d).unwrap();
        assert_eq!(ask("initialize", json!({}))["result"]["protocolVersion"], "2024-11-05");
        let tools = ask("tools/list", json!({}))["result"]["tools"].clone();
        for t in tools.as_array().unwrap() {
            assert!(t["name"].is_string() && t["description"].is_string() && t["inputSchema"]["type"] == "object");
        }
        let r = ask("tools/call", json!({"name": "self.audio_speaker.set_volume", "arguments": {"volume": 140}}));
        assert!(r["result"]["isError"] == false && d.0.get() == 100, "{r}");
        let r = ask("tools/call", json!({"name": "self.get_device_status", "arguments": {}}));
        assert!(r["result"]["content"][0]["text"].as_str().unwrap().contains("71"), "{r}");
        let r = ask("tools/call", json!({"name": "rm", "arguments": {}}));
        assert_eq!(r["result"]["isError"], true);
        assert_eq!(ask("nonsense", json!({}))["error"]["code"], -32601);
        assert!(answer(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}), &d).is_none());
    }
}

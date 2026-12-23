use serde_json::{Value, json};

use super::{Answer, Browser};

/// An app such as Claude, which uses the MCP server with an access token.
pub struct AiApp(Browser);

impl Browser {
    pub fn ai_app(&self, access_token: &str) -> AiApp {
        let access_token = Some(access_token.to_owned());
        AiApp(Self { cookies: Vec::new(), origin: None, access_token, ..self.clone() })
    }
}

impl AiApp {
    pub async fn request(&mut self, method: &str, params: Value) -> Answer {
        let body = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params });
        self.0.post("/mcp", body).await
    }

    /// What the tool returned, or its error message.
    pub async fn call(&mut self, tool: &str, arguments: Value) -> Result<Value, String> {
        let params = json!({ "name": tool, "arguments": arguments });
        let result = &self.request("tools/call", params).await.ok()["result"];
        if result["isError"] == true {
            return Err(result["content"][0]["text"].as_str().unwrap().to_owned());
        }
        Ok(result["structuredContent"].clone())
    }
}

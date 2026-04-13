use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone)]
pub struct AiConfig {
    pub provider: String,
    pub api_key: String,
    pub base_url: Option<String>,
    pub model: String,
    pub max_tokens: u32,
}

#[derive(Serialize, Deserialize)]
pub struct AiRequest {
    pub prompt: String,
    pub context: Option<String>,
    pub action: AiAction,
}

#[derive(Serialize, Deserialize)]
pub enum AiAction {
    Complete,
    Generate,
    Explain,
    Fix,
    Refactor,
    Document,
    Chat,
    Translate,
}

#[derive(Serialize)]
pub struct AiResponse {
    pub content: String,
    pub is_code: bool,
}

const SYSTEM_PROMPT: &str = r#"你是龙语言(Long Language)的AI编程助手。龙语言是一门中文编程语言，主要特点：
- 关键字全部为中文：函数、变量、常量、如果、否则、循环、当、返回、结构、实现、引入、外部、导出
- 类型：整数、小数、字符串、布尔、字符、指针、数组<T>、字典<K,V>
- 布尔值：真/假，空值：空
- 逻辑运算：且/或/非 (也支持 &&/||/!)
- 系统API保持英文原函数名
- 文件扩展名: .long

请用龙语言语法回答用户的编程问题。"#;

pub fn get_api_url(config: &AiConfig) -> String {
    if let Some(url) = &config.base_url {
        if !url.is_empty() {
            return url.clone();
        }
    }
    match config.provider.as_str() {
        "openai" => "https://api.openai.com/v1/chat/completions".into(),
        "deepseek" => "https://api.deepseek.com/v1/chat/completions".into(),
        "wenxin" => "https://aip.baidubce.com/rpc/2.0/ai_custom/v1/wenxinworkshop/chat/completions".into(),
        "tongyi" => "https://dashscope.aliyuncs.com/api/v1/services/aigc/text-generation/generation".into(),
        "spark" => "https://spark-api-open.xf-yun.com/v1/chat/completions".into(),
        _ => "https://api.openai.com/v1/chat/completions".into(),
    }
}

pub fn build_request_body(config: &AiConfig, prompt: &str, context: Option<&str>) -> serde_json::Value {
    let mut messages = vec![
        serde_json::json!({ "role": "system", "content": SYSTEM_PROMPT }),
    ];

    if let Some(ctx) = context {
        messages.push(serde_json::json!({ "role": "user", "content": format!("当前代码上下文:\n```\n{}\n```", ctx) }));
    }

    messages.push(serde_json::json!({ "role": "user", "content": prompt }));

    serde_json::json!({
        "model": config.model,
        "messages": messages,
        "max_tokens": config.max_tokens,
        "temperature": 0.7,
    })
}

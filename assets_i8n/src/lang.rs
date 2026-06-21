/// 支持的语言
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    /// 英文
    En,
    /// 简体中文
    ZhCn,
    /// 繁体中文
    ZhTw,
}

impl Language {
    /// 根据语言代码字符串解析语言
    ///
    /// 支持: "en", "zh-CN", "zh-TW", "zh-cn", "zh-tw", "zh"
    pub fn from_code(code: &str) -> Self {
        match code.to_lowercase().as_str() {
            "en" | "en-us" | "en-gb" => Language::En,
            "zh-tw" | "zh-hk" | "zh-mo" => Language::ZhTw,
            "zh" | "zh-cn" | "zh-sg" | "zh-my" => Language::ZhCn,
            _ => Language::ZhCn, // 默认中文简体
        }
    }

    /// 返回语言的 ISO 代码字符串
    pub fn code(&self) -> &'static str {
        match self {
            Language::En => "en",
            Language::ZhCn => "zh-CN",
            Language::ZhTw => "zh-TW",
        }
    }

    /// 返回语言的显示名称
    pub fn display_name(&self) -> &'static str {
        match self {
            Language::En => "English",
            Language::ZhCn => "简体中文",
            Language::ZhTw => "繁體中文",
        }
    }
}

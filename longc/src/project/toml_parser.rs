use std::collections::HashMap;
use std::path::Path;
use std::fs;

/// A parsed TOML value.
#[derive(Debug, Clone)]
pub enum TomlValue {
    String(String),
    Integer(i64),
    Float(f64),
    Boolean(bool),
    Array(Vec<TomlValue>),
    Table(HashMap<String, TomlValue>),
}

impl TomlValue {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            TomlValue::String(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            TomlValue::Integer(n) => Some(*n),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            TomlValue::Boolean(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_table(&self) -> Option<&HashMap<String, TomlValue>> {
        match self {
            TomlValue::Table(t) => Some(t),
            _ => None,
        }
    }

    pub fn get(&self, key: &str) -> Option<&TomlValue> {
        self.as_table()?.get(key)
    }
}

/// Parsed 龙项目.toml configuration.
#[derive(Debug, Clone)]
pub struct DragonProjectConfig {
    pub root: HashMap<String, TomlValue>,
}

impl DragonProjectConfig {
    /// Load and parse a 龙项目.toml file.
    pub fn load(path: &Path) -> Result<Self, String> {
        let content = fs::read_to_string(path)
            .map_err(|e| format!("无法读取项目文件 {}: {}", path.display(), e))?;
        let root = parse_toml(&content)?;
        Ok(DragonProjectConfig { root })
    }

    pub fn get_section(&self, name: &str) -> Option<&HashMap<String, TomlValue>> {
        self.root.get(name)?.as_table()
    }

    pub fn project_name(&self) -> Option<&str> {
        self.get_section("项目")?.get("名称")?.as_str()
    }

    pub fn project_version(&self) -> Option<&str> {
        self.get_section("项目")?.get("版本")?.as_str()
    }

    pub fn entry_file(&self) -> Option<&str> {
        self.get_section("项目")?.get("入口")?.as_str()
    }

    pub fn target_platform(&self) -> Option<&str> {
        self.get_section("目标")?.get("平台")?.as_str()
    }

    pub fn target_subsystem(&self) -> Option<&str> {
        self.get_section("目标")?.get("子系统")?.as_str()
    }

    pub fn optimization_level(&self) -> Option<i64> {
        self.get_section("构建")?.get("优化等级")?.as_i64()
    }

    pub fn debug_info(&self) -> Option<bool> {
        self.get_section("构建")?.get("调试信息")?.as_bool()
    }

    pub fn dependencies(&self) -> Option<&HashMap<String, TomlValue>> {
        self.get_section("依赖")
    }
}

// ---------------------------------------------------------------------------
// Simple TOML parser (supports tables, strings, ints, floats, bools, arrays)
// ---------------------------------------------------------------------------

struct TomlParser {
    chars: Vec<char>,
    pos: usize,
}

pub fn parse_toml(input: &str) -> Result<HashMap<String, TomlValue>, String> {
    let mut parser = TomlParser {
        chars: input.chars().collect(),
        pos: 0,
    };
    parser.parse_document()
}

impl TomlParser {
    fn parse_document(&mut self) -> Result<HashMap<String, TomlValue>, String> {
        let mut root: HashMap<String, TomlValue> = HashMap::new();
        let mut current_section: Option<String> = None;

        while self.pos < self.chars.len() {
            self.skip_whitespace_and_newlines();
            if self.pos >= self.chars.len() {
                break;
            }

            let ch = self.chars[self.pos];

            if ch == '#' {
                self.skip_comment();
                continue;
            }

            if ch == '[' {
                let section = self.parse_section_header()?;
                if !root.contains_key(&section) {
                    root.insert(section.clone(), TomlValue::Table(HashMap::new()));
                }
                current_section = Some(section);
                continue;
            }

            if ch == '\n' || ch == '\r' {
                self.pos += 1;
                continue;
            }

            let (key, value) = self.parse_key_value()?;

            if let Some(ref section) = current_section {
                if let Some(TomlValue::Table(ref mut table)) = root.get_mut(section) {
                    table.insert(key, value);
                }
            } else {
                root.insert(key, value);
            }
        }

        Ok(root)
    }

    fn parse_section_header(&mut self) -> Result<String, String> {
        self.expect('[')?;
        self.skip_spaces();
        let name = self.parse_key_name()?;
        self.skip_spaces();
        self.expect(']')?;
        self.skip_to_newline();
        Ok(name)
    }

    fn parse_key_value(&mut self) -> Result<(String, TomlValue), String> {
        let key = self.parse_key_name()?;
        self.skip_spaces();
        self.expect('=')?;
        self.skip_spaces();
        let value = self.parse_value()?;
        self.skip_to_newline();
        Ok((key, value))
    }

    fn parse_key_name(&mut self) -> Result<String, String> {
        if self.pos < self.chars.len() && self.chars[self.pos] == '"' {
            return self.parse_string();
        }

        let start = self.pos;
        while self.pos < self.chars.len() {
            let ch = self.chars[self.pos];
            if ch.is_alphanumeric() || ch == '_' || ch == '-' || ch == '.' || ch > '\x7F' {
                self.pos += 1;
            } else {
                break;
            }
        }

        if self.pos == start {
            return Err(format!("期望键名，在位置 {}", self.pos));
        }

        Ok(self.chars[start..self.pos].iter().collect())
    }

    fn parse_value(&mut self) -> Result<TomlValue, String> {
        if self.pos >= self.chars.len() {
            return Err("意外结束".into());
        }

        let ch = self.chars[self.pos];

        if ch == '"' {
            return self.parse_string().map(TomlValue::String);
        }

        if ch == '[' {
            return self.parse_array();
        }

        if ch == 't' || ch == 'f' {
            return self.parse_bool();
        }

        if ch == '-' || ch == '+' || ch.is_ascii_digit() {
            return self.parse_number();
        }

        // Try Chinese true/false
        let remaining: String = self.chars[self.pos..].iter().take(2).collect();
        if remaining.starts_with('真') {
            self.pos += 1;
            return Ok(TomlValue::Boolean(true));
        }
        if remaining.starts_with('假') {
            self.pos += 1;
            return Ok(TomlValue::Boolean(false));
        }

        Err(format!("无法解析值，在位置 {} (字符 '{}')", self.pos, ch))
    }

    fn parse_string(&mut self) -> Result<String, String> {
        self.expect('"')?;
        let mut result = String::new();

        while self.pos < self.chars.len() {
            let ch = self.chars[self.pos];
            self.pos += 1;

            if ch == '"' {
                return Ok(result);
            }

            if ch == '\\' {
                if self.pos >= self.chars.len() {
                    return Err("字符串中意外结束".into());
                }
                let esc = self.chars[self.pos];
                self.pos += 1;
                match esc {
                    'n' => result.push('\n'),
                    'r' => result.push('\r'),
                    't' => result.push('\t'),
                    '\\' => result.push('\\'),
                    '"' => result.push('"'),
                    _ => {
                        result.push('\\');
                        result.push(esc);
                    }
                }
            } else {
                result.push(ch);
            }
        }

        Err("未终止的字符串".into())
    }

    fn parse_number(&mut self) -> Result<TomlValue, String> {
        let start = self.pos;
        let mut is_float = false;

        if self.pos < self.chars.len() && (self.chars[self.pos] == '-' || self.chars[self.pos] == '+') {
            self.pos += 1;
        }

        while self.pos < self.chars.len() {
            let ch = self.chars[self.pos];
            if ch.is_ascii_digit() {
                self.pos += 1;
            } else if ch == '.' && !is_float {
                is_float = true;
                self.pos += 1;
            } else if ch == 'e' || ch == 'E' {
                is_float = true;
                self.pos += 1;
                if self.pos < self.chars.len()
                    && (self.chars[self.pos] == '+' || self.chars[self.pos] == '-')
                {
                    self.pos += 1;
                }
            } else if ch == '_' {
                self.pos += 1; // TOML allows _ in numbers
            } else {
                break;
            }
        }

        let num_str: String = self.chars[start..self.pos]
            .iter()
            .filter(|c| **c != '_')
            .collect();

        if is_float {
            num_str
                .parse::<f64>()
                .map(TomlValue::Float)
                .map_err(|e| format!("无效小数 '{}': {}", num_str, e))
        } else {
            num_str
                .parse::<i64>()
                .map(TomlValue::Integer)
                .map_err(|e| format!("无效整数 '{}': {}", num_str, e))
        }
    }

    fn parse_bool(&mut self) -> Result<TomlValue, String> {
        if self.try_consume("true") {
            Ok(TomlValue::Boolean(true))
        } else if self.try_consume("false") {
            Ok(TomlValue::Boolean(false))
        } else {
            Err(format!("期望布尔值，在位置 {}", self.pos))
        }
    }

    fn parse_array(&mut self) -> Result<TomlValue, String> {
        self.expect('[')?;
        let mut items = Vec::new();

        loop {
            self.skip_whitespace_and_newlines();
            if self.pos >= self.chars.len() {
                return Err("未终止的数组".into());
            }
            if self.chars[self.pos] == ']' {
                self.pos += 1;
                break;
            }

            if self.chars[self.pos] == '#' {
                self.skip_comment();
                continue;
            }

            let val = self.parse_value()?;
            items.push(val);

            self.skip_whitespace_and_newlines();
            if self.pos < self.chars.len() && self.chars[self.pos] == ',' {
                self.pos += 1;
            }
        }

        Ok(TomlValue::Array(items))
    }

    // -----------------------------------------------------------------------
    // Utility methods
    // -----------------------------------------------------------------------

    fn expect(&mut self, expected: char) -> Result<(), String> {
        if self.pos >= self.chars.len() {
            return Err(format!("期望 '{}' 但已到末尾", expected));
        }
        if self.chars[self.pos] != expected {
            return Err(format!(
                "期望 '{}' 但得到 '{}' 在位置 {}",
                expected, self.chars[self.pos], self.pos
            ));
        }
        self.pos += 1;
        Ok(())
    }

    fn try_consume(&mut self, s: &str) -> bool {
        let chars: Vec<char> = s.chars().collect();
        if self.pos + chars.len() > self.chars.len() {
            return false;
        }
        for (i, &c) in chars.iter().enumerate() {
            if self.chars[self.pos + i] != c {
                return false;
            }
        }
        self.pos += chars.len();
        true
    }

    fn skip_spaces(&mut self) {
        while self.pos < self.chars.len() && (self.chars[self.pos] == ' ' || self.chars[self.pos] == '\t') {
            self.pos += 1;
        }
    }

    fn skip_whitespace_and_newlines(&mut self) {
        while self.pos < self.chars.len() {
            let ch = self.chars[self.pos];
            if ch == ' ' || ch == '\t' || ch == '\n' || ch == '\r' {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn skip_comment(&mut self) {
        while self.pos < self.chars.len() && self.chars[self.pos] != '\n' {
            self.pos += 1;
        }
    }

    fn skip_to_newline(&mut self) {
        while self.pos < self.chars.len() {
            let ch = self.chars[self.pos];
            if ch == '\n' || ch == '\r' {
                break;
            }
            if ch == '#' {
                self.skip_comment();
                return;
            }
            self.pos += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_basic_toml() {
        let input = r#"
[项目]
名称 = "我的应用"
版本 = "1.0.0"
入口 = "源码/主程序.long"

[目标]
平台 = "x86_64-windows"
子系统 = "console"

[构建]
优化等级 = 2
调试信息 = false

[依赖]
标准库 = "1.0"
"#;
        let result = parse_toml(input).unwrap();

        let project = result.get("项目").unwrap().as_table().unwrap();
        assert_eq!(project.get("名称").unwrap().as_str().unwrap(), "我的应用");
        assert_eq!(project.get("版本").unwrap().as_str().unwrap(), "1.0.0");

        let target = result.get("目标").unwrap().as_table().unwrap();
        assert_eq!(target.get("平台").unwrap().as_str().unwrap(), "x86_64-windows");

        let build = result.get("构建").unwrap().as_table().unwrap();
        assert_eq!(build.get("优化等级").unwrap().as_i64().unwrap(), 2);
        assert_eq!(build.get("调试信息").unwrap().as_bool().unwrap(), false);
    }

    #[test]
    fn test_array_values() {
        let input = r#"
[项目]
标签 = ["编译器", "龙语言", "中文编程"]
"#;
        let result = parse_toml(input).unwrap();
        let project = result.get("项目").unwrap().as_table().unwrap();
        if let TomlValue::Array(arr) = project.get("标签").unwrap() {
            assert_eq!(arr.len(), 3);
            assert_eq!(arr[0].as_str().unwrap(), "编译器");
        } else {
            panic!("Expected array");
        }
    }

    #[test]
    fn test_dragon_project_config() {
        let input = r#"
[项目]
名称 = "测试项目"
版本 = "0.1.0"
入口 = "源码/主程序.long"

[目标]
平台 = "x86_64-windows"
子系统 = "windows"

[构建]
优化等级 = 0
调试信息 = true
"#;
        let root = parse_toml(input).unwrap();
        let config = DragonProjectConfig { root };

        assert_eq!(config.project_name().unwrap(), "测试项目");
        assert_eq!(config.project_version().unwrap(), "0.1.0");
        assert_eq!(config.entry_file().unwrap(), "源码/主程序.long");
        assert_eq!(config.target_platform().unwrap(), "x86_64-windows");
        assert_eq!(config.target_subsystem().unwrap(), "windows");
        assert_eq!(config.optimization_level().unwrap(), 0);
        assert_eq!(config.debug_info().unwrap(), true);
    }
}

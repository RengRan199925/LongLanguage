pub mod toml_parser;

use std::path::Path;

#[derive(Debug, Clone)]
pub struct ProjectConfig {
    pub name: String,
    pub version: String,
    pub project_type: String,
    pub entry: String,
    pub target_platform: String,
    pub subsystem: String,
    pub optimization_level: u8,
    pub debug_info: bool,
}

impl ProjectConfig {
    pub fn default_config() -> Self {
        ProjectConfig {
            name: "untitled".into(),
            version: "0.1.0".into(),
            project_type: "win-控制台-x64".into(),
            entry: "源码/主程序.long".into(),
            target_platform: "x86_64-windows".into(),
            subsystem: "console".into(),
            optimization_level: 0,
            debug_info: true,
        }
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        let toml_path = path.join("龙项目.toml");
        if !toml_path.exists() {
            return Ok(Self::default_config());
        }

        let config = toml_parser::DragonProjectConfig::load(&toml_path)?;
        let default = Self::default_config();

        Ok(ProjectConfig {
            name: config.project_name().unwrap_or(&default.name).to_string(),
            version: config.project_version().unwrap_or(&default.version).to_string(),
            project_type: default.project_type,
            entry: config.entry_file().unwrap_or(&default.entry).to_string(),
            target_platform: config.target_platform().unwrap_or(&default.target_platform).to_string(),
            subsystem: config.target_subsystem().unwrap_or(&default.subsystem).to_string(),
            optimization_level: config.optimization_level().unwrap_or(default.optimization_level as i64) as u8,
            debug_info: config.debug_info().unwrap_or(default.debug_info),
        })
    }
}

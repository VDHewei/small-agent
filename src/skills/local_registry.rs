//! # 本地技能注册服务 (Local Skill Registry)
//!
//! 提供基于 `.skill_registry` 目录的本地技能注册服务（local_skill_registry）。
//! 管理技能定义的 CRUD、脚本文件的存取、以及目录结构的初始化维护。
//!
//! ## 目录结构
//!
//! ```text
//! .skill_registry/
//!   ├── skills/          # 技能定义文件（.json / .yaml）
//!   ├── scripts/         # 脚本文件（.lua / .py / .js）
//!   └── index.json       # 注册清单（可选缓存）
//! ```
//!
//! ## 使用方式
//!
//! ```rust,ignore
//! let registry = LocalSkillRegistry::open()?;
//! registry.init_default_structure()?;
//!
//! let all = registry.list_skills()?;
//! registry.register_skill(skill_def)?;
//! registry.sync_into(&mut skill_registry)?;
//! ```

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tracing::{info, warn};

use super::SkillDef;

// ================================================================
// 常量
// ================================================================

/// 默认的本地注册表根目录名称
pub const DEFAULT_REGISTRY_DIR: &str = ".skill_registry";

/// 技能定义文件存放的子目录
pub const SKILLS_SUBDIR: &str = "skills";

/// 脚本文件存放的子目录
pub const SCRIPTS_SUBDIR: &str = "scripts";

/// 注册清单文件名
pub const INDEX_FILE: &str = "index.json";

// ================================================================
// 注册清单
// ================================================================

/// 本地注册索引 —— 记录已注册的所有技能摘要
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RegistryIndex {
    /// 技能 ID -> 相对路径映射
    pub entries: HashMap<String, IndexEntry>,
}

/// 注册索引条目
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndexEntry {
    /// 技能定义文件路径（相对于 skills/ 目录）
    pub file: String,
    /// 技能名称（命令）
    pub name: String,
    /// 技能版本
    pub version: String,
    /// 是否为系统内置
    pub is_system: bool,
}

// ================================================================
// LocalSkillRegistry
// ================================================================

/// 本地技能注册服务
///
/// 将 `.skill_registry` 目录作为本地 registry 存储后端，
/// 提供完整的技能定义管理、脚本管理和注册同步能力。
#[derive(Debug, Clone)]
pub struct LocalSkillRegistry {
    /// 注册表根目录（默认为项目根下的 `.skill_registry`）
    root: PathBuf,
}

impl LocalSkillRegistry {
    // -----------------------------------------------------------
    // 构造与初始化
    // -----------------------------------------------------------

    /// 使用默认根目录 `.skill_registry` 打开本地注册表
    ///
    /// 如果目录不存在，**不会**自动创建 —— 调用方应先行调用
    /// [`init_default_structure`](Self::init_default_structure) 或
    /// [`ensure_dirs`](Self::ensure_dirs)。
    pub fn open() -> Self {
        Self {
            root: PathBuf::from(DEFAULT_REGISTRY_DIR),
        }
    }

    /// 使用指定的根目录打开本地注册表
    pub fn open_at<P: Into<PathBuf>>(root: P) -> Self {
        Self { root: root.into() }
    }

    /// 创建注册表目录结构并返回自身
    ///
    /// 等价于 `LocalSkillRegistry::open()` 后调用 `ensure_dirs()`。
    pub fn init() -> anyhow::Result<Self> {
        let reg = Self::open();
        reg.ensure_dirs()?;
        Ok(reg)
    }

    /// 在给定根目录初始化注册表并返回自身
    pub fn init_at<P: Into<PathBuf>>(root: P) -> anyhow::Result<Self> {
        let reg = Self::open_at(root);
        reg.ensure_dirs()?;
        Ok(reg)
    }

    // -----------------------------------------------------------
    // 目录管理
    // -----------------------------------------------------------

    /// 确保所有子目录存在，不存在则创建
    pub fn ensure_dirs(&self) -> anyhow::Result<()> {
        for sub in [SKILLS_SUBDIR, SCRIPTS_SUBDIR] {
            let dir = self.root.join(sub);
            if !dir.exists() {
                fs::create_dir_all(&dir)
                    .map_err(|e| anyhow::anyhow!("无法创建目录 {:?}: {}", dir, e))?;
                info!("本地注册表目录已创建: {:?}", dir);
            }
        }
        // 确保 index.json 存在
        let index_path = self.root.join(INDEX_FILE);
        if !index_path.exists() {
            let index = RegistryIndex::default();
            let content = serde_json::to_string_pretty(&index)?;
            fs::write(&index_path, &content)
                .map_err(|e| anyhow::anyhow!("无法创建索引文件 {:?}: {}", index_path, e))?;
            info!("本地注册索引已创建: {:?}", index_path);
        }
        Ok(())
    }

    /// 创建完整的默认技能示例目录结构（含示例技能）
    pub fn init_default_structure(&self) -> anyhow::Result<()> {
        self.ensure_dirs()?;

        // 创建示例脚本
        let example_script = r#"-- hello.lua — 本地注册表示例脚本
return "你好，世界！来自 .skill_registry 本地服务。"
"#;
        let script_path = self.scripts_dir().join("hello.lua");
        if !script_path.exists() {
            fs::write(&script_path, example_script)
                .map_err(|e| anyhow::anyhow!("写入示例脚本失败: {}", e))?;
            info!("示例脚本已创建: {:?}", script_path);
        }

        // 创建示例技能定义
        let example_skill = SkillDef {
            id: "local_hello".to_string(),
            name: "/local_hello".to_string(),
            display_name: "本地问候".to_string(),
            description: "来自 local_skill_registry 的示例技能".to_string(),
            version: "1.0.0".to_string(),
            author: Some("local_skill_registry".to_string()),
            script: Some("hello.lua".to_string()),
            script_lang: Some("lua".to_string()),
            triggers: vec!["本地问候".to_string(), "local_hello".to_string()],
            is_system: false,
            is_favorite: false,
            dependencies: vec![],
        };
        self.save_skill_def(&example_skill)?;

        // 更新索引
        self.update_index_entry(&example_skill)?;

        info!(
            "本地注册表初始化完成: root={:?}, skills={}, scripts={}",
            self.root,
            self.skills_dir().display(),
            self.scripts_dir().display(),
        );
        Ok(())
    }

    // -----------------------------------------------------------
    // 路径访问器
    // -----------------------------------------------------------

    /// 注册表根目录
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// 技能定义文件目录：`<root>/skills/`
    pub fn skills_dir(&self) -> PathBuf {
        self.root.join(SKILLS_SUBDIR)
    }

    /// 脚本文件目录：`<root>/scripts/`
    pub fn scripts_dir(&self) -> PathBuf {
        self.root.join(SCRIPTS_SUBDIR)
    }

    /// 索引文件路径：`<root>/index.json`
    pub fn index_path(&self) -> PathBuf {
        self.root.join(INDEX_FILE)
    }

    /// 返回技能定义文件的完整路径
    fn skill_file_path(&self, skill_id: &str) -> PathBuf {
        self.skills_dir().join(format!("{}.json", skill_id))
    }

    // -----------------------------------------------------------
    // 技能 CRUD
    // -----------------------------------------------------------

    /// 列出注册表中所有技能定义
    pub fn list_skills(&self) -> anyhow::Result<Vec<SkillDef>> {
        let skills_dir = self.skills_dir();
        if !skills_dir.exists() {
            return Ok(vec![]);
        }

        let mut skills = Vec::new();
        let pattern = skills_dir.join("*.json");
        for entry in glob::glob(&pattern.to_string_lossy())
            .map_err(|e| anyhow::anyhow!("扫描技能目录失败: {}", e))?
        {
            match entry {
                Ok(path) => {
                    match Self::load_skill_file(&path) {
                        Ok(skill) => skills.push(skill),
                        Err(e) => warn!("跳过无效的技能文件 {:?}: {}", path, e),
                    }
                }
                Err(e) => warn!("读取目录条目失败: {}", e),
            }
        }
        Ok(skills)
    }

    /// 获取指定 ID 的技能定义
    pub fn get_skill(&self, skill_id: &str) -> anyhow::Result<Option<SkillDef>> {
        let path = self.skill_file_path(skill_id);
        if !path.exists() {
            return Ok(None);
        }
        Self::load_skill_file(&path).map(Some)
    }

    /// 注册（写入）一个技能定义到本地注册表
    ///
    /// 如果已存在同 ID 的技能会被覆盖，同时更新注册索引。
    pub fn register_skill(&self, skill: &SkillDef) -> anyhow::Result<()> {
        self.save_skill_def(skill)?;
        self.update_index_entry(skill)?;
        info!("技能已注册到本地注册表: {} ({})", skill.name, skill.id);
        Ok(())
    }

    /// 从注册表中移除指定 ID 的技能
    ///
    /// 同时删除技能定义文件和索引条目。**不会**删除引用的脚本文件。
    pub fn unregister_skill(&self, skill_id: &str) -> anyhow::Result<bool> {
        let path = self.skill_file_path(skill_id);
        if !path.exists() {
            return Ok(false);
        }
        fs::remove_file(&path)
            .map_err(|e| anyhow::anyhow!("删除技能文件 {:?} 失败: {}", path, e))?;
        self.remove_index_entry(skill_id)?;
        info!("技能已从本地注册表移除: {}", skill_id);
        Ok(true)
    }

    /// 将技能定义保存为 JSON 文件
    fn save_skill_def(&self, skill: &SkillDef) -> anyhow::Result<()> {
        self.ensure_dirs()?;
        let path = self.skill_file_path(&skill.id);
        let content = serde_json::to_string_pretty(skill)
            .map_err(|e| anyhow::anyhow!("序列化技能定义失败: {}", e))?;
        fs::write(&path, &content)
            .map_err(|e| anyhow::anyhow!("写入技能文件 {:?} 失败: {}", path, e))?;
        Ok(())
    }

    /// 从文件加载技能定义（JSON 或 YAML）
    fn load_skill_file(path: &Path) -> anyhow::Result<SkillDef> {
        let content = fs::read_to_string(path)
            .map_err(|e| anyhow::anyhow!("读取文件 {:?} 失败: {}", path, e))?;

        if let Ok(skill) = serde_json::from_str::<SkillDef>(&content) {
            return Ok(skill);
        }
        if let Ok(skill) = serde_yaml::from_str::<SkillDef>(&content) {
            return Ok(skill);
        }
        anyhow::bail!("无法解析技能文件 {:?}（不是有效的 JSON 或 YAML）", path)
    }

    // -----------------------------------------------------------
    // 脚本管理
    // -----------------------------------------------------------

    /// 将脚本内容保存到注册表的 `scripts/` 目录
    ///
    /// `name` 为文件名（不含路径，如 `"hello.lua"`），
    /// 返回保存后的完整路径。
    pub fn save_script(&self, name: &str, content: &str) -> anyhow::Result<PathBuf> {
        self.ensure_dirs()?;
        let path = self.scripts_dir().join(name);
        fs::write(&path, content)
            .map_err(|e| anyhow::anyhow!("写入脚本 {:?} 失败: {}", path, e))?;
        info!("脚本已保存到本地注册表: {:?}", path);
        Ok(path)
    }

    /// 读取注册表中指定脚本的完整内容
    pub fn load_script(&self, name: &str) -> anyhow::Result<String> {
        let path = self.scripts_dir().join(name);
        if !path.exists() {
            anyhow::bail!("脚本文件不存在: {:?}", path);
        }
        fs::read_to_string(&path)
            .map_err(|e| anyhow::anyhow!("读取脚本 {:?} 失败: {}", path, e))
    }

    /// 列出注册表中所有脚本文件
    pub fn list_scripts(&self) -> anyhow::Result<Vec<PathBuf>> {
        let scripts_dir = self.scripts_dir();
        if !scripts_dir.exists() {
            return Ok(vec![]);
        }
        let mut scripts = Vec::new();
        for entry in fs::read_dir(&scripts_dir)
            .map_err(|e| anyhow::anyhow!("读取脚本目录 {:?} 失败: {}", scripts_dir, e))?
        {
            let entry = entry.map_err(|e| anyhow::anyhow!("读取目录条目失败: {}", e))?;
            let path = entry.path();
            if path.is_file() {
                scripts.push(path);
            }
        }
        scripts.sort();
        Ok(scripts)
    }

    // -----------------------------------------------------------
    // 注册索引管理
    // -----------------------------------------------------------

    /// 读取当前索引
    fn read_index(&self) -> anyhow::Result<RegistryIndex> {
        let path = self.index_path();
        if !path.exists() {
            return Ok(RegistryIndex::default());
        }
        let content = fs::read_to_string(&path)
            .map_err(|e| anyhow::anyhow!("读取索引文件 {:?} 失败: {}", path, e))?;
        if content.trim().is_empty() {
            return Ok(RegistryIndex::default());
        }
        serde_json::from_str(&content)
            .map_err(|e| anyhow::anyhow!("解析索引文件 {:?} 失败: {}", path, e))
    }

    /// 写回索引
    fn write_index(&self, index: &RegistryIndex) -> anyhow::Result<()> {
        let path = self.index_path();
        let content = serde_json::to_string_pretty(index)
            .map_err(|e| anyhow::anyhow!("序列化索引失败: {}", e))?;
        fs::write(&path, &content)
            .map_err(|e| anyhow::anyhow!("写入索引文件 {:?} 失败: {}", path, e))?;
        Ok(())
    }

    /// 更新索引中的单个条目
    fn update_index_entry(&self, skill: &SkillDef) -> anyhow::Result<()> {
        let mut index = self.read_index()?;
        index.entries.insert(skill.id.clone(), IndexEntry {
            file: format!("{}.json", skill.id),
            name: skill.name.clone(),
            version: skill.version.clone(),
            is_system: skill.is_system,
        });
        self.write_index(&index)
    }

    /// 从索引中移除指定 ID 的条目
    fn remove_index_entry(&self, skill_id: &str) -> anyhow::Result<()> {
        let mut index = self.read_index()?;
        index.entries.remove(skill_id);
        self.write_index(&index)
    }

    // -----------------------------------------------------------
    // 与内存 SkillRegistry 同步
    // -----------------------------------------------------------

    /// 将本地注册表中的所有技能加载到内存 [`SkillRegistry`] 中
    ///
    /// 这是连接 `local_skill_registry` 服务与运行时 `SkillRegistry` 的核心方法。
    pub fn sync_into(&self, target: &mut super::SkillRegistry) -> anyhow::Result<usize> {
        let skills = self.list_skills()?;
        let count = skills.len();
        for skill in skills {
            let name = skill.name.clone();
            target.register(skill);
            info!("local_skill_registry -> SkillRegistry: {}", name);
        }
        Ok(count)
    }

    /// 从内存 [`SkillRegistry`] 将指定技能同步回本地注册表
    pub fn sync_from(&self, source: &super::SkillRegistry) -> anyhow::Result<usize> {
        let mut count = 0;
        for skill in source.all_skills() {
            self.register_skill(skill)?;
            count += 1;
        }
        Ok(count)
    }

    /// 获取注册表中的技能数量（通过索引快速获取）
    pub fn skill_count(&self) -> anyhow::Result<usize> {
        let index = self.read_index()?;
        Ok(index.entries.len())
    }
}

// ================================================================
// 单元测试
// ================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn create_test_registry() -> (LocalSkillRegistry, TempDir) {
        let dir = TempDir::new().unwrap();
        let reg = LocalSkillRegistry::open_at(dir.path().join(DEFAULT_REGISTRY_DIR));
        reg.init_default_structure().unwrap();
        (reg, dir)
    }

    #[test]
    fn test_init_creates_dirs() {
        let (reg, _dir) = create_test_registry();
        assert!(reg.skills_dir().exists());
        assert!(reg.scripts_dir().exists());
        assert!(reg.index_path().exists());
    }

    #[test]
    fn test_register_and_get_skill() {
        let (reg, _dir) = create_test_registry();
        let skill = SkillDef {
            id: "test_1".to_string(),
            name: "/test".to_string(),
            display_name: "测试技能".to_string(),
            description: "用于单元测试".to_string(),
            version: "0.1.0".to_string(),
            author: Some("tester".to_string()),
            script: None,
            script_lang: None,
            triggers: vec!["测试".to_string()],
            is_system: false,
            is_favorite: false,
            dependencies: vec![],
        };

        reg.register_skill(&skill).unwrap();
        let loaded = reg.get_skill("test_1").unwrap().expect("技能应存在");
        assert_eq!(loaded.name, "/test");
        assert_eq!(loaded.version, "0.1.0");
    }

    #[test]
    fn test_unregister_skill() {
        let (reg, _dir) = create_test_registry();
        let skill = SkillDef {
            id: "to_remove".to_string(),
            name: "/remove_me".to_string(),
            display_name: "待移除".to_string(),
            description: "将被删除".to_string(),
            version: "1.0.0".to_string(),
            author: None,
            script: None,
            script_lang: None,
            triggers: vec![],
            is_system: false,
            is_favorite: false,
            dependencies: vec![],
        };

        reg.register_skill(&skill).unwrap();
        assert!(reg.get_skill("to_remove").unwrap().is_some());

        let removed = reg.unregister_skill("to_remove").unwrap();
        assert!(removed);
        assert!(reg.get_skill("to_remove").unwrap().is_none());
    }

    #[test]
    fn test_unregister_nonexistent() {
        let (reg, _dir) = create_test_registry();
        let removed = reg.unregister_skill("does_not_exist").unwrap();
        assert!(!removed);
    }

    #[test]
    fn test_list_skills() {
        let (reg, _dir) = create_test_registry();
        // init_default_structure 创建了一个 local_hello 技能
        let skills = reg.list_skills().unwrap();
        assert!(!skills.is_empty());
        assert!(skills.iter().any(|s| s.id == "local_hello"));
    }

    #[test]
    fn test_script_management() {
        let (reg, _dir) = create_test_registry();
        let script_content = "print('hello')";
        let path = reg.save_script("test.lua", script_content).unwrap();
        assert!(path.exists());

        let loaded = reg.load_script("test.lua").unwrap();
        assert_eq!(loaded, script_content);

        let scripts = reg.list_scripts().unwrap();
        assert!(scripts.iter().any(|p| p.file_name().unwrap() == "test.lua"));
    }

    #[test]
    fn test_sync_into_skill_registry() {
        let (reg, _dir) = create_test_registry();
        let mut target = crate::skills::SkillRegistry::new();
        let count = reg.sync_into(&mut target).unwrap();
        assert!(count > 0);
        assert!(target.get("/local_hello").is_some());
    }

    #[test]
    fn test_sync_from_skill_registry() {
        let temp_dir = TempDir::new().unwrap();
        let reg = LocalSkillRegistry::open_at(temp_dir.path().join(DEFAULT_REGISTRY_DIR));
        reg.ensure_dirs().unwrap();

        let mut source = crate::skills::SkillRegistry::new();
        source.register(SkillDef {
            id: "sync_test".to_string(),
            name: "/sync_test".to_string(),
            display_name: "同步测试".to_string(),
            description: "测试 sync_from".to_string(),
            version: "2.0.0".to_string(),
            author: Some("sync".to_string()),
            script: None,
            script_lang: None,
            triggers: vec!["同步".to_string()],
            is_system: false,
            is_favorite: false,
            dependencies: vec![],
        });

        let count = reg.sync_from(&source).unwrap();
        assert_eq!(count, 1);
        assert!(reg.get_skill("sync_test").unwrap().is_some());
    }

    #[test]
    fn test_index_tracking() {
        let (reg, _dir) = create_test_registry();
        let initial_count = reg.skill_count().unwrap();

        let skill = SkillDef {
            id: "indexed_skill".to_string(),
            name: "/indexed".to_string(),
            display_name: "索引追踪".to_string(),
            description: "测试索引追踪".to_string(),
            version: "1.0.0".to_string(),
            author: None,
            script: None,
            script_lang: None,
            triggers: vec![],
            is_system: false,
            is_favorite: false,
            dependencies: vec![],
        };
        reg.register_skill(&skill).unwrap();
        assert_eq!(reg.skill_count().unwrap(), initial_count + 1);

        reg.unregister_skill("indexed_skill").unwrap();
        assert_eq!(reg.skill_count().unwrap(), initial_count);
    }

    #[test]
    fn test_open_at_custom_path() {
        let temp_dir = TempDir::new().unwrap();
        let custom = temp_dir.path().join("custom_registry");
        let reg = LocalSkillRegistry::init_at(&custom).unwrap();
        assert!(custom.join("skills").exists());
        assert!(custom.join("scripts").exists());
        assert!(custom.join("index.json").exists());
        assert_eq!(reg.root(), custom);
    }
}

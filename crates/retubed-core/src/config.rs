use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Supported {
    pub game: GameSpec,
    pub rewind: RewindSpec,
    pub patch: PatchSpec,
    #[serde(default)]
    pub roslyn: Option<serde_json::Value>,
    #[serde(default)]
    pub generators: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct GameSpec {
    pub package: String,
    pub build: String,
    pub version_name: String,
    pub apk_sha256: String,
    pub apk_size: u64,
    pub unpack: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RewindSpec {
    pub version: String,
    pub commit: String,
    #[serde(default)]
    pub license: Option<String>,
    pub release_asset: String,
    pub asset_size: u64,
    pub asset_sha256: String,
    pub exe: String,
    pub exe_sha256: String,
    pub folder_digest: String,
    pub args: Vec<String>,
    pub groups: Vec<Vec<String>>,
    pub stubs: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PatchSpec {
    #[serde(default)]
    pub about: Option<String>,
    pub guided_order: Vec<String>,
}

impl Supported {
    pub fn load(path: &Path) -> Result<Self> {
        let text = fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
        serde_json::from_str(&text).with_context(|| format!("parse {}", path.display()))
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AssembliesDesc {
    #[serde(default)]
    pub about: Option<String>,
    #[serde(default)]
    pub unity: Option<String>,
    pub defines: Vec<String>,
    pub options: Vec<String>,
    pub assemblies: Vec<AssemblyEntry>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AssemblyEntry {
    pub name: String,
    #[serde(default)]
    pub generators: Vec<String>,
    #[serde(default)]
    pub references: Vec<String>,
    #[serde(default)]
    pub dir: Option<String>,
    #[serde(default)]
    pub repo_dir: Option<String>,
    #[serde(default)]
    pub defines_add: Vec<String>,
    #[serde(default)]
    pub defines_remove: Vec<String>,
    #[serde(default)]
    pub options_add: Vec<String>,
    #[serde(default)]
    pub options_remove: Vec<String>,
}

impl AssembliesDesc {
    pub fn load(path: &Path) -> Result<Self> {
        let text = fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
        serde_json::from_str(&text).with_context(|| format!("parse {}", path.display()))
    }

    pub fn by_name(&self) -> BTreeMap<&str, &AssemblyEntry> {
        self.assemblies.iter().map(|a| (a.name.as_str(), a)).collect()
    }

    pub fn order(&self) -> Vec<&str> {
        self.assemblies.iter().map(|a| a.name.as_str()).collect()
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct ToolsJson {
    #[serde(default)]
    pub rewind: Option<String>,
    #[serde(default)]
    pub roslyn: Option<String>,
    #[serde(default)]
    pub unity_packages: Option<String>,
    #[serde(default)]
    pub netstandard: Vec<String>,
}

impl ToolsJson {
    pub fn load(path: &Path) -> Result<Self> {
        let text = fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
        serde_json::from_str(&text).with_context(|| format!("parse {}", path.display()))
    }
}

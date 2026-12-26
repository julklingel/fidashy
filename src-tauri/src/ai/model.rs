use serde::Serialize;

/// The models, and what this computer can do with them.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiStatus {
    /// From small to large.
    pub models: Vec<ModelStatus>,
    /// Id of the model that does the work. Nothing if none is installed.
    pub chosen: Option<String>,
    /// Id of the model that suits this computer best. Nothing if it is too small for all of them.
    pub recommended: Option<String>,
    /// Memory of this computer in bytes.
    pub memory: u64,
    /// Whether a graphics chip runs the model, which is many times faster.
    pub is_accelerated: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelStatus {
    pub id: String,
    pub name: String,
    /// What it is good for, in one sentence.
    pub description: String,
    pub is_installed: bool,
    /// Size of the file in bytes.
    pub size: u64,
    /// Bytes that are already here from a download that was stopped.
    pub downloaded: u64,
    /// Memory that the model takes while it runs, in bytes.
    pub needed_memory: u64,
    pub fit: Fit,
}

/// How well a model runs on this computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Fit {
    Good,
    /// There is enough memory, but answers take long without a graphics chip.
    Slow,
    /// Other apps would not have enough memory left.
    TooLarge,
}

/// How far something is. The unit depends on what it is.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Progress {
    pub done: u64,
    pub total: u64,
}

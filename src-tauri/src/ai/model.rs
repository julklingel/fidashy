use serde::Serialize;

/// The model file, and whether this computer can run it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelStatus {
    pub name: String,
    pub is_installed: bool,
    /// Size of the file in bytes.
    pub size: u64,
    /// Bytes that are already here from a download that was stopped.
    pub downloaded: u64,
    /// Memory that the model takes while it runs, in bytes.
    pub needed_memory: u64,
    /// Memory of this computer in bytes.
    pub memory: u64,
    /// Whether other apps still have enough memory while the model runs.
    pub has_enough_memory: bool,
}

/// How far something is. The unit depends on what it is.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Progress {
    pub done: u64,
    pub total: u64,
}

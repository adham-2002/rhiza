use serde::{Deserialize, Serialize};

/// What a clone review says will happen to one repository, before anything is written.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub enum CloneRowState {
    /// The folder does not exist: a plain clone.
    New,
    /// The folder exists and is already a checkout of this same remote.
    AlreadyPresent,
    /// The folder exists but is something else, so cloning there would overwrite or collide.
    NameCollision,
    /// The folder name is not usable at all (reserved name, separator, empty).
    InvalidName,
    /// Two selected repositories would land on the same folder.
    DuplicateInBatch,
}

/// What the review does with the row unless the person changes it.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub enum CloneRowAction {
    Clone,
    Skip,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub struct ClonePreviewRow {
    pub external_id: String,
    pub full_path: String,
    pub folder_name: String,
    /// Where the clone would land, as an absolute path.
    pub destination: String,
    pub state: CloneRowState,
    pub action: CloneRowAction,
    /// One plain sentence for the row: why it is in this state.
    pub detail: String,
    /// A free folder name when the default is skip but a clone is still possible.
    pub suggestion: Option<String>,
}

/// One repository the person picked, as the review needs it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub struct CloneCandidate {
    pub external_id: String,
    pub full_path: String,
    pub folder_name: String,
    pub source_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub struct ClonePreview {
    /// The registered root the review writes into, as an absolute path.
    pub destination_root: String,
    pub root_id: String,
    pub rows: Vec<ClonePreviewRow>,
    /// How many rows the default choice would actually clone.
    pub clone_count: u32,
    /// How many rows the default choice would skip, and why they are skipped.
    pub skip_count: u32,
}

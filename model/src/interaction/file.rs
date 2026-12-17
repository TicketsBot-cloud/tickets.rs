use super::{ComponentType};
use serde::{Deserialize, Serialize};
use super::thumbnail::UnfurledMediaItem;

#[derive(Serialize, Deserialize, Debug)]
pub struct File {
    pub r#type: ComponentType,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    pub file: UnfurledMediaItem,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spoiler: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<Box<str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
}
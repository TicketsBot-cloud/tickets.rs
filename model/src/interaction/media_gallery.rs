use super::{ComponentType};
use serde::{Deserialize, Serialize};
use super::thumbnail::UnfurledMediaItem;

#[derive(Serialize, Deserialize, Debug)]
pub struct MediaGallery {
    pub r#type: ComponentType,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    pub items: Vec<MediaGalleryItem>,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct MediaGalleryItem {
    pub media: UnfurledMediaItem,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<Box<str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spoiler: Option<bool>,
}

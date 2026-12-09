use super::{ComponentType};
use serde::{Deserialize, Serialize};
use serde_repr::{Deserialize_repr, Serialize_repr};

#[derive(Serialize, Deserialize, Debug)]
pub struct Thumbnail {
    pub r#type: ComponentType,
    pub media: UnfurledMediaItem,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<Box<str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spoiler: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<ThumbnailSize>,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq, Deserialize_repr, Serialize_repr)]
#[repr(u8)]
pub enum ThumbnailSize {
    /// Discord's default: large on larger screens, medium on small screens.
    LargeResponsive = 0,
    /// Fixed 85px.
    Large = 1,
    /// Medium on larger screens, small on small screens.
    MediumResponsive = 2,
    /// Fixed 60px.
    Medium = 3,
    /// Fixed 40px.
    Small = 4,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct UnfurledMediaItem {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<Box<str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proxy_url: Option<Box<str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content_type: Option<Box<str>>,
}

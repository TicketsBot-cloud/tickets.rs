use super::{ComponentType};
use serde::{Deserialize, Serialize};
use serde_repr::{Deserialize_repr, Serialize_repr};

#[derive(Serialize, Deserialize, Debug)]
pub struct Thumbnail {
    pub r#type: ComponentType,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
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
    /// Discord's default. Large, or medium when the message has less room.
    LargeResponsive = 0,
    /// Fixed 85px.
    Large = 1,
    /// Medium, or small when the message has less room.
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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub placeholder: Option<Box<str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub placeholder_version: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flags: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content_scan_metadata: Option<ContentScanMetadata>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attachment_id: Option<crate::Snowflake>,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct ContentScanMetadata {
    // Lenient on purpose: real payloads carry an undocumented "version", so the shape may drift
    #[serde(default)]
    pub flags: u32,
}

use super::{Component, ComponentType};
use serde::{Deserialize, Serialize};

/// A section with an accessory on either side of its text. `leading_accessory`
/// may only be a thumbnail; `trailing_accessory` may be a button, thumbnail or
/// overflow menu.
#[derive(Serialize, Deserialize, Debug)]
pub struct SectionV2 {
    pub r#type: ComponentType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    pub components: Vec<Component>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leading_accessory: Option<Component>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trailing_accessory: Option<Component>,
}

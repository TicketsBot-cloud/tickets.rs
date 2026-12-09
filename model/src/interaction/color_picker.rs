use super::ComponentType;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug)]
pub struct ColorPicker {
    pub r#type: ComponentType,
    pub custom_id: Box<str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub required: Option<bool>,
    /// RGB integer in the range 0x000000 to 0xFFFFFF, e.g. 0xFF0000. None leaves the picker empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<u32>,
}

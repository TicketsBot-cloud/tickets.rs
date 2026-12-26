use super::thumbnail::UnfurledMediaItem;
use super::ComponentType;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug)]
pub struct MediaGallery {
    pub r#type: ComponentType,
    pub items: Vec<UnfurledMediaItem>,
}

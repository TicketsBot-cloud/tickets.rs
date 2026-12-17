use super::{
    ActionRow, Button, Checkbox, CheckboxGroup, Collapsible, ColorPicker, Container, File,
    FileUpload, InputText, Label, MediaGallery, MenuActionItem, OverflowMenu, RadioGroup, Section,
    SelectMenu, Separator, TextDisplay, Thumbnail,
};
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use serde_repr::{Deserialize_repr, Serialize_repr};

#[derive(Serialize, Debug)]
#[serde(untagged)]
pub enum Component {
    ActionRow(Box<ActionRow>),
    Button(Box<Button>),
    SelectMenu(Box<SelectMenu>),
    InputText(Box<InputText>),
    Section(Box<Section>),           // 9
    TextDisplay(Box<TextDisplay>),   // 10
    Thumbnail(Box<Thumbnail>),       // 11
    MediaGallery(Box<MediaGallery>), // 12
    File(Box<File>),                 // 13
    Separator(Box<Separator>),       // 14
    // 15 & 16 are not used
    Container(Box<Container>),   // 17
    Label(Box<Label>),           // 18
    FileUpload(Box<FileUpload>), // 19
    // 20 is not used
    RadioGroup(Box<RadioGroup>),         // 21
    CheckboxGroup(Box<CheckboxGroup>),   // 22
    Checkbox(Box<Checkbox>),             // 23
    Collapsible(Box<Collapsible>),       // 24
    OverflowMenu(Box<OverflowMenu>),     // 25
    MenuActionItem(Box<MenuActionItem>), // 26
    ColorPicker(Box<ColorPicker>),       // 28
    // Discord adds new types over time; one we don't know must not fail the whole message
    Unknown(Value),
}

#[derive(Serialize_repr, Deserialize_repr, Debug, Copy, Clone)]
#[repr(u8)]
pub enum ComponentType {
    ActionRow = 1,
    Button = 2,
    SelectMenu = 3,
    InputText = 4,
    UserSelect = 5,
    RoleSelect = 6,
    MentionableSelect = 7,
    ChannelSelect = 8,
    Section = 9,
    TextDisplay = 10,
    Thumbnail = 11,
    MediaGallery = 12,
    File = 13,
    Separator = 14,
    // 15 & 16 are not used
    Container = 17,
    Label = 18,
    FileUpload = 19,
    // 20 is not used
    RadioGroup = 21,
    CheckboxGroup = 22,
    Checkbox = 23,
    Collapsible = 24,
    OverflowMenu = 25,
    MenuActionItem = 26,
    ColorPicker = 28,
}

impl TryFrom<u64> for ComponentType {
    type Error = Box<str>;

    fn try_from(value: u64) -> Result<Self, Self::Error> {
        Ok(match value {
            1 => Self::ActionRow,
            2 => Self::Button,
            3 => Self::SelectMenu,
            4 => Self::InputText,
            5 => Self::UserSelect,
            6 => Self::RoleSelect,
            7 => Self::MentionableSelect,
            8 => Self::ChannelSelect,
            9 => Self::Section,
            10 => Self::TextDisplay,
            11 => Self::Thumbnail,
            12 => Self::MediaGallery,
            13 => Self::File,
            14 => Self::Separator,
            // 15 & 16 are not used
            17 => Self::Container,
            18 => Self::Label,
            19 => Self::FileUpload,
            // 20 is not used
            21 => Self::RadioGroup,
            22 => Self::CheckboxGroup,
            23 => Self::Checkbox,
            24 => Self::Collapsible,
            25 => Self::OverflowMenu,
            26 => Self::MenuActionItem,
            28 => Self::ColorPicker,
            _ => return Err(format!("invalid component type \"{}\"", value).into_boxed_str()),
        })
    }
}

impl<'de> Deserialize<'de> for Component {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = Value::deserialize(deserializer)?;

        let component_type = value
            .get("type")
            .and_then(Value::as_u64)
            .ok_or_else(|| D::Error::custom("component type was not an integer"))?;

        let Ok(component_type) = ComponentType::try_from(component_type) else {
            return Ok(Component::Unknown(value));
        };

        let component = match component_type {
            ComponentType::ActionRow => serde_json::from_value(value).map(Component::ActionRow),
            ComponentType::Button => serde_json::from_value(value).map(Component::Button),
            ComponentType::Section => serde_json::from_value(value).map(Component::Section),
            ComponentType::TextDisplay => serde_json::from_value(value).map(Component::TextDisplay),
            ComponentType::Thumbnail => serde_json::from_value(value).map(Component::Thumbnail),
            ComponentType::MediaGallery => {
                serde_json::from_value(value).map(Component::MediaGallery)
            }
            ComponentType::File => serde_json::from_value(value).map(Component::File),
            ComponentType::Separator => serde_json::from_value(value).map(Component::Separator),
            ComponentType::Container => serde_json::from_value(value).map(Component::Container),
            ComponentType::Label => serde_json::from_value(value).map(Component::Label),
            ComponentType::FileUpload => serde_json::from_value(value).map(Component::FileUpload),
            ComponentType::SelectMenu
            | ComponentType::UserSelect
            | ComponentType::RoleSelect
            | ComponentType::MentionableSelect
            | ComponentType::ChannelSelect => {
                serde_json::from_value(value).map(Component::SelectMenu)
            }
            ComponentType::InputText => serde_json::from_value(value).map(Component::InputText),
            ComponentType::RadioGroup => {
                serde_json::from_value(value).map(Component::RadioGroup)
            }
            ComponentType::CheckboxGroup => {
                serde_json::from_value(value).map(Component::CheckboxGroup)
            }
            ComponentType::Checkbox => serde_json::from_value(value).map(Component::Checkbox),
            ComponentType::Collapsible => {
                serde_json::from_value(value).map(Component::Collapsible)
            }
            ComponentType::OverflowMenu => {
                serde_json::from_value(value).map(Component::OverflowMenu)
            }
            ComponentType::MenuActionItem => {
                serde_json::from_value(value).map(Component::MenuActionItem)
            }
            ComponentType::ColorPicker => {
                serde_json::from_value(value).map(Component::ColorPicker)
            }
        }
        .map_err(D::Error::custom)?;

        Ok(component)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::channel::message::Message;
    use crate::interaction::SelectDefaultValueType;

    fn round_trip(json: &str) -> Component {
        let parsed: Component = serde_json::from_str(json).expect(json);
        let expected: Value = serde_json::from_str(json).unwrap();
        assert_eq!(serde_json::to_value(&parsed).unwrap(), expected, "{json}");
        parsed
    }

    #[test]
    fn unknown_types_round_trip() {
        let top = round_trip(r#"{"type":27,"id":1,"data":{"a":[1,2]}}"#);
        assert!(matches!(top, Component::Unknown(_)));

        let Component::Container(container) =
            round_trip(r#"{"type":17,"components":[{"type":29,"x":1}]}"#)
        else {
            panic!("expected container");
        };
        assert!(matches!(container.components[0], Component::Unknown(_)));

        let Component::Section(section) = round_trip(
            r#"{"type":9,"components":[{"type":10,"content":"a"}],"accessory":{"type":29,"x":1}}"#,
        ) else {
            panic!("expected section");
        };
        assert!(matches!(section.accessory, Some(Component::Unknown(_))));
    }

    #[test]
    fn messages_with_unknown_components_parse() {
        let json = r#"{"id":"1","channel_id":"2","components":[{"type":29}]}"#;
        let message: Message = serde_json::from_str(json).unwrap();
        assert!(matches!(message.components[0], Component::Unknown(_)));

        let json = r#"{"id":"3","channel_id":"2","referenced_message":{"id":"1","channel_id":"2","components":[{"type":29}]}}"#;
        let reply: Message = serde_json::from_str(json).unwrap();
        assert!(reply.components.is_empty());
        assert!(reply.referenced_message.is_some());
    }

    #[test]
    fn rejects_missing_or_non_integer_type() {
        for json in [r#"{"content":"a"}"#, r#"{"type":"10","content":"a"}"#] {
            assert!(serde_json::from_str::<Component>(json).is_err(), "{json}");
        }
    }

    #[test]
    fn round_trips() {
        let cases = [
            r#"{"type":1,"id":1,"components":[{"type":2,"id":2,"custom_id":"b","style":1,"disabled":false}]}"#,
            r#"{"type":10,"id":3,"content":"a"}"#,
            r#"{"type":18,"id":4,"label":"L","component":{"type":4,"id":5,"custom_id":"t","style":1,"value":"v"}}"#,
            r#"{"type":3,"id":6,"custom_id":"s","options":[{"label":"A","value":"a","default":false}],"channel_types":null,"min_values":1,"max_values":1,"disabled":false}"#,
            r#"{"type":5,"custom_id":"u","options":null,"channel_types":null,"default_values":[{"id":"1","type":"user"}],"min_values":1,"max_values":1,"disabled":false}"#,
            r#"{"type":21,"id":7,"custom_id":"r","options":[{"value":"a","label":"A","default":true},{"value":"b","label":"B"}]}"#,
            r#"{"type":22,"id":8,"custom_id":"c","options":[{"value":"a","label":"A"}]}"#,
            r#"{"type":9,"id":9,"components":[{"type":10,"content":"a"}],"accessory":{"type":11,"id":10,"media":{"url":"https://x/a.png"}}}"#,
            r#"{"type":12,"id":11,"items":[{"media":{"url":"https://x/a.png"},"description":"alt","spoiler":true}]}"#,
            r#"{"type":13,"id":12,"file":{"url":"attachment://g.zip"},"spoiler":false,"name":"g.zip","size":1234}"#,
            r#"{"type":14,"id":13,"divider":true,"spacing":2}"#,
            r#"{"type":17,"id":14,"components":[],"accent_color":0,"spoiler":true}"#,
            r#"{"type":11,"media":{"url":"https://x/a.png","placeholder":"3PcNNYSFeXh/d3eld0iHZoZgVwh2","placeholder_version":1,"flags":1,"content_scan_metadata":{"flags":0},"attachment_id":"1111111111111111111"}}"#,
        ];

        for case in cases {
            round_trip(case);
        }
    }

    #[test]
    fn round_trips_docs_label_wrapped_text_input() {
        round_trip(
            r#"{"type":18,"label":"What did you find interesting about the game?","description":"Please give us as much detail as possible so we can improve the game!","component":{"type":4,"custom_id":"game_feedback","style":2,"min_length":100,"max_length":4000,"placeholder":"Write your feedback here...","required":true}}"#,
        );
    }

    #[test]
    fn content_scan_metadata_tolerates_version() {
        let json =
            r#"{"type":11,"media":{"url":"x","content_scan_metadata":{"version":2,"flags":4}}}"#;
        let parsed: Component = serde_json::from_str(json).unwrap();
        let expected: Value = serde_json::from_str(&json.replace(r#""version":2,"#, "")).unwrap();
        assert_eq!(serde_json::to_value(&parsed).unwrap(), expected);

        let json = r#"{"type":11,"media":{"url":"x","content_scan_metadata":{"version":2}}}"#;
        serde_json::from_str::<Component>(json).unwrap();
    }

    #[test]
    fn select_default_values_accept_unknown_types() {
        let json = r#"{"type":7,"custom_id":"m","default_values":[{"id":"1","type":"role"},{"id":"2","type":"something_new"}]}"#;
        let Component::SelectMenu(menu) = serde_json::from_str(json).unwrap() else {
            panic!("expected select menu");
        };
        let values = menu.default_values.unwrap();
        assert!(matches!(values[0].r#type, SelectDefaultValueType::Role));
        assert!(matches!(values[1].r#type, SelectDefaultValueType::Unknown));
    }
}

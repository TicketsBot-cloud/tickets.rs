use super::{Component, ComponentType};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug)]
pub struct Collapsible {
    pub r#type: ComponentType,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    pub items: Vec<CollapsibleItem>,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct CollapsibleItem {
    pub label: Box<str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<Box<str>>,
    // Discord only accepts action rows, text displays, sections, media galleries, separators and files here
    pub components: Vec<Component>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expanded: Option<bool>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deserialises_with_nested_components() {
        let raw = r#"{
            "type": 24,
            "id": 3,
            "items": [
                {"label": "A", "expanded": true, "components": [{"type": 10, "content": "hi"}]},
                {"label": "B", "description": "d", "components": []}
            ]
        }"#;

        let component: Component = serde_json::from_str(raw).unwrap();
        let Component::Collapsible(c) = component else {
            panic!("expected collapsible");
        };

        assert_eq!(c.id, Some(3));
        assert_eq!(c.items.len(), 2);
        assert_eq!(c.items[0].expanded, Some(true));
        assert!(matches!(
            c.items[0].components[0],
            Component::TextDisplay(_)
        ));
        assert_eq!(c.items[1].description.as_deref(), Some("d"));
        assert_eq!(c.items[1].expanded, None);
    }

    #[test]
    fn omits_unset_optionals_when_serialising() {
        let c = Collapsible {
            r#type: ComponentType::Collapsible,
            id: None,
            items: vec![CollapsibleItem {
                label: "A".into(),
                description: None,
                components: vec![],
                expanded: None,
            }],
        };

        assert_eq!(
            serde_json::to_string(&c).unwrap(),
            r#"{"type":24,"items":[{"label":"A","components":[]}]}"#
        );
    }

    #[test]
    fn rejects_missing_label() {
        let raw = r#"{"type": 24, "items": [{"components": []}]}"#;
        assert!(serde_json::from_str::<Component>(raw).is_err());
    }
}

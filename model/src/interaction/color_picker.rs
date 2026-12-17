use super::ComponentType;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug)]
pub struct ColorPicker {
    pub r#type: ComponentType,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    pub custom_id: Box<str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub required: Option<bool>,
    /// RGB integer in the range 0x000000 to 0xFFFFFF, e.g. 0xFF0000. None leaves the picker empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<u32>,
}

#[cfg(test)]
mod tests {
    use super::super::interaction::ModalInteractionData;
    use super::super::Component;

    #[test]
    fn round_trips() {
        let cases = [
            r#"{"type":28,"id":2,"custom_id":"accent_color","required":true,"default":5793266}"#,
            r#"{"type":28,"custom_id":"banner_color","required":false}"#,
            r#"{"type":28,"custom_id":"black","default":0}"#,
        ];

        for case in cases {
            let parsed: Component = serde_json::from_str(case).expect(case);
            assert!(matches!(parsed, Component::ColorPicker(_)), "{case}");
            let out = serde_json::to_value(&parsed).unwrap();
            let expected: serde_json::Value = serde_json::from_str(case).unwrap();
            assert_eq!(out, expected, "{case}");
        }
    }

    #[test]
    fn parses_modal_submit_values() {
        for value in ["5763719", "0", "null", r#""text""#] {
            let json = format!(
                r#"{{"custom_id":"m","components":[{{"type":18,"id":1,"component":{{"type":28,"id":2,"custom_id":"c","value":{value}}}}}]}}"#
            );
            serde_json::from_str::<ModalInteractionData>(&json).expect(value);
        }
    }
}

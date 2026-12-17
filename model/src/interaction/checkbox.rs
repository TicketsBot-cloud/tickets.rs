use super::ComponentType;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug)]
pub struct Checkbox {
    pub r#type: ComponentType,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    pub custom_id: Box<str>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<bool>,
}

#[cfg(test)]
mod tests {
    use super::super::interaction::ModalInteractionData;
    use super::super::Component;

    #[test]
    fn round_trips() {
        let cases = [
            r#"{"type":23,"id":2,"custom_id":"like_checkbox","default":true}"#,
            r#"{"type":23,"custom_id":"like_checkbox","default":false}"#,
            r#"{"type":23,"custom_id":"like_checkbox"}"#,
            r#"{"type":18,"label":"Do you like this?","component":{"type":23,"custom_id":"like_checkbox"}}"#,
        ];

        for case in cases {
            let parsed: Component = serde_json::from_str(case).expect(case);
            let out = serde_json::to_value(&parsed).unwrap();
            let expected: serde_json::Value = serde_json::from_str(case).unwrap();
            assert_eq!(out, expected, "{case}");
        }
    }

    #[test]
    fn parses_modal_submit_values() {
        for value in ["true", "false"] {
            let json = format!(
                r#"{{"custom_id":"m","components":[{{"type":18,"id":1,"component":{{"type":23,"id":2,"custom_id":"c","value":{value}}}}}]}}"#
            );
            let parsed = serde_json::from_str::<ModalInteractionData>(&json).expect(value);
            let submitted = parsed.components[0].component.as_ref().unwrap();
            assert_eq!(submitted.value, Some(serde_json::json!(value == "true")));
        }
    }
}

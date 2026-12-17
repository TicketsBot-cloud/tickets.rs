use super::ComponentType;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug)]
pub struct FileUpload {
    pub r#type: ComponentType,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    pub custom_id: Box<str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_values: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_values: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub required: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_types: Option<Vec<Box<str>>>,
}

#[cfg(test)]
mod tests {
    use super::super::interaction::ModalInteractionData;
    use super::super::Component;

    #[test]
    fn round_trips() {
        let cases = [
            r#"{"type":19,"id":2,"custom_id":"file_upload","min_values":1,"max_values":10,"required":true,"file_types":["image",".pdf"]}"#,
            r#"{"type":19,"custom_id":"file_upload","min_values":0,"required":false}"#,
            r#"{"type":19,"custom_id":"file_upload"}"#,
        ];

        for case in cases {
            let parsed: Component = serde_json::from_str(case).expect(case);
            assert!(matches!(parsed, Component::FileUpload(_)), "{case}");
            let out = serde_json::to_value(&parsed).unwrap();
            let expected: serde_json::Value = serde_json::from_str(case).unwrap();
            assert_eq!(out, expected, "{case}");
        }
    }

    #[test]
    fn parses_modal_submit_values() {
        let json = r#"{"custom_id":"bug_submit_modal","components":[{"type":18,"id":1,"component":{"type":19,"id":2,"custom_id":"file_upload","values":["1111111111111111111"]}}],"resolved":{"attachments":{"1111111111111111111":{"id":"1111111111111111111","filename":"bug.png","size":241394,"url":"https://cdn.discordapp.com/a/bug.png","proxy_url":"https://media.discordapp.net/a/bug.png","ephemeral":true}}}}"#;

        let parsed = serde_json::from_str::<ModalInteractionData>(json).unwrap();
        let submitted = parsed.components[0].component.as_ref().unwrap();
        assert_eq!(
            submitted.values.as_deref(),
            Some(&["1111111111111111111".into()][..])
        );
    }
}

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use ChannelType::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelType {
    GuildText,
    DM,
    GuildVoice,
    GroupDM,
    GuildCategory,
    GuildNews,
    GuildAnnouncementThread,
    GuildPublicThread,
    GuildPrivateThread,
    GuildStageVoice,
    GuildDirectory,
    GuildForum,
    GuildMedia,
    // Discord ships channel types before documenting them. Rejecting one fails the whole
    // GUILD_CREATE, so unknown values are kept as-is and passed through unchanged.
    Unknown(u8),
}

impl ChannelType {
    pub fn is_thread(&self) -> bool {
        match self {
            GuildAnnouncementThread | GuildPublicThread | GuildPrivateThread => true,
            _ => false,
        }
    }

    pub fn as_u8(&self) -> u8 {
        match self {
            GuildText => 0,
            DM => 1,
            GuildVoice => 2,
            GroupDM => 3,
            GuildCategory => 4,
            GuildNews => 5,
            GuildAnnouncementThread => 10,
            GuildPublicThread => 11,
            GuildPrivateThread => 12,
            GuildStageVoice => 13,
            GuildDirectory => 14,
            GuildForum => 15,
            GuildMedia => 16,
            Unknown(v) => *v,
        }
    }
}

impl From<u8> for ChannelType {
    fn from(v: u8) -> Self {
        match v {
            0 => GuildText,
            1 => DM,
            2 => GuildVoice,
            3 => GroupDM,
            4 => GuildCategory,
            5 => GuildNews,
            10 => GuildAnnouncementThread,
            11 => GuildPublicThread,
            12 => GuildPrivateThread,
            13 => GuildStageVoice,
            14 => GuildDirectory,
            15 => GuildForum,
            16 => GuildMedia,
            other => Unknown(other),
        }
    }
}

impl Serialize for ChannelType {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_u8(self.as_u8())
    }
}

impl<'de> Deserialize<'de> for ChannelType {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        u8::deserialize(deserializer).map(ChannelType::from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_round_trip() {
        let cases: Vec<(&str, &str, ChannelType)> = vec![
            ("text", "0", GuildText),
            ("category", "4", GuildCategory),
            ("media", "16", GuildMedia),
            ("undocumented type is kept", "20", Unknown(20)),
            ("gap in the documented range", "6", Unknown(6)),
            ("max u8", "255", Unknown(255)),
        ];

        for (name, json, expected) in cases {
            let got: ChannelType = serde_json::from_str(json).expect(name);
            assert_eq!(got, expected, "case {:?}", name);
            assert_eq!(
                serde_json::to_string(&got).unwrap(),
                json,
                "case {:?}",
                name
            );
        }
    }

    #[test]
    fn test_rejects_non_u8() {
        for json in ["-1", "256", "\"0\"", "null"] {
            assert!(
                serde_json::from_str::<ChannelType>(json).is_err(),
                "{} should not parse",
                json
            );
        }
    }
}

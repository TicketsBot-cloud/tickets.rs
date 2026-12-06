use super::Opcode;
use std::str::FromStr;

// Enough to identify the event and guild; a full GUILD_CREATE can be several hundred KB
const LOG_PAYLOAD_LIMIT: usize = 2048;

pub fn find_opcode(input: &str) -> Option<Opcode> {
    Some(Opcode::from_u8(find_integer(input, r#""op":"#)?)?)
}

pub fn find_seq(input: &str) -> Option<usize> {
    find_integer(input, r#""s":"#)
}

// Quotes inside JSON string values are escaped, so this only matches the event's own tag
pub fn is_guild_create(input: &str) -> bool {
    input.contains(r#""t":"GUILD_CREATE""#)
}

pub fn truncate_for_log(input: &str) -> &str {
    if input.len() <= LOG_PAYLOAD_LIMIT {
        return input;
    }

    let mut end = LOG_PAYLOAD_LIMIT;
    while !input.is_char_boundary(end) {
        end -= 1;
    }
    &input[..end]
}

fn find_integer<T: FromStr>(input: &str, key: &str) -> Option<T> {
    let idx = input.find(key)? + key.len();
    let to = input.get(idx..)?.find(&[',', '}'] as &[_])?;
    let clean = input.get(idx..idx + to)?.trim();
    T::from_str(clean).ok()
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn test_find_opcode() {
        assert_eq!(find_opcode(r#"{"op": 3}"#), Some(Opcode::PresenceUpdate));
    }

    #[test]
    fn test_is_guild_create() {
        let cases = [
            (
                "guild create",
                r#"{"t":"GUILD_CREATE","s":2,"op":0,"d":{}}"#,
                true,
            ),
            (
                "tag after data",
                r#"{"op":0,"d":{"id":"1"},"s":2,"t":"GUILD_CREATE"}"#,
                true,
            ),
            (
                "other event",
                r#"{"t":"GUILD_UPDATE","s":2,"op":0,"d":{}}"#,
                false,
            ),
            (
                "tag text inside message content",
                r#"{"t":"MESSAGE_CREATE","op":0,"d":{"content":"\"t\":\"GUILD_CREATE\""}}"#,
                false,
            ),
            ("empty", "", false),
        ];

        for (name, input, expected) in cases {
            assert_eq!(is_guild_create(input), expected, "case {:?}", name);
        }
    }

    #[test]
    fn test_truncate_for_log() {
        let long_ascii = "a".repeat(LOG_PAYLOAD_LIMIT + 10);
        // Puts a 4-byte char across the limit so the cut has to step back
        let multibyte = format!("{}🐒tail", "a".repeat(LOG_PAYLOAD_LIMIT - 2));

        let cases: Vec<(&str, &str, usize)> = vec![
            ("empty", "", 0),
            ("short is unchanged", "abc", 3),
            (
                "exactly at limit",
                &long_ascii[..LOG_PAYLOAD_LIMIT],
                LOG_PAYLOAD_LIMIT,
            ),
            ("long ascii cut at limit", &long_ascii, LOG_PAYLOAD_LIMIT),
            ("never splits a char", &multibyte, LOG_PAYLOAD_LIMIT - 2),
        ];

        for (name, input, expected_len) in cases {
            assert_eq!(
                truncate_for_log(input).len(),
                expected_len,
                "case {:?}",
                name
            );
        }
    }
}

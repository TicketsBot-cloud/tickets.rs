use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct Config {
    pub server_addr: String,
    pub cache_uri: String,
    pub redis_addr: String,
    #[serde(default)]
    pub count_source: CountSource,
    /// Only used with `CountSource::Shards`. A restart-only kill switch for the whitelabel part.
    #[serde(default = "default_true")]
    pub include_whitelabel: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Deserialize, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum CountSource {
    /// Row count of the cache's guilds table
    #[default]
    Cache,
    /// Sum of the sharder's per-shard guild sets in Redis
    Shards,
}

impl Config {
    pub fn new() -> Config {
        envy::from_env().expect("failed to parse config")
    }

    pub fn get_redis_uri(&self) -> String {
        format!("redis://{}/", self.redis_addr)
    }
}

impl Default for Config {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(count_source: Option<&str>) -> Result<Config, envy::Error> {
        let mut vars = vec![
            ("SERVER_ADDR".to_string(), "0.0.0.0:8080".to_string()),
            ("CACHE_URI".to_string(), "postgres://localhost".to_string()),
            ("REDIS_ADDR".to_string(), "localhost:6379".to_string()),
        ];
        if let Some(v) = count_source {
            vars.push(("COUNT_SOURCE".to_string(), v.to_string()));
        }
        envy::from_iter(vars)
    }

    #[test]
    fn test_count_source() {
        let cases = [
            (None, Some(CountSource::Cache)),
            (Some("cache"), Some(CountSource::Cache)),
            (Some("shards"), Some(CountSource::Shards)),
            (Some("SHARDS"), None),
            (Some(""), None),
            (Some("redis"), None),
        ];

        for (input, expected) in cases {
            let got = parse(input).ok().map(|c| c.count_source);
            assert_eq!(got, expected, "COUNT_SOURCE={:?}", input);
        }
    }

    #[test]
    fn test_include_whitelabel() {
        let cases = [
            (None, Some(true)),
            (Some("true"), Some(true)),
            (Some("false"), Some(false)),
            (Some("yes"), None),
            (Some(""), None),
        ];

        for (input, expected) in cases {
            let mut vars = vec![
                ("SERVER_ADDR".to_string(), "0.0.0.0:8080".to_string()),
                ("CACHE_URI".to_string(), "postgres://localhost".to_string()),
                ("REDIS_ADDR".to_string(), "localhost:6379".to_string()),
            ];
            if let Some(v) = input {
                vars.push(("INCLUDE_WHITELABEL".to_string(), v.to_string()));
            }
            let got = envy::from_iter::<_, Config>(vars)
                .ok()
                .map(|c| c.include_whitelabel);
            assert_eq!(got, expected, "INCLUDE_WHITELABEL={:?}", input);
        }
    }
}

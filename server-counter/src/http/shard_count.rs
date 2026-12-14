use std::collections::{BTreeMap, HashMap};
use std::time::{Duration, Instant};

pub const PUBLISHED_COUNT_KEY: &str = "tickets:server_count:public";

pub fn guild_set_key(num_shards: u16, shard_id: u16) -> String {
    format!("tickets:shard_guilds:public:{}:{}", num_shards, shard_id)
}

pub fn guild_set_meta_key(num_shards: u16, shard_id: u16) -> String {
    format!(
        "tickets:shard_guilds_meta:public:{}:{}",
        num_shards, shard_id
    )
}

pub fn whitelabel_guild_set_key(bot_id: u64) -> String {
    format!("tickets:shard_guilds:whitelabel:{}", bot_id)
}

pub fn whitelabel_guild_set_meta_key(bot_id: u64) -> String {
    format!("tickets:shard_guilds_meta:whitelabel:{}", bot_id)
}

pub const WHITELABEL_GUILD_SET_INDEX_KEY: &str = "tickets:shard_guilds:whitelabel:index";

// Matches the guild set TTL, so a bot drops out of the count once its set could have expired
pub const WHITELABEL_SET_MAX_AGE_SECS: u64 = 600;

pub fn public_shard_for(guild_id: u64, num_shards: u16) -> u16 {
    ((guild_id >> 22) % num_shards as u64) as u16
}

pub fn group_by_public_shard(
    guild_ids: impl IntoIterator<Item = u64>,
    num_shards: u16,
) -> BTreeMap<u16, Vec<u64>> {
    let mut groups: BTreeMap<u16, Vec<u64>> = BTreeMap::new();
    if num_shards == 0 {
        return groups;
    }

    for guild_id in guild_ids {
        groups
            .entry(public_shard_for(guild_id, num_shards))
            .or_default()
            .push(guild_id);
    }

    groups
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShardObservation {
    pub meta: Option<u16>,
    pub count: usize,
}

#[derive(Debug, Default)]
pub struct ShardCountState {
    num_shards: u16,
    last_known: HashMap<u16, usize>,
}

impl ShardCountState {
    pub fn num_shards(&self) -> u16 {
        self.num_shards
    }

    pub fn update(
        &mut self,
        observed_num_shards: u16,
        observations: &[Option<ShardObservation>],
    ) -> Option<usize> {
        let num_shards = if observed_num_shards > 0 {
            observed_num_shards
        } else {
            self.num_shards
        };

        if num_shards == 0 {
            return None;
        }

        if num_shards != self.num_shards {
            self.num_shards = num_shards;
            self.last_known.clear();
        }

        for (shard_id, obs) in observations.iter().enumerate().take(num_shards as usize) {
            if let Some(obs) = obs {
                if obs.meta == Some(num_shards) {
                    self.last_known.insert(shard_id as u16, obs.count);
                }
            }
        }

        if (0..num_shards).all(|id| self.last_known.contains_key(&id)) {
            Some(self.last_known.values().sum())
        } else {
            None
        }
    }

    pub fn untrusted_shards(&self) -> Vec<u16> {
        (0..self.num_shards)
            .filter(|id| !self.last_known.contains_key(id))
            .collect()
    }
}

pub fn all_live(num_shards: u16, observations: &[Option<ShardObservation>]) -> bool {
    num_shards > 0
        && (0..num_shards as usize)
            .all(|i| matches!(observations.get(i), Some(Some(obs)) if obs.meta == Some(num_shards)))
}

#[derive(Debug)]
pub struct HoldTracker {
    threshold: Duration,
    hold_started: Option<Instant>,
    last_warned: Option<Instant>,
}

impl HoldTracker {
    pub fn new(threshold: Duration) -> Self {
        Self {
            threshold,
            hold_started: None,
            last_warned: None,
        }
    }

    pub fn published(&mut self) {
        self.hold_started = None;
        self.last_warned = None;
    }

    pub fn holding(&mut self, now: Instant) -> Option<Duration> {
        let started = *self.hold_started.get_or_insert(now);
        let held_for = now.saturating_duration_since(started);
        if held_for < self.threshold {
            return None;
        }

        match self.last_warned {
            Some(last) if now.saturating_duration_since(last) < self.threshold => None,
            _ => {
                self.last_warned = Some(now);
                Some(held_for)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn obs(meta: u16, count: usize) -> Option<ShardObservation> {
        Some(ShardObservation {
            meta: Some(meta),
            count,
        })
    }

    fn unready(count: usize) -> Option<ShardObservation> {
        Some(ShardObservation { meta: None, count })
    }

    #[test]
    fn test_update() {
        struct Step {
            num_shards: u16,
            observations: Vec<Option<ShardObservation>>,
            expected: Option<usize>,
        }

        let cases: Vec<(&str, Vec<Step>)> = vec![
            (
                "no shards known",
                vec![Step {
                    num_shards: 0,
                    observations: vec![],
                    expected: None,
                }],
            ),
            (
                "full coverage sums",
                vec![Step {
                    num_shards: 3,
                    observations: vec![obs(3, 10), obs(3, 20), obs(3, 30)],
                    expected: Some(60),
                }],
            ),
            (
                "partial coverage holds",
                vec![Step {
                    num_shards: 3,
                    observations: vec![obs(3, 10), None, obs(3, 30)],
                    expected: None,
                }],
            ),
            (
                "set without READY meta is not trusted",
                vec![Step {
                    num_shards: 2,
                    observations: vec![obs(2, 10), unready(3)],
                    expected: None,
                }],
            ),
            (
                "genuinely empty set with meta counts as zero",
                vec![Step {
                    num_shards: 2,
                    observations: vec![obs(2, 10), obs(2, 0)],
                    expected: Some(10),
                }],
            ),
            (
                "last known count retained when a shard goes missing",
                vec![
                    Step {
                        num_shards: 2,
                        observations: vec![obs(2, 10), obs(2, 20)],
                        expected: Some(30),
                    },
                    Step {
                        num_shards: 2,
                        observations: vec![obs(2, 11), None],
                        expected: Some(31),
                    },
                ],
            ),
            (
                "all status blobs expired keeps previous shard count",
                vec![
                    Step {
                        num_shards: 2,
                        observations: vec![obs(2, 10), obs(2, 20)],
                        expected: Some(30),
                    },
                    Step {
                        num_shards: 0,
                        observations: vec![obs(2, 12), obs(2, 20)],
                        expected: Some(32),
                    },
                ],
            ),
            (
                "stale shard ids beyond num_shards ignored",
                vec![Step {
                    num_shards: 2,
                    observations: vec![obs(2, 10), obs(2, 20), obs(2, 999), obs(4, 999)],
                    expected: Some(30),
                }],
            ),
            (
                "reshard up holds until every new shard has READY",
                vec![
                    Step {
                        num_shards: 2,
                        observations: vec![obs(2, 10), obs(2, 20)],
                        expected: Some(30),
                    },
                    Step {
                        num_shards: 4,
                        observations: vec![obs(4, 5), obs(2, 20), obs(4, 6), None],
                        expected: None,
                    },
                    Step {
                        num_shards: 4,
                        observations: vec![obs(4, 5), obs(4, 9), obs(4, 6), obs(4, 8)],
                        expected: Some(28),
                    },
                ],
            ),
            (
                "reshard down ignores counts from the old layout",
                vec![
                    Step {
                        num_shards: 4,
                        observations: vec![obs(4, 5), obs(4, 9), obs(4, 6), obs(4, 8)],
                        expected: Some(28),
                    },
                    Step {
                        num_shards: 2,
                        observations: vec![obs(2, 14), obs(4, 9), obs(4, 6), obs(4, 8)],
                        expected: None,
                    },
                    Step {
                        num_shards: 2,
                        observations: vec![obs(2, 14), obs(2, 14)],
                        expected: Some(28),
                    },
                ],
            ),
        ];

        for (name, steps) in cases {
            let mut state = ShardCountState::default();
            for (i, step) in steps.into_iter().enumerate() {
                assert_eq!(
                    state.update(step.num_shards, &step.observations),
                    step.expected,
                    "case {:?} step {}",
                    name,
                    i
                );
            }
        }
    }

    #[test]
    fn test_public_shard_for() {
        let cases: Vec<(&str, u64, u16, u16)> = vec![
            ("single shard is always 0", 1_000_000 << 22, 1, 0),
            (
                "timestamp modulo shard count",
                1_000_000 << 22,
                640,
                (1_000_000 % 640) as u16,
            ),
            ("low 22 bits ignored", (5 << 22) | 0x3F_FFFF, 4, 1),
            ("zero id", 0, 640, 0),
            ("max id", u64::MAX, 640, ((u64::MAX >> 22) % 640) as u16),
        ];

        for (name, guild_id, num_shards, expected) in cases {
            assert_eq!(
                public_shard_for(guild_id, num_shards),
                expected,
                "case {:?}",
                name
            );
        }
    }

    #[test]
    fn test_group_by_public_shard() {
        let cases: Vec<(&str, Vec<u64>, u16, Vec<(u16, Vec<u64>)>)> = vec![
            ("no guilds", vec![], 4, vec![]),
            ("no shards known", vec![1 << 22], 0, vec![]),
            (
                "grouped by shard in input order",
                vec![1 << 22, 5 << 22, 2 << 22, 9 << 22],
                4,
                vec![(1, vec![1 << 22, 5 << 22, 9 << 22]), (2, vec![2 << 22])],
            ),
        ];

        for (name, guild_ids, num_shards, expected) in cases {
            let got: Vec<(u16, Vec<u64>)> = group_by_public_shard(guild_ids, num_shards)
                .into_iter()
                .collect();
            assert_eq!(got, expected, "case {:?}", name);
        }
    }

    #[test]
    fn test_untrusted_shards() {
        let cases: Vec<(&str, u16, Vec<Option<ShardObservation>>, Vec<u16>)> = vec![
            ("nothing known", 0, vec![], vec![]),
            ("all trusted", 2, vec![obs(2, 1), obs(2, 1)], vec![]),
            (
                "missing and unready",
                4,
                vec![obs(4, 1), None, unready(1), obs(3, 1)],
                vec![1, 2, 3],
            ),
        ];

        for (name, num_shards, observations, expected) in cases {
            let mut state = ShardCountState::default();
            state.update(num_shards, &observations);
            assert_eq!(state.untrusted_shards(), expected, "case {:?}", name);
        }
    }

    #[test]
    fn test_all_live() {
        let cases: Vec<(&str, u16, Vec<Option<ShardObservation>>, bool)> = vec![
            ("no shards known", 0, vec![], false),
            ("all live", 2, vec![obs(2, 1), obs(2, 0)], true),
            ("expired shard", 2, vec![obs(2, 1), None], false),
            ("unready shard", 2, vec![obs(2, 1), unready(1)], false),
            (
                "set from another layout",
                2,
                vec![obs(2, 1), obs(4, 1)],
                false,
            ),
            (
                "fewer observations than shards",
                3,
                vec![obs(3, 1), obs(3, 1)],
                false,
            ),
            ("failed read", 2, vec![], false),
            (
                "extra observations ignored",
                2,
                vec![obs(2, 1), obs(2, 1), None],
                true,
            ),
        ];

        for (name, num_shards, observations, expected) in cases {
            assert_eq!(
                all_live(num_shards, &observations),
                expected,
                "case {:?}",
                name
            );
        }
    }

    #[test]
    fn test_hold_tracker() {
        let threshold = Duration::from_secs(600);
        let t0 = Instant::now();
        let at = |secs: u64| t0 + Duration::from_secs(secs);

        // (seconds since start, publish instead of hold, expected warning)
        let cases: Vec<(&str, Vec<(u64, bool, Option<u64>)>)> = vec![
            (
                "short hold never warns",
                vec![(0, false, None), (599, false, None)],
            ),
            (
                "warns once past threshold then at most every threshold",
                vec![
                    (0, false, None),
                    (600, false, Some(600)),
                    (900, false, None),
                    (1199, false, None),
                    (1200, false, Some(1200)),
                ],
            ),
            (
                "publish resets the hold",
                vec![
                    (0, false, None),
                    (500, true, None),
                    (600, false, None),
                    (1199, false, None),
                    (1200, false, Some(600)),
                ],
            ),
        ];

        for (name, steps) in cases {
            let mut tracker = HoldTracker::new(threshold);
            for (i, (secs, publish, expected)) in steps.into_iter().enumerate() {
                let got = if publish {
                    tracker.published();
                    None
                } else {
                    tracker.holding(at(secs))
                };
                assert_eq!(
                    got,
                    expected.map(Duration::from_secs),
                    "case {:?} step {}",
                    name,
                    i
                );
            }
        }
    }
}

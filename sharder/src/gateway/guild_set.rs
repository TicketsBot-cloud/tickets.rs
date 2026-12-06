use std::future::Future;
use std::time::Duration;

use deadpool_redis::{redis, Pool};
use model::Snowflake;
use tracing::warn;

use super::event_forwarding::EventForwarder;
use super::{GatewayError, Result, Shard};

const SADD_CHUNK_SIZE: usize = 1000;

// Must outlive the session resume window (300s) so a resume across a deploy keeps a trusted set,
// while keys for abandoned shard ids or layouts age out instead of being trusted again later
const GUILD_SET_TTL_SECS: usize = 600;

// The read loop also drives heartbeats, so a stalled Redis must not hold it up
const REDIS_TIMEOUT: Duration = Duration::from_millis(500);

// The layout is in the key so old and new pods overlapping during a rolling reshard never write
// to, or get counted from, the same key. The set is only trustworthy once a READY has replaced it,
// which is what the meta key records; a resumed session keeps it, as a resume implies the same layout.
#[cfg(not(feature = "whitelabel"))]
pub(crate) fn guild_set_key(num_shards: u16, shard_id: u16) -> String {
    format!("tickets:shard_guilds:public:{}:{}", num_shards, shard_id)
}

#[cfg(not(feature = "whitelabel"))]
pub(crate) fn guild_set_meta_key(num_shards: u16, shard_id: u16) -> String {
    format!(
        "tickets:shard_guilds_meta:public:{}:{}",
        num_shards, shard_id
    )
}

// Whitelabel bots always run a single shard, so the bot id identifies the set
#[cfg(feature = "whitelabel")]
pub(crate) fn whitelabel_guild_set_key(bot_id: u64) -> String {
    format!("tickets:shard_guilds:whitelabel:{}", bot_id)
}

#[cfg(feature = "whitelabel")]
pub(crate) fn whitelabel_guild_set_meta_key(bot_id: u64) -> String {
    format!("tickets:shard_guilds_meta:whitelabel:{}", bot_id)
}

// Lets the server counter find live whitelabel sets without a SCAN over the whole keyspace.
// Scored by the unix time of the bot's last trusted refresh; the counter prunes old entries.
#[cfg(feature = "whitelabel")]
pub(crate) const WHITELABEL_GUILD_SET_INDEX_KEY: &str = "tickets:shard_guilds:whitelabel:index";

/// Whether a READY rebuilt this guild set and it is still live. A resumed session gets no READY,
/// so resuming when this is false would leave the set missing until the next identify (e.g. the
/// first rollout of a build that writes sets). None means Redis could not say, in which case
/// resuming is still preferred over a needless identify.
pub(crate) async fn guild_set_trusted(redis: &Pool, meta_key: &str) -> Option<bool> {
    let check = async {
        let mut conn = redis.get().await?;
        let exists: bool = redis::cmd("EXISTS")
            .arg(meta_key)
            .query_async(&mut conn)
            .await?;
        Ok::<bool, GatewayError>(exists)
    };

    match tokio::time::timeout(REDIS_TIMEOUT, check).await {
        Ok(Ok(exists)) => Some(exists),
        Ok(Err(e)) => {
            warn!(meta_key, error = %e, "Failed to check guild set before resuming");
            None
        }
        Err(_) => {
            warn!(meta_key, "Timed out checking guild set before resuming");
            None
        }
    }
}

impl<T: EventForwarder> Shard<T> {
    #[cfg(not(feature = "whitelabel"))]
    fn guild_set_keys(&self) -> (String, String) {
        let num_shards = self.identify.data.shard_info.num_shards;
        let shard_id = self.get_shard_id();
        (
            guild_set_key(num_shards, shard_id),
            guild_set_meta_key(num_shards, shard_id),
        )
    }

    #[cfg(feature = "whitelabel")]
    fn guild_set_keys(&self) -> (String, String) {
        (
            whitelabel_guild_set_key(self.user_id.0),
            whitelabel_guild_set_meta_key(self.user_id.0),
        )
    }

    async fn guild_set_op<R, F>(&self, op: &str, fut: F) -> Option<R>
    where
        F: Future<Output = Result<R>>,
    {
        match tokio::time::timeout(REDIS_TIMEOUT, fut).await {
            Ok(Ok(v)) => Some(v),
            Ok(Err(e)) => {
                warn!(shard_id = %self.get_shard_id(), error = %e, op, "Shard guild set operation failed");
                None
            }
            Err(_) => {
                warn!(shard_id = %self.get_shard_id(), op, "Shard guild set operation timed out");
                None
            }
        }
    }

    pub(crate) async fn replace_guild_set(&self, guild_ids: &[u64]) {
        let (key, meta_key) = self.guild_set_keys();

        let mut pipe = redis::pipe();
        pipe.atomic().del(&key).ignore();
        for chunk in guild_ids.chunks(SADD_CHUNK_SIZE) {
            pipe.sadd(&key, chunk).ignore();
        }
        pipe.expire(&key, GUILD_SET_TTL_SECS).ignore();
        pipe.set_ex(
            &meta_key,
            self.identify.data.shard_info.num_shards,
            GUILD_SET_TTL_SECS,
        )
        .ignore();

        let replaced = self
            .guild_set_op("replace", async {
                let mut conn = self.redis.get().await?;
                pipe.query_async::<_, ()>(&mut conn).await?;
                Ok(())
            })
            .await;

        // Whatever the set holds now predates this READY, so it must not stay trusted
        if replaced.is_none() {
            self.guild_set_op("untrust", async {
                let mut conn = self.redis.get().await?;
                redis::cmd("DEL")
                    .arg(&meta_key)
                    .query_async::<_, ()>(&mut conn)
                    .await?;
                Ok(())
            })
            .await;
        }
    }

    pub(crate) async fn add_to_guild_set(&self, guild_id: Snowflake) {
        let (key, _) = self.guild_set_keys();
        self.guild_set_op("add", async {
            let mut conn = self.redis.get().await?;
            redis::cmd("SADD")
                .arg(&key)
                .arg(guild_id.0)
                .query_async::<_, ()>(&mut conn)
                .await?;
            Ok(())
        })
        .await;
    }

    pub(crate) async fn remove_from_guild_set(&self, guild_id: Snowflake) {
        let (key, _) = self.guild_set_keys();
        self.guild_set_op("remove", async {
            let mut conn = self.redis.get().await?;
            redis::cmd("SREM")
                .arg(&key)
                .arg(guild_id.0)
                .query_async::<_, ()>(&mut conn)
                .await?;
            Ok(())
        })
        .await;
    }

    /// Refreshes the keys' TTL and returns the set's size, but only when a READY for the current
    /// layout last rebuilt it.
    pub(crate) async fn refresh_guild_set(&self) -> Option<usize> {
        let (key, meta_key) = self.guild_set_keys();
        let (meta, count) = self
            .guild_set_op("refresh", async {
                let mut conn = self.redis.get().await?;
                let res: (Option<u16>, usize) = redis::pipe()
                    .get(&meta_key)
                    .scard(&key)
                    .expire(&key, GUILD_SET_TTL_SECS)
                    .ignore()
                    .expire(&meta_key, GUILD_SET_TTL_SECS)
                    .ignore()
                    .query_async(&mut conn)
                    .await?;
                Ok(res)
            })
            .await?;

        meta.map(|_| count)
    }

    #[cfg(feature = "whitelabel")]
    pub(crate) async fn index_whitelabel_guild_set(&self, now: u64) {
        self.guild_set_op("index", async {
            let mut conn = self.redis.get().await?;
            redis::cmd("ZADD")
                .arg(WHITELABEL_GUILD_SET_INDEX_KEY)
                .arg(now)
                .arg(self.user_id.0)
                .query_async::<_, ()>(&mut conn)
                .await?;
            Ok(())
        })
        .await;
    }
}

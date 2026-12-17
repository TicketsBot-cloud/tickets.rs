use std::collections::HashSet;
use std::future::Future;
use std::time::Duration;

use deadpool_redis::{redis, Pool};
use model::Snowflake;
use tracing::warn;

use super::event_forwarding::EventForwarder;
use super::{GatewayError, Result, Shard};

const SADD_CHUNK_SIZE: usize = 1000;

// Longer than the 300s resume window so a resume across a deploy keeps a trusted set
const GUILD_SET_TTL_SECS: usize = 600;
// Writes set the meta TTL first so it never outlives the set; the server counter relies on that

// The read loop also drives heartbeats, so a stalled Redis must not hold it up
const REDIS_TIMEOUT: Duration = Duration::from_millis(500);

// The layout is in the key so old and new pods never share one during a rolling reshard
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

#[cfg(feature = "whitelabel")]
pub(crate) fn whitelabel_guild_set_key(bot_id: u64) -> String {
    format!("tickets:shard_guilds:whitelabel:{}", bot_id)
}

#[cfg(feature = "whitelabel")]
pub(crate) fn whitelabel_guild_set_meta_key(bot_id: u64) -> String {
    format!("tickets:shard_guilds_meta:whitelabel:{}", bot_id)
}

#[cfg(feature = "whitelabel")]
pub(crate) const WHITELABEL_GUILD_SET_INDEX_KEY: &str = "tickets:shard_guilds:whitelabel:index";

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

    pub(crate) async fn replace_guild_set(&self, guild_ids: &[u64]) -> bool {
        let (key, meta_key) = self.guild_set_keys();

        let mut pipe = redis::pipe();
        pipe.atomic().del(&key).ignore();
        for chunk in guild_ids.chunks(SADD_CHUNK_SIZE) {
            pipe.sadd(&key, chunk).ignore();
        }
        pipe.set_ex(
            &meta_key,
            self.identify.data.shard_info.num_shards,
            GUILD_SET_TTL_SECS,
        )
        .ignore();
        pipe.expire(&key, GUILD_SET_TTL_SECS).ignore();

        let replaced = self
            .guild_set_op("replace", async {
                let mut conn = self.redis.get().await?;
                pipe.query_async::<_, ()>(&mut conn).await?;
                Ok(())
            })
            .await;

        // Whatever the set holds now is out of date, so it must not stay trusted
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

        replaced.is_some()
    }

    fn unsaved_guild_ids(&mut self) -> Option<&mut HashSet<u64>> {
        self.session_data.as_mut()?.unsaved_guild_ids.as_mut()
    }

    pub(crate) async fn retry_guild_set(&mut self) {
        let Some(ids) = self.unsaved_guild_ids() else {
            return;
        };
        let ids: Vec<u64> = ids.iter().copied().collect();

        if self.replace_guild_set(&ids).await {
            if let Some(session) = self.session_data.as_mut() {
                session.unsaved_guild_ids = None;
            }
        }
    }

    pub(crate) async fn add_to_guild_set(&mut self, guild_id: Snowflake) {
        if let Some(ids) = self.unsaved_guild_ids() {
            ids.insert(guild_id.0);
        }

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

    pub(crate) async fn remove_from_guild_set(&mut self, guild_id: Snowflake) {
        if let Some(ids) = self.unsaved_guild_ids() {
            ids.remove(&guild_id.0);
        }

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

    pub(crate) async fn refresh_guild_set(&self) -> Option<usize> {
        let (key, meta_key) = self.guild_set_keys();
        let (meta, count) = self
            .guild_set_op("refresh", async {
                let mut conn = self.redis.get().await?;
                let res: (Option<u16>, usize) = redis::pipe()
                    .get(&meta_key)
                    .scard(&key)
                    .expire(&meta_key, GUILD_SET_TTL_SECS)
                    .ignore()
                    .expire(&key, GUILD_SET_TTL_SECS)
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

use super::routes;
use super::shard_count::{
    all_live, group_by_public_shard, guild_set_key, guild_set_meta_key, whitelabel_guild_set_key,
    whitelabel_guild_set_meta_key, HoldTracker, ShardCountState, ShardObservation,
    PUBLISHED_COUNT_KEY, WHITELABEL_GUILD_SET_INDEX_KEY, WHITELABEL_SET_MAX_AGE_SECS,
};
use crate::{Config, CountSource, Error};
use axum::routing::get;
use axum::{Extension, Router};
use cache::Cache;
use deadpool_redis::redis::AsyncCommands;
use deadpool_redis::Pool as RedisPool;
use log::{debug, error, info, warn};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};
use tokio::time::sleep;

#[derive(Serialize, Clone, Debug)]
pub struct ShardInfo {
    pub shard_id: u16,
    pub cluster_id: u16,
    pub guild_count: usize,
    pub latency_ms: u64,
    pub uptime_seconds: u64,
    pub status: String,
    pub last_seen: u64,
}

#[derive(Serialize, Clone, Debug)]
pub struct ClusterInfo {
    pub cluster_id: u16,
    pub shards: Vec<ShardInfo>,
}

#[derive(Serialize, Clone, Debug)]
pub struct ShardsSnapshot {
    pub success: bool,
    pub total_shards: u16,
    pub total_clusters: u16,
    pub connected_shards: u16,
    pub total_guilds: usize,
    pub clusters: Vec<ClusterInfo>,
}

impl Default for ShardsSnapshot {
    fn default() -> Self {
        Self {
            success: true,
            total_shards: 0,
            total_clusters: 0,
            connected_shards: 0,
            total_guilds: 0,
            clusters: Vec::new(),
        }
    }
}

#[derive(Deserialize, Debug)]
struct ShardStatusBlob {
    shard_id: u16,
    cluster_id: u16,
    #[serde(default)]
    cluster_size: u16,
    num_shards: u16,
    guild_count: usize,
    latency_ms: u64,
    connected: bool,
    uptime_seconds: u64,
    last_seen: u64,
}

const STALE_THRESHOLD_SECS: u64 = 45;

pub struct Server<T: Cache> {
    pub config: Config,
    pub cache: T,
    // 0 means nothing to serve yet, which the routes turn into a 503
    pub count: AtomicUsize,
    pub redis: RedisPool,
    pub shards_snapshot: RwLock<ShardsSnapshot>,
}

impl<T: Cache> Server<T> {
    pub fn new(config: Config, cache: T, redis: RedisPool) -> Server<T> {
        Server {
            config,
            cache,
            count: AtomicUsize::new(0),
            redis,
            shards_snapshot: RwLock::new(ShardsSnapshot::default()),
        }
    }

    pub async fn start(self) -> Result<(), Error> {
        let server = Arc::new(self);

        info!("Counting servers from {:?}", server.config.count_source);

        server.clone().start_shard_status_loop();
        match server.config.count_source {
            CountSource::Cache => server.clone().start_update_loop(),
            CountSource::Shards => server.clone().start_shard_count_loop(),
        }

        let app = Router::new()
            .route("/total", get(routes::total_handler::<T>))
            .route("/total/prometheus", get(routes::prometheus_handler::<T>))
            .route("/shards", get(routes::shards_handler::<T>))
            .layer(Extension(server.clone()));

        let addr = &server.config.server_addr[..].parse()?;

        hyper::Server::bind(addr)
            .serve(app.into_make_service())
            .await?;

        Ok(())
    }

    fn start_update_loop(self: Arc<Self>) {
        tokio::spawn(async move {
            loop {
                let count = match self.cache.get_guild_count().await {
                    Ok(v) => v,
                    Err(e) => {
                        error!("Error while getting guild count: {}", e);
                        sleep(Duration::from_secs(5)).await;
                        continue;
                    }
                };

                self.count.store(count, Ordering::Relaxed);

                sleep(Duration::from_secs(15)).await;
            }
        });
    }

    fn start_shard_count_loop(self: Arc<Self>) {
        tokio::spawn(async move {
            let mut state = ShardCountState::default();
            let mut hold = HoldTracker::new(Duration::from_secs(600));
            let mut seeded = false;
            let mut whitelabel_last: Option<usize> = None;

            loop {
                if !seeded {
                    match self.read_published_count().await {
                        Ok(seed) => {
                            seeded = true;
                            if let Some(seed) = seed.filter(|&c| c > 0) {
                                info!("Seeded server count from Redis: {}", seed);
                                let _ = self.count.compare_exchange(
                                    0,
                                    seed,
                                    Ordering::Relaxed,
                                    Ordering::Relaxed,
                                );
                            }
                        }
                        Err(e) => warn!("Failed to read persisted server count: {}", e),
                    }
                }

                let observed_num_shards = self
                    .shards_snapshot
                    .read()
                    .map(|s| s.total_shards)
                    .unwrap_or(0);
                let num_shards = if observed_num_shards > 0 {
                    observed_num_shards
                } else {
                    state.num_shards()
                };

                let observations = if num_shards > 0 {
                    match self.read_guild_sets(num_shards).await {
                        Ok(v) => v,
                        Err(e) => {
                            warn!("Failed to read shard guild sets: {}", e);
                            Vec::new()
                        }
                    }
                } else {
                    Vec::new()
                };

                let counts = match state.update(observed_num_shards, &observations) {
                    Some(public_total) if public_total > 0 => {
                        let whitelabel_only = if !self.config.include_whitelabel {
                            Some(0)
                        } else if !all_live(state.num_shards(), &observations) {
                            // SMISMEMBER reads an expired public set as empty, so every server
                            // on that shard would count as whitelabel only
                            whitelabel_last
                        } else {
                            match self.count_whitelabel_only(state.num_shards()).await {
                                Ok(Some(n)) => {
                                    whitelabel_last = Some(n);
                                    whitelabel_last
                                }
                                Ok(None) => whitelabel_last,
                                Err(e) => {
                                    warn!(
                                        "Failed to count whitelabel-only servers, reusing {:?}: {}",
                                        whitelabel_last, e
                                    );
                                    whitelabel_last
                                }
                            }
                        };

                        // With no whitelabel figure yet, publishing would drop every
                        // whitelabel-only server from the seeded total
                        whitelabel_only.map(|w| (public_total, w))
                    }
                    _ => None,
                };

                match counts {
                    Some((public_total, whitelabel_only)) => {
                        let total = public_total + whitelabel_only;
                        debug!(
                            "Server count {} (public {}, whitelabel only {})",
                            total, public_total, whitelabel_only
                        );

                        hold.published();
                        self.count.store(total, Ordering::Relaxed);
                        seeded = true;
                        if let Err(e) = self.write_published_count(total).await {
                            warn!("Failed to persist server count: {}", e);
                        }
                    }
                    None => {
                        debug!(
                            "Holding the published count (num_shards = {}, whitelabel only = {:?})",
                            state.num_shards(),
                            whitelabel_last
                        );
                        if let Some(held_for) = hold.holding(Instant::now()) {
                            warn!(
                                "Server count held for {}s, untrusted shards for num_shards = {}: {:?}, whitelabel only: {:?}",
                                held_for.as_secs(),
                                state.num_shards(),
                                state.untrusted_shards(),
                                whitelabel_last
                            );
                        }
                    }
                }

                sleep(Duration::from_secs(15)).await;
            }
        });
    }

    async fn read_published_count(&self) -> Result<Option<usize>, Error> {
        let mut conn = self.redis.get().await?;
        Ok(conn.get(PUBLISHED_COUNT_KEY).await?)
    }

    async fn write_published_count(&self, count: usize) -> Result<(), Error> {
        let mut conn = self.redis.get().await?;
        conn.set::<_, _, ()>(PUBLISHED_COUNT_KEY, count).await?;
        Ok(())
    }

    async fn read_guild_sets(
        &self,
        num_shards: u16,
    ) -> Result<Vec<Option<ShardObservation>>, Error> {
        let meta_keys: Vec<String> = (0..num_shards)
            .map(|shard_id| guild_set_meta_key(num_shards, shard_id))
            .collect();

        let mut pipe = deadpool_redis::redis::pipe();
        for shard_id in 0..num_shards {
            pipe.scard(guild_set_key(num_shards, shard_id));
        }

        // The sharder never lets a meta key outlive its set, so a meta read after SCARD proves the
        // set was still live when it was counted
        let mut conn = self.redis.get().await?;
        let counts: Vec<usize> = pipe.query_async(&mut conn).await?;
        let metas: Vec<Option<u16>> = deadpool_redis::redis::cmd("MGET")
            .arg(&meta_keys)
            .query_async(&mut conn)
            .await?;

        Ok(metas
            .into_iter()
            .zip(counts)
            .map(|(meta, count)| Some(ShardObservation { meta, count }))
            .collect())
    }

    async fn count_whitelabel_only(&self, num_shards: u16) -> Result<Option<usize>, Error> {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let cutoff = now.saturating_sub(WHITELABEL_SET_MAX_AGE_SECS);

        let mut conn = self.redis.get().await?;

        let (bot_ids,): (Vec<u64>,) = deadpool_redis::redis::pipe()
            .cmd("ZREMRANGEBYSCORE")
            .arg(WHITELABEL_GUILD_SET_INDEX_KEY)
            .arg("-inf")
            .arg(format!("({}", cutoff))
            .ignore()
            .cmd("ZRANGEBYSCORE")
            .arg(WHITELABEL_GUILD_SET_INDEX_KEY)
            .arg(cutoff)
            .arg("+inf")
            .query_async(&mut conn)
            .await?;

        if bot_ids.is_empty() {
            return Ok(Some(0));
        }

        let meta_keys: Vec<String> = bot_ids
            .iter()
            .map(|&id| whitelabel_guild_set_meta_key(id))
            .collect();
        let metas: Vec<Option<u16>> = deadpool_redis::redis::cmd("MGET")
            .arg(&meta_keys)
            .query_async(&mut conn)
            .await?;

        let trusted: Vec<u64> = bot_ids
            .into_iter()
            .zip(metas)
            .filter_map(|(id, meta)| meta.map(|_| id))
            .collect();

        if trusted.is_empty() {
            return Ok(Some(0));
        }

        let mut pipe = deadpool_redis::redis::pipe();
        for &id in &trusted {
            pipe.smembers(whitelabel_guild_set_key(id));
        }
        let sets: Vec<Vec<u64>> = pipe.query_async(&mut conn).await?;
        let guilds: HashSet<u64> = sets.into_iter().flatten().collect();

        let groups = group_by_public_shard(guilds, num_shards);
        if groups.is_empty() {
            return Ok(Some(0));
        }

        let mut pipe = deadpool_redis::redis::pipe();
        for (&shard_id, ids) in &groups {
            pipe.cmd("SMISMEMBER")
                .arg(guild_set_key(num_shards, shard_id))
                .arg(ids);
        }
        let memberships: Vec<Vec<bool>> = pipe.query_async(&mut conn).await?;

        // Same ordering as read_guild_sets: a meta still live now means SMISMEMBER saw a live set
        let meta_keys: Vec<String> = groups
            .keys()
            .map(|&shard_id| guild_set_meta_key(num_shards, shard_id))
            .collect();
        let metas: Vec<Option<u16>> = deadpool_redis::redis::cmd("MGET")
            .arg(&meta_keys)
            .query_async(&mut conn)
            .await?;
        if metas.iter().any(|&meta| meta != Some(num_shards)) {
            return Ok(None);
        }

        Ok(Some(memberships.iter().flatten().filter(|&&m| !m).count()))
    }

    fn start_shard_status_loop(self: Arc<Self>) {
        tokio::spawn(async move {
            loop {
                if let Err(e) = self.refresh_shard_status().await {
                    warn!("Failed to refresh shard status: {}", e);
                }
                sleep(Duration::from_secs(10)).await;
            }
        });
    }

    async fn refresh_shard_status(&self) -> Result<(), Error> {
        let keys = self.scan_shard_status_keys().await?;

        if keys.is_empty() {
            let snapshot = ShardsSnapshot::default();
            if let Ok(mut guard) = self.shards_snapshot.write() {
                *guard = snapshot;
            }
            return Ok(());
        }

        let mut conn = self.redis.get().await?;
        let values: Vec<Option<String>> = conn.mget(&keys).await?;

        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        let mut blobs: Vec<ShardStatusBlob> = Vec::new();
        for (i, val) in values.into_iter().enumerate() {
            let Some(json_str) = val else { continue };
            match serde_json::from_str::<ShardStatusBlob>(&json_str) {
                Ok(blob) => blobs.push(blob),
                Err(e) => {
                    let key = keys.get(i).map(|k| k.as_str()).unwrap_or("unknown");
                    warn!("Failed to parse shard status blob for key {}: {}", key, e);
                }
            }
        }

        let total: u16 = blobs.iter().map(|b| b.num_shards).max().unwrap_or(0);
        let cluster_size: u16 = blobs
            .iter()
            .map(|b| b.cluster_size)
            .filter(|&cs| cs > 0)
            .max()
            .unwrap_or(0);

        if total == 0 {
            let snapshot = ShardsSnapshot::default();
            if let Ok(mut guard) = self.shards_snapshot.write() {
                *guard = snapshot;
            }
            return Ok(());
        }

        let blob_map: BTreeMap<u16, &ShardStatusBlob> =
            blobs.iter().map(|b| (b.shard_id, b)).collect();

        let mut clusters_map: BTreeMap<u16, Vec<ShardInfo>> = BTreeMap::new();
        let mut connected_count: u16 = 0;
        let mut total_guilds: usize = 0;

        for shard_id in 0..total {
            let (info, is_connected) = match blob_map.get(&shard_id) {
                Some(blob) => {
                    let stale = now.saturating_sub(blob.last_seen) > STALE_THRESHOLD_SECS;
                    let connected = blob.connected && !stale;
                    let status = if connected {
                        "connected".to_string()
                    } else {
                        "disconnected".to_string()
                    };

                    (
                        ShardInfo {
                            shard_id,
                            cluster_id: blob.cluster_id,
                            guild_count: blob.guild_count,
                            latency_ms: blob.latency_ms,
                            uptime_seconds: blob.uptime_seconds,
                            status,
                            last_seen: blob.last_seen,
                        },
                        connected,
                    )
                }
                None => {
                    let cid = shard_id.checked_div(cluster_size).unwrap_or(0);
                    (
                        ShardInfo {
                            shard_id,
                            cluster_id: cid,
                            guild_count: 0,
                            latency_ms: 0,
                            uptime_seconds: 0,
                            status: "disconnected".to_string(),
                            last_seen: 0,
                        },
                        false,
                    )
                }
            };

            if is_connected {
                connected_count += 1;
                total_guilds += info.guild_count;
            }

            clusters_map.entry(info.cluster_id).or_default().push(info);
        }

        let total_clusters = clusters_map.len() as u16;

        let clusters: Vec<ClusterInfo> = clusters_map
            .into_iter()
            .map(|(cluster_id, mut shards)| {
                shards.sort_by_key(|s| s.shard_id);
                ClusterInfo { cluster_id, shards }
            })
            .collect();

        let snapshot = ShardsSnapshot {
            success: true,
            total_shards: total,
            total_clusters,
            connected_shards: connected_count,
            total_guilds,
            clusters,
        };

        if let Ok(mut guard) = self.shards_snapshot.write() {
            *guard = snapshot;
        }

        Ok(())
    }

    async fn scan_shard_status_keys(&self) -> Result<Vec<String>, Error> {
        let mut conn = self.redis.get().await?;
        let mut keys = Vec::new();
        let mut cursor: u64 = 0;
        loop {
            let (next_cursor, batch): (u64, Vec<String>) = deadpool_redis::redis::cmd("SCAN")
                .arg(cursor)
                .arg("MATCH")
                .arg("tickets:shard_status:public:*")
                .arg("COUNT")
                .arg(1000)
                .query_async(&mut conn)
                .await?;
            keys.extend(batch);
            cursor = next_cursor;
            if cursor == 0 {
                break;
            }
        }
        Ok(keys)
    }
}

pub mod billing;
pub mod config;
pub mod crypto;
pub mod models;
pub mod oauth;
pub mod router;
pub mod store;
pub mod store_pg;
pub mod syncer;

use crate::config::CloudConfig;
use crate::crypto::Crypto;
use crate::router::{handle_tcp, AppState};
use crate::store::CloudStore;
use crate::syncer::spawn_scheduler;
use shale_types::Result;
use std::sync::Arc;
use tokio::net::TcpListener;

pub async fn serve_cloud(cfg: CloudConfig, addr: &str) -> Result<()> {
    let crypto = Crypto::from_config(
        &cfg.token_enc_key,
        &cfg.session_secret,
        &cfg.cache_dir,
        cfg.local_mode,
    )?;
    let dsn = if cfg.local_mode { None } else { cfg.database_url.as_deref() };
    let store = CloudStore::open(dsn, &cfg.cache_dir).await?;
    let state = Arc::new(AppState::new(cfg, store, crypto));

    spawn_scheduler(
        Arc::clone(&state.cfg),
        Arc::clone(&state.store),
        Arc::clone(&state.crypto),
    );

    let listener = TcpListener::bind(addr).await?;
    eprintln!(
        "[shale-cloud] listening on http://{addr} (mode={}, engine={})",
        if state.cfg.local_mode { "local" } else { "hosted" },
        state.cfg.engine_url
    );

    let sem = Arc::new(tokio::sync::Semaphore::new(256));
    loop {
        match listener.accept().await {
            Ok((stream, _)) => {
                let Ok(permit) = sem.clone().try_acquire_owned() else {
                    drop(stream);
                    continue;
                };
                let st = Arc::clone(&state);
                tokio::spawn(async move {
                    let _permit = permit;
                    handle_tcp(stream, st).await;
                });
            }
            Err(e) => {
                eprintln!("[shale-cloud] accept error: {e}");
                tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            }
        }
    }
}

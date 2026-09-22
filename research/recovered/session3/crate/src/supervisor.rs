//! Task supervision: every long-running task is spawned through [`spawn_supervised`], which
//! restarts it after a panic or an unexpected exit (with a short, growing delay) and stops
//! restarting once the shutdown has been triggered. A panic is fatal for the task only.

use std::future::Future;
use std::time::Duration;

use tokio::task::JoinHandle;
use tracing::{debug, error, warn};

use crate::shutdown::Shutdown;

/// Spawns `factory()` and keeps it alive until shutdown.
pub fn spawn_supervised<F, Fut>(name: &'static str, shutdown: Shutdown, mut factory: F) -> JoinHandle<()>
where
    F: FnMut() -> Fut + Send + 'static,
    Fut: Future<Output = anyhow::Result<()>> + Send + 'static,
{
    tokio::spawn(async move {
        let mut restarts: u32 = 0;
        loop {
            let handle = tokio::spawn(factory());
            match handle.await {
                Ok(Ok(())) => {
                    if shutdown.is_triggered() {
                        debug!(task = name, "stopped");
                        return;
                    }
                    warn!(task = name, "exited unexpectedly; restarting");
                }
                Ok(Err(e)) => error!(task = name, error = %e, "task failed; restarting"),
                Err(join) => {
                    if join.is_cancelled() {
                        return;
                    }
                    error!(task = name, "task panicked: {join}; restarting");
                }
            }
            if shutdown.is_triggered() {
                return;
            }
            restarts = restarts.saturating_add(1);
            let delay = Duration::from_secs(u64::from(restarts.min(10)));
            tokio::select! {
                _ = tokio::time::sleep(delay) => {}
                _ = shutdown.wait() => return,
            }
        }
    })
}

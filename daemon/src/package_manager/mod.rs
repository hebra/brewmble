use async_trait::async_trait;
use std::future::Future;
use std::io;
use std::process::{Command, Output};
use std::sync::Mutex;
use std::time::Duration;
use tokio::sync::watch;

#[async_trait]
pub trait PackageManager: Send + Sync {
    fn name(&self) -> &str;
    fn version(&self) -> String;
    fn is_available(&self) -> bool;
    async fn get_updates(&self) -> Result<Vec<String>, Box<dyn std::error::Error + Send + Sync>>;
    async fn dry_run_upgrade(
        &self,
    ) -> Result<Vec<String>, Box<dyn std::error::Error + Send + Sync>>;
    async fn full_upgrade(&self) -> Result<(), Box<dyn std::error::Error + Send + Sync>>;
    fn auto_clean(&self) -> Result<(), Box<dyn std::error::Error + Send + Sync>>;
    fn auto_remove(&self) -> Result<(), Box<dyn std::error::Error + Send + Sync>>;
}

pub trait CommandRunner: Send + Sync {
    fn run(&self, program: &str, args: &[&str]) -> io::Result<Output>;
}

pub struct RealCommandRunner;

impl CommandRunner for RealCommandRunner {
    fn run(&self, program: &str, args: &[&str]) -> io::Result<Output> {
        Command::new(program).args(args).output()
    }
}

pub type UpdateCheckResult<T> = Result<T, String>;

/// Shared single-flight machinery for package-manager metadata refreshes.
/// Multiple concurrent callers join one in-flight check; a check that outlives
/// its callers still records its result for later consumers.
pub struct DetachedCheck<T> {
    in_flight: Mutex<Option<watch::Receiver<Option<UpdateCheckResult<T>>>>>,
}

impl<T: Clone + Send + Sync + 'static> DetachedCheck<T> {
    pub fn new() -> Self {
        Self {
            in_flight: Mutex::new(None),
        }
    }

    /// Runs `check` as a detached task if no check is already in progress,
    /// otherwise joins the in-flight check. Returns the shared result.
    pub async fn run<F, Fut>(&self, check: F) -> Result<T, Box<dyn std::error::Error + Send + Sync>>
    where
        F: FnOnce() -> Fut + Send + 'static,
        Fut: Future<Output = Result<T, Box<dyn std::error::Error + Send + Sync>>> + Send,
    {
        let mut rx = {
            let mut in_flight = self.in_flight.lock().unwrap_or_else(|p| p.into_inner());
            match in_flight.as_ref() {
                Some(rx) if rx.borrow().is_none() && rx.has_changed().is_ok() => rx.clone(),
                _ => {
                    let (tx, rx) = watch::channel(None);
                    tokio::spawn(async move {
                        let _ = tx.send(Some(check().await.map_err(|e| e.to_string())));
                    });
                    *in_flight = Some(rx.clone());
                    rx
                }
            }
        };

        let result = rx
            .wait_for(Option::is_some)
            .await
            .map_err(|_| "update check ended without a result")?;
        match result.as_ref() {
            Some(Ok(updates)) => Ok(updates.clone()),
            Some(Err(e)) => Err(e.clone().into()),
            None => unreachable!("wait_for only returns once a result is set"),
        }
    }
}

pub mod apt;
pub mod brew;

pub fn get_package_manager(
    auto_clean: bool,
    auto_remove: bool,
    cache_ttl: Duration,
) -> Box<dyn PackageManager> {
    #[cfg(target_os = "macos")]
    {
        Box::new(brew::Brew::new(auto_clean, auto_remove, cache_ttl))
    }

    #[cfg(not(target_os = "macos"))]
    {
        let brew = brew::Brew::new(auto_clean, auto_remove, cache_ttl);
        if brew.is_available() {
            return Box::new(brew);
        }
        Box::new(apt::Apt::new(auto_clean, auto_remove, cache_ttl))
    }
}

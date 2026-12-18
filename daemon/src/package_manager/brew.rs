use super::{CommandRunner, DetachedCheck, PackageManager, RealCommandRunner};
use async_trait::async_trait;
use std::io;
use std::process::Output;
use std::sync::Arc;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tracing::{error, info, warn};

pub struct Brew {
    pub runner: Arc<dyn CommandRunner>,
    pub auto_clean: bool,
    pub auto_remove: bool,
    pub last_update: Arc<Mutex<Option<Instant>>>,
    pub cache_ttl: Duration,
    in_flight: DetachedCheck<Vec<String>>,
}

impl Brew {
    pub fn new(auto_clean: bool, auto_remove: bool, cache_ttl: Duration) -> Self {
        Self {
            runner: Arc::new(RealCommandRunner),
            auto_clean,
            auto_remove,
            last_update: Arc::new(Mutex::new(None)),
            cache_ttl,
            in_flight: DetachedCheck::new(),
        }
    }

    #[cfg(test)]
    fn with_runner(
        runner: Arc<dyn CommandRunner>,
        auto_clean: bool,
        auto_remove: bool,
        cache_ttl: Duration,
    ) -> Self {
        Self {
            runner,
            auto_clean,
            auto_remove,
            last_update: Arc::new(Mutex::new(None)),
            cache_ttl,
            in_flight: DetachedCheck::new(),
        }
    }
}

impl Default for Brew {
    fn default() -> Self {
        Self::new(false, false, Duration::from_secs(360 * 60))
    }
}

#[cfg(target_os = "macos")]
fn effective_uid() -> u32 {
    unsafe { libc::geteuid() }
}

#[cfg(not(target_os = "macos"))]
fn effective_uid() -> u32 {
    0
}

fn brew_available(euid: u32, version_probe: impl FnOnce() -> io::Result<Output>) -> bool {
    #[cfg(target_os = "macos")]
    if euid == 0 {
        warn!(
            "Homebrew is not supported when the daemon runs as root; use a non-root service account"
        );
        return false;
    }
    #[cfg(not(target_os = "macos"))]
    let _ = euid;

    match version_probe() {
        Ok(output) => output.status.success(),
        Err(_) => false,
    }
}

impl Brew {
    fn run_brew(&self, args: &[&str]) -> io::Result<Output> {
        let paths = ["brew", "/opt/homebrew/bin/brew", "/usr/local/bin/brew"];
        let mut last_err = None;

        for path in paths {
            match self.runner.run(path, args) {
                Ok(output) => return Ok(output),
                Err(e) => last_err = Some(e),
            }
        }

        Err(last_err.unwrap_or_else(|| io::Error::new(io::ErrorKind::NotFound, "brew not found")))
    }

    async fn run_brew_async(&self, args: &'static [&'static str]) -> io::Result<Output> {
        let runner = self.runner.clone();
        tokio::task::spawn_blocking(move || {
            let paths = ["brew", "/opt/homebrew/bin/brew", "/usr/local/bin/brew"];
            let mut last_err = None;
            for path in paths {
                match runner.run(path, args) {
                    Ok(output) => return Ok(output),
                    Err(e) => last_err = Some(e),
                }
            }
            Err(last_err
                .unwrap_or_else(|| io::Error::new(io::ErrorKind::NotFound, "brew not found")))
        })
        .await
        .map_err(|e| io::Error::new(io::ErrorKind::Other, e))?
    }
}

async fn check_updates(
    runner: Arc<dyn CommandRunner>,
    last_update: Arc<Mutex<Option<Instant>>>,
    cache_ttl: Duration,
) -> Result<Vec<String>, Box<dyn std::error::Error + Send + Sync>> {
    let should_update = {
        let last_update = last_update.lock().unwrap_or_else(|p| p.into_inner());
        match *last_update {
            Some(last) if cache_ttl.as_secs() > 0 => last.elapsed() >= cache_ttl,
            _ => true,
        }
    };

    if should_update {
        info!("updating brew formulae...");
        let output = run_brew_blocking(runner.clone(), &["update"]).await?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let err_msg = format!(
                "brew update failed with status: {}. stderr: {}",
                output.status, stderr
            );
            error!("{}", err_msg);
            return Err(err_msg.into());
        }
        let mut last_update = last_update.lock().unwrap_or_else(|p| p.into_inner());
        *last_update = Some(Instant::now());
    } else {
        info!(
            "brew cache is still valid (TTL: {} mins), skipping update",
            cache_ttl.as_secs() / 60
        );
    }

    info!("determining available updates...");
    let output = run_brew_blocking(runner, &["outdated", "--quiet"]).await?;

    if !output.status.success() {
        let err_msg = format!(
            "brew outdated failed with status: {}. stderr: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        );
        error!("{}", err_msg);
        return Err(err_msg.into());
    }

    let updates: Vec<String> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|s| s.to_string())
        .filter(|s| !s.is_empty())
        .collect();

    info!("found {} available updates", updates.len());
    Ok(updates)
}

async fn run_brew_blocking(
    runner: Arc<dyn CommandRunner>,
    args: &'static [&'static str],
) -> io::Result<Output> {
    tokio::task::spawn_blocking(move || {
        let paths = ["brew", "/opt/homebrew/bin/brew", "/usr/local/bin/brew"];
        let mut last_err = None;
        for path in paths {
            match runner.run(path, args) {
                Ok(output) => return Ok(output),
                Err(e) => last_err = Some(e),
            }
        }
        Err(last_err.unwrap_or_else(|| io::Error::new(io::ErrorKind::NotFound, "brew not found")))
    })
    .await
    .map_err(|e| io::Error::new(io::ErrorKind::Other, e))?
}

#[async_trait]
impl PackageManager for Brew {
    fn name(&self) -> &str {
        "brew"
    }

    fn version(&self) -> String {
        self.run_brew(&["--version"])
            .map(|output| {
                String::from_utf8_lossy(&output.stdout)
                    .lines()
                    .next()
                    .unwrap_or("unknown")
                    .to_string()
            })
            .unwrap_or_else(|_| "unknown".to_string())
    }

    fn is_available(&self) -> bool {
        brew_available(effective_uid(), || self.run_brew(&["--version"]))
    }

    async fn get_updates(&self) -> Result<Vec<String>, Box<dyn std::error::Error + Send + Sync>> {
        info!("joining brew update check");
        let runner = self.runner.clone();
        let last_update = self.last_update.clone();
        let cache_ttl = self.cache_ttl;
        self.in_flight
            .run(move || check_updates(runner, last_update, cache_ttl))
            .await
    }

    async fn dry_run_upgrade(
        &self,
    ) -> Result<Vec<String>, Box<dyn std::error::Error + Send + Sync>> {
        self.get_updates().await
    }

    async fn full_upgrade(&self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        info!("starting brew upgrade");
        let output = self.run_brew_async(&["upgrade"]).await;

        match output {
            Ok(output) => {
                if output.status.success() {
                    info!("brew upgrade completed successfully");
                    self.run_cleanup();
                    Ok(())
                } else {
                    let err_msg = format!(
                        "brew upgrade failed with status: {}. stderr: {}",
                        output.status,
                        String::from_utf8_lossy(&output.stderr)
                    );
                    error!("{}", err_msg);
                    Err(err_msg.into())
                }
            }
            Err(e) => {
                let err_msg = format!("failed to execute brew upgrade: {e}");
                error!("{}", err_msg);
                Err(err_msg.into())
            }
        }
    }

    fn auto_clean(&self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        info!("running brew cleanup");
        let output = self.run_brew(&["cleanup"])?;
        if output.status.success() {
            info!("brew cleanup completed successfully");
            Ok(())
        } else {
            let err_msg = format!(
                "brew cleanup failed with status: {}. stderr: {}",
                output.status,
                String::from_utf8_lossy(&output.stderr)
            );
            error!("{}", err_msg);
            Err(err_msg.into())
        }
    }

    fn auto_remove(&self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        info!("running brew autoremove");
        let output = self.run_brew(&["autoremove"])?;
        if output.status.success() {
            info!("brew autoremove completed successfully");
            Ok(())
        } else {
            let err_msg = format!(
                "brew autoremove failed with status: {}. stderr: {}",
                output.status,
                String::from_utf8_lossy(&output.stderr)
            );
            error!("{}", err_msg);
            Err(err_msg.into())
        }
    }
}

impl Brew {
    fn run_cleanup(&self) {
        if self.auto_clean {
            if let Err(e) = self.auto_clean() {
                warn!("auto-clean failed, continuing: {e}");
            }
        }
        if self.auto_remove {
            if let Err(e) = self.auto_remove() {
                warn!("auto-remove failed, continuing: {e}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;
    use std::os::unix::process::ExitStatusExt;
    use std::process::{ExitStatus, Output};

    struct MockRunner {
        success: bool,
        stdout: String,
        stderr: String,
    }

    impl CommandRunner for MockRunner {
        fn run(&self, program: &str, args: &[&str]) -> io::Result<Output> {
            if program == "brew" && args.contains(&"outdated") {
                if self.success {
                    return Ok(Output {
                        status: ExitStatus::from_raw(0),
                        stdout: self.stdout.as_bytes().to_vec(),
                        stderr: "".as_bytes().to_vec(),
                    });
                } else {
                    return Ok(Output {
                        status: ExitStatus::from_raw(1 << 8),
                        stdout: "".as_bytes().to_vec(),
                        stderr: self.stderr.as_bytes().to_vec(),
                    });
                }
            }

            Ok(Output {
                status: ExitStatus::from_raw(if self.success { 0 } else { 1 << 8 }),
                stdout: self.stdout.as_bytes().to_vec(),
                stderr: self.stderr.as_bytes().to_vec(),
            })
        }
    }

    #[test]
    fn test_brew_available_non_root_success() {
        let probe = || {
            Ok(Output {
                status: ExitStatus::from_raw(0),
                stdout: b"Homebrew 4.0.0".to_vec(),
                stderr: vec![],
            })
        };
        assert!(brew_available(1000, probe));
    }

    #[test]
    fn test_brew_available_non_root_command_failure() {
        let probe = || {
            Ok(Output {
                status: ExitStatus::from_raw(1 << 8),
                stdout: vec![],
                stderr: vec![],
            })
        };
        assert!(!brew_available(1000, probe));
    }

    #[test]
    fn test_brew_available_version_probe_error() {
        let probe = || Err(io::Error::new(io::ErrorKind::NotFound, "brew not found"));
        assert!(!brew_available(1000, probe));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn test_brew_available_macos_root_rejected() {
        let probe = || {
            Ok(Output {
                status: ExitStatus::from_raw(0),
                stdout: b"Homebrew 4.0.0".to_vec(),
                stderr: vec![],
            })
        };
        assert!(!brew_available(0, probe));
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn test_brew_available_non_macos_uid_zero_unaffected() {
        let probe = || {
            Ok(Output {
                status: ExitStatus::from_raw(0),
                stdout: b"Homebrew 4.0.0".to_vec(),
                stderr: vec![],
            })
        };
        assert!(brew_available(0, probe));
    }

    #[test]
    fn test_brew_name() {
        let brew = Brew::default();
        assert_eq!(brew.name(), "brew");
    }

    #[test]
    fn test_brew_version() {
        let runner = MockRunner {
            success: true,
            stdout: "Homebrew 3.3.16\n".to_string(),
            stderr: "".to_string(),
        };
        let brew = Brew {
            runner: Arc::new(runner),
            auto_clean: false,
            auto_remove: false,
            last_update: Arc::new(Mutex::new(None)),
            cache_ttl: Duration::from_secs(360 * 60),
            in_flight: DetachedCheck::new(),
        };
        assert_eq!(brew.version(), "Homebrew 3.3.16");
    }

    #[tokio::test]
    async fn test_brew_get_updates_success() {
        let runner = MockRunner {
            success: true,
            stdout: "pkg1\npkg2\n".to_string(),
            stderr: "".to_string(),
        };
        let brew = Brew {
            runner: Arc::new(runner),
            auto_clean: false,
            auto_remove: false,
            last_update: Arc::new(Mutex::new(None)),
            cache_ttl: Duration::from_secs(360 * 60),
            in_flight: DetachedCheck::new(),
        };
        let updates = brew.get_updates().await.unwrap();
        assert_eq!(updates, vec!["pkg1", "pkg2"]);
    }

    #[tokio::test]
    async fn test_brew_get_updates_failure() {
        let runner = MockRunner {
            success: false,
            stdout: "".to_string(),
            stderr: "brew error".to_string(),
        };
        let brew = Brew {
            runner: Arc::new(runner),
            auto_clean: false,
            auto_remove: false,
            last_update: Arc::new(Mutex::new(None)),
            cache_ttl: Duration::from_secs(360 * 60),
            in_flight: DetachedCheck::new(),
        };
        let result = brew.get_updates().await;
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("brew error"));
    }

    #[tokio::test]
    async fn test_brew_dry_run_upgrade_success() {
        let runner = MockRunner {
            success: true,
            stdout: "pkg1\npkg2\n".to_string(),
            stderr: "".to_string(),
        };
        let brew = Brew {
            runner: Arc::new(runner),
            auto_clean: false,
            auto_remove: false,
            last_update: Arc::new(Mutex::new(None)),
            cache_ttl: Duration::from_secs(360 * 60),
            in_flight: DetachedCheck::new(),
        };
        let updates = brew.dry_run_upgrade().await.unwrap();
        assert_eq!(updates, vec!["pkg1", "pkg2"]);
    }

    #[tokio::test]
    async fn test_brew_full_upgrade_success() {
        let runner = MockRunner {
            success: true,
            stdout: "".to_string(),
            stderr: "".to_string(),
        };
        let brew = Brew {
            runner: Arc::new(runner),
            auto_clean: false,
            auto_remove: false,
            last_update: Arc::new(Mutex::new(None)),
            cache_ttl: Duration::from_secs(360 * 60),
            in_flight: DetachedCheck::new(),
        };
        assert!(brew.full_upgrade().await.is_ok());
    }

    #[tokio::test]
    async fn test_brew_get_updates_caching() {
        use std::sync::Arc;

        struct TrackingRunner {
            calls: Arc<Mutex<Vec<String>>>,
        }
        impl CommandRunner for TrackingRunner {
            fn run(&self, program: &str, args: &[&str]) -> io::Result<Output> {
                let mut calls = self.calls.lock().unwrap();
                calls.push(format!("{} {}", program, args.join(" ")));
                Ok(Output {
                    status: ExitStatus::from_raw(0),
                    stdout: b"pkg1\n".to_vec(),
                    stderr: b"".to_vec(),
                })
            }
        }

        let calls = Arc::new(Mutex::new(Vec::new()));
        let runner = TrackingRunner {
            calls: calls.clone(),
        };
        let brew = Brew {
            runner: Arc::new(runner),
            auto_clean: false,
            auto_remove: false,
            last_update: Arc::new(Mutex::new(None)),
            cache_ttl: Duration::from_secs(60), // 1 minute
            in_flight: DetachedCheck::new(),
        };

        // First call - should run update
        let _ = brew.get_updates().await.unwrap();
        {
            let c = calls.lock().unwrap();
            assert!(c.iter().any(|s| s.contains("brew update")));
            assert_eq!(c.len(), 2); // update and outdated
        }

        // Second call - should NOT run update
        calls.lock().unwrap().clear();
        let _ = brew.get_updates().await.unwrap();
        {
            let c = calls.lock().unwrap();
            assert!(!c.iter().any(|s| s.contains("brew update")));
            assert!(c.iter().any(|s| s.contains("outdated")));
            assert_eq!(c.len(), 1);
        }

        // Force update with TTL 0
        let calls2 = Arc::new(Mutex::new(Vec::new()));
        let runner2 = TrackingRunner {
            calls: calls2.clone(),
        };
        let brew2 = Brew {
            runner: Arc::new(runner2),
            auto_clean: false,
            auto_remove: false,
            last_update: Arc::new(Mutex::new(None)),
            cache_ttl: Duration::from_secs(0),
            in_flight: DetachedCheck::new(),
        };
        let _ = brew2.get_updates().await.unwrap();
        {
            let c = calls2.lock().unwrap();
            assert!(c.iter().any(|s| s.contains("brew update")));
        }
    }

    #[tokio::test]
    async fn test_brew_full_upgrade_runs_cleanup_when_enabled() {
        use std::sync::Arc;

        struct TrackingRunner {
            calls: Arc<Mutex<Vec<String>>>,
        }
        impl CommandRunner for TrackingRunner {
            fn run(&self, program: &str, args: &[&str]) -> io::Result<Output> {
                let mut calls = self.calls.lock().unwrap();
                calls.push(format!("{} {}", program, args.join(" ")));
                Ok(Output {
                    status: ExitStatus::from_raw(0),
                    stdout: b"".to_vec(),
                    stderr: b"".to_vec(),
                })
            }
        }

        let calls = Arc::new(Mutex::new(Vec::new()));
        let runner = TrackingRunner {
            calls: calls.clone(),
        };
        let brew = Brew {
            runner: Arc::new(runner),
            auto_clean: true,
            auto_remove: true,
            last_update: Arc::new(Mutex::new(None)),
            cache_ttl: Duration::from_secs(360 * 60),
            in_flight: DetachedCheck::new(),
        };

        assert!(brew.full_upgrade().await.is_ok());

        let c = calls.lock().unwrap();
        assert!(c.iter().any(|s| s.contains("brew upgrade")));
        assert!(c.iter().any(|s| s.contains("brew cleanup")));
        assert!(c.iter().any(|s| s.contains("brew autoremove")));
    }

    #[tokio::test]
    async fn test_brew_full_upgrade_skips_cleanup_when_disabled() {
        use std::sync::Arc;

        struct TrackingRunner {
            calls: Arc<Mutex<Vec<String>>>,
        }
        impl CommandRunner for TrackingRunner {
            fn run(&self, program: &str, args: &[&str]) -> io::Result<Output> {
                let mut calls = self.calls.lock().unwrap();
                calls.push(format!("{} {}", program, args.join(" ")));
                Ok(Output {
                    status: ExitStatus::from_raw(0),
                    stdout: b"".to_vec(),
                    stderr: b"".to_vec(),
                })
            }
        }

        let calls = Arc::new(Mutex::new(Vec::new()));
        let runner = TrackingRunner {
            calls: calls.clone(),
        };
        let brew = Brew {
            runner: Arc::new(runner),
            auto_clean: false,
            auto_remove: false,
            last_update: Arc::new(Mutex::new(None)),
            cache_ttl: Duration::from_secs(360 * 60),
            in_flight: DetachedCheck::new(),
        };

        assert!(brew.full_upgrade().await.is_ok());

        let c = calls.lock().unwrap();
        assert!(c.iter().any(|s| s.contains("brew upgrade")));
        assert!(!c.iter().any(|s| s.contains("brew cleanup")));
        assert!(!c.iter().any(|s| s.contains("brew autoremove")));
    }

    /// Records calls and blocks every command until the gate opens.
    struct GatedRunner {
        calls: Arc<Mutex<Vec<String>>>,
        gate: Arc<(Mutex<bool>, std::sync::Condvar)>,
        update_succeeds: bool,
    }

    impl GatedRunner {
        fn new(update_succeeds: bool) -> Self {
            Self {
                calls: Arc::new(Mutex::new(Vec::new())),
                gate: Arc::new((Mutex::new(false), std::sync::Condvar::new())),
                update_succeeds,
            }
        }

        fn open(gate: &(Mutex<bool>, std::sync::Condvar)) {
            *gate.0.lock().unwrap() = true;
            gate.1.notify_all();
        }
    }

    impl CommandRunner for GatedRunner {
        fn run(&self, program: &str, args: &[&str]) -> io::Result<Output> {
            self.calls
                .lock()
                .unwrap()
                .push(format!("{} {}", program, args.join(" ")));
            let (open, cvar) = &*self.gate;
            let _open = cvar
                .wait_while(open.lock().unwrap(), |open| !*open)
                .unwrap();
            let ok = self.update_succeeds || !args.contains(&"update");
            Ok(Output {
                status: ExitStatus::from_raw(if ok { 0 } else { 1 << 8 }),
                stdout: b"pkg1\n".to_vec(),
                stderr: b"".to_vec(),
            })
        }
    }

    async fn wait_for_calls(calls: &Mutex<Vec<String>>, n: usize) {
        while calls.lock().unwrap().len() < n {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn test_brew_concurrent_get_updates_share_one_check() {
        let runner = GatedRunner::new(true);
        let calls = runner.calls.clone();
        let gate = runner.gate.clone();
        let brew = Brew::with_runner(Arc::new(runner), false, false, Duration::from_secs(60));

        let (status, dry_run, ()) =
            tokio::join!(brew.get_updates(), brew.dry_run_upgrade(), async {
                wait_for_calls(&calls, 1).await;
                GatedRunner::open(&gate);
            });

        assert_eq!(status.unwrap(), vec!["pkg1"]);
        assert_eq!(dry_run.unwrap(), vec!["pkg1"]);
        assert_eq!(
            *calls.lock().unwrap(),
            vec!["brew update", "brew outdated --quiet"]
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn test_brew_timed_out_check_keeps_running_and_is_joined() {
        let runner = GatedRunner::new(true);
        let calls = runner.calls.clone();
        let gate = runner.gate.clone();
        let brew = Brew::with_runner(Arc::new(runner), false, false, Duration::from_secs(60));

        // Simulates the HTTP TimeoutLayer dropping the request future.
        let timed_out = tokio::time::timeout(Duration::from_millis(50), brew.get_updates()).await;
        assert!(timed_out.is_err());

        let (retry, ()) = tokio::join!(brew.get_updates(), async {
            wait_for_calls(&calls, 1).await;
            GatedRunner::open(&gate);
        });

        assert_eq!(retry.unwrap(), vec!["pkg1"]);
        assert_eq!(
            *calls.lock().unwrap(),
            vec!["brew update", "brew outdated --quiet"]
        );
        assert!(brew.last_update.lock().unwrap().is_some());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn test_brew_abandoned_check_still_records_successful_update() {
        let runner = GatedRunner::new(true);
        let calls = runner.calls.clone();
        let gate = runner.gate.clone();
        let brew = Brew::with_runner(Arc::new(runner), false, false, Duration::from_secs(60));

        let timed_out = tokio::time::timeout(Duration::from_millis(50), brew.get_updates()).await;
        assert!(timed_out.is_err());
        GatedRunner::open(&gate);
        wait_for_calls(&calls, 2).await;
        while brew.last_update.lock().unwrap().is_none() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }

        // The next request starts a fresh check but reuses the cached update.
        calls.lock().unwrap().clear();
        assert_eq!(brew.get_updates().await.unwrap(), vec!["pkg1"]);
        assert_eq!(*calls.lock().unwrap(), vec!["brew outdated --quiet"]);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn test_brew_failed_update_shares_error_and_leaves_cache_stale() {
        let runner = GatedRunner::new(false);
        let calls = runner.calls.clone();
        let gate = runner.gate.clone();
        let brew = Brew::with_runner(Arc::new(runner), false, false, Duration::from_secs(60));

        let (first, second, ()) = tokio::join!(brew.get_updates(), brew.get_updates(), async {
            wait_for_calls(&calls, 1).await;
            GatedRunner::open(&gate);
        });

        for result in [first, second] {
            assert!(
                result
                    .unwrap_err()
                    .to_string()
                    .contains("brew update failed")
            );
        }
        assert_eq!(*calls.lock().unwrap(), vec!["brew update"]);
        assert!(brew.last_update.lock().unwrap().is_none());

        // A failed check isn't reused; the next request retries the update.
        assert!(brew.get_updates().await.is_err());
        assert_eq!(*calls.lock().unwrap(), vec!["brew update", "brew update"]);
    }

    #[tokio::test]
    async fn test_brew_full_upgrade_cleanup_failure_does_not_fail_upgrade() {
        use std::sync::Arc;

        struct FailingCleanupRunner {
            calls: Arc<Mutex<Vec<String>>>,
        }
        impl CommandRunner for FailingCleanupRunner {
            fn run(&self, program: &str, args: &[&str]) -> io::Result<Output> {
                let mut calls = self.calls.lock().unwrap();
                calls.push(format!("{} {}", program, args.join(" ")));
                if program == "brew" && args.contains(&"cleanup") {
                    Ok(Output {
                        status: ExitStatus::from_raw(1 << 8),
                        stdout: b"".to_vec(),
                        stderr: b"cleanup failed".to_vec(),
                    })
                } else {
                    Ok(Output {
                        status: ExitStatus::from_raw(0),
                        stdout: b"".to_vec(),
                        stderr: b"".to_vec(),
                    })
                }
            }
        }

        let calls = Arc::new(Mutex::new(Vec::new()));
        let runner = FailingCleanupRunner {
            calls: calls.clone(),
        };
        let brew = Brew {
            runner: Arc::new(runner),
            auto_clean: true,
            auto_remove: false,
            last_update: Arc::new(Mutex::new(None)),
            cache_ttl: Duration::from_secs(360 * 60),
            in_flight: DetachedCheck::new(),
        };

        assert!(brew.full_upgrade().await.is_ok());

        let c = calls.lock().unwrap();
        assert!(c.iter().any(|s| s.contains("brew upgrade")));
        assert!(c.iter().any(|s| s.contains("brew cleanup")));
    }
}

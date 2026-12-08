//! Runner processes: one JVM per job, each in its own working directory (upstream reads its
//! game data from `./data` and the LeekScript compiler writes under `./ai`).

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};

use super::build::{BuildState, copy_tree, java_home_binary};
use super::{ExecArgs, Paths};

/// Main class of our runner.
const RUNNER_MAIN: &str = "oracle.FightRunner";

/// Consecutive crashes after which a worker gives up.
const MAX_CONSECUTIVE_CRASHES: usize = 3;

/// JVM options: `ORACLE_JAVA_OPTS` (whitespace-separated) or a 2 GiB heap. Upstream's tests run
/// with `-XX:-OmitStackTraceInFastThrow`, as its production worker does.
fn java_opts() -> Vec<String> {
    std::env::var("ORACLE_JAVA_OPTS")
        .map(|o| o.split_whitespace().map(str::to_owned).collect())
        .unwrap_or_else(|_| {
            vec![
                "-Xmx2g".to_owned(),
                "-Xss16m".to_owned(),
                "-XX:-OmitStackTraceInFastThrow".to_owned(),
            ]
        })
}

/// One runner process.
struct Worker {
    child: Child,
    stdin: Option<ChildStdin>,
    stdout: BufReader<ChildStdout>,
}

impl Worker {
    fn spawn(state: &BuildState, dir: &Path, data: &Path, timeout_ms: u64) -> Result<Self> {
        fs::create_dir_all(dir)?;
        copy_tree(data, &dir.join("data"))?;
        let log = fs::File::options()
            .create(true)
            .append(true)
            .open(dir.join("stderr.log"))?;
        let mut child = Command::new(java_home_binary("java"))
            .args(java_opts())
            .arg("-cp")
            .arg(state.classpath()?)
            .arg(RUNNER_MAIN)
            .arg("--timeout-ms")
            .arg(timeout_ms.to_string())
            .current_dir(dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(log)
            .spawn()
            .context("starting java")?;
        let stdin = child.stdin.take();
        let stdout = BufReader::new(child.stdout.take().context("no stdout")?);
        Ok(Self {
            child,
            stdin,
            stdout,
        })
    }

    /// The response line, or `None` if the process died.
    fn request(&mut self, line: &str) -> Option<String> {
        let stdin = self.stdin.as_mut()?;
        writeln!(stdin, "{line}").ok()?;
        stdin.flush().ok()?;
        let mut response = String::new();
        match self.stdout.read_line(&mut response) {
            Ok(n) if n > 0 => Some(response.trim_end().to_owned()),
            _ => None,
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        drop(self.stdin.take());
        if self.child.wait().is_err() {
            let _ = self.child.kill();
        }
    }
}

/// The response for a request whose process died.
fn crash_response(request: &str) -> String {
    let id = serde_json::from_str::<Value>(request)
        .ok()
        .and_then(|v| v.get("id").cloned())
        .unwrap_or(Value::Null);
    json!({ "id": id, "record": null, "winner": null, "exception": "ORACLE_CRASH" }).to_string()
}

/// Runs scenarios on `exec.jobs` runner processes; responses in request order.
pub fn run_requests(
    paths: &Paths,
    state: &BuildState,
    data: &Path,
    requests: &[String],
    exec: &ExecArgs,
) -> Result<Vec<String>> {
    let total = requests.len();
    let jobs = exec.jobs.clamp(1, total.max(1));
    let next = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);
    let responses = Mutex::new(vec![String::new(); total]);
    let progress = total > 20;
    std::thread::scope(|scope| -> Result<()> {
        let handles: Vec<_> = (0..jobs)
            .map(|job| {
                let (next, done, responses) = (&next, &done, &responses);
                scope.spawn(move || -> Result<()> {
                    let dir = paths.build.join("work").join(job.to_string());
                    let mut worker: Option<Worker> = None;
                    let mut crashes = 0;
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        if i >= total {
                            return Ok(());
                        }
                        let current = match worker.as_mut() {
                            Some(w) => w,
                            None => {
                                worker.insert(Worker::spawn(state, &dir, data, exec.timeout_ms)?)
                            }
                        };
                        let response = match current.request(&requests[i]) {
                            Some(response) => {
                                crashes = 0;
                                if response.contains("\"fatal\":true") {
                                    worker = None;
                                }
                                response
                            }
                            None => {
                                worker = None;
                                crashes += 1;
                                ensure!(
                                    crashes < MAX_CONSECUTIVE_CRASHES,
                                    "the runner keeps dying, see {}",
                                    dir.join("stderr.log").display()
                                );
                                crash_response(&requests[i])
                            }
                        };
                        responses.lock().map_err(|_| anyhow::anyhow!("poisoned"))?[i] = response;
                        let n = done.fetch_add(1, Ordering::Relaxed) + 1;
                        if progress && (n % 50 == 0 || n == total) {
                            eprintln!("{n}/{total}");
                        }
                    }
                })
            })
            .collect();
        for handle in handles {
            handle
                .join()
                .map_err(|_| anyhow::anyhow!("worker panicked"))??;
        }
        Ok(())
    })?;
    responses
        .into_inner()
        .map_err(|_| anyhow::anyhow!("poisoned"))
}

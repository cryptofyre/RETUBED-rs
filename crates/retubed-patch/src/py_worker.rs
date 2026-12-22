use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

#[derive(Serialize)]
struct WorkerRequest<'a> {
    cmd: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    patch: Option<&'a str>,
}

#[derive(Deserialize)]
struct WorkerResponse {
    #[serde(default)]
    rc: i32,
    #[serde(default)]
    output: String,
    #[serde(default)]
    ok: bool,
}

/// Persistent Python worker running `recomp/recomplib/patch_worker.py`.
/// Keeps `ugate_shim`'s cache and thread pool alive across all patches.
pub struct PyWorker {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

impl PyWorker {
    pub fn spawn(
        python_exe: &str,
        worker_script: &Path,
        port_dir: &Path,
        cwd: &Path,
        env: &BTreeMap<String, String>,
    ) -> Result<Self> {
        let mut child = Command::new(python_exe)
            .arg("-u")
            .arg(worker_script)
            .arg(port_dir)
            .current_dir(cwd)
            .env_clear()
            .envs(env)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .with_context(|| format!("spawn python patch worker {}", worker_script.display()))?;

        let stdin = child.stdin.take().context("worker stdin")?;
        let stdout = BufReader::new(child.stdout.take().context("worker stdout")?);
        Ok(Self {
            child,
            stdin,
            stdout,
        })
    }

    pub fn run_patch(&mut self, patch_path: &Path) -> Result<(i32, String)> {
        let patch_str = patch_path.to_string_lossy();
        let req = WorkerRequest {
            cmd: "run",
            patch: Some(&patch_str),
        };
        let mut line = serde_json::to_string(&req)?;
        line.push('\n');
        self.stdin
            .write_all(line.as_bytes())
            .context("write to patch worker")?;
        self.stdin.flush()?;

        let mut resp_line = String::new();
        let n = self
            .stdout
            .read_line(&mut resp_line)
            .context("read from patch worker")?;
        if n == 0 {
            bail!("python patch worker exited unexpectedly");
        }
        let resp: WorkerResponse = serde_json::from_str(&resp_line)
            .with_context(|| format!("bad JSON from patch worker: {resp_line:?}"))?;
        Ok((resp.rc, resp.output))
    }

    pub fn shutdown(mut self) -> Result<()> {
        let req = WorkerRequest {
            cmd: "shutdown",
            patch: None,
        };
        if let Ok(mut line) = serde_json::to_string(&req) {
            line.push('\n');
            let _ = self.stdin.write_all(line.as_bytes());
            let _ = self.stdin.flush();
            let mut resp_line = String::new();
            if self.stdout.read_line(&mut resp_line).is_ok() {
                let _ = serde_json::from_str::<WorkerResponse>(&resp_line).map(|r| r.ok);
            }
        }
        let _ = self.child.wait();
        Ok(())
    }
}

impl Drop for PyWorker {
    fn drop(&mut self) {
        let req = "{\"cmd\":\"shutdown\"}\n";
        let _ = self.stdin.write_all(req.as_bytes());
        let _ = self.stdin.flush();
        let _ = self.child.try_wait();
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Fallback per-patch subprocess runner calling `recomp/recomplib/patchrun.py` directly.
pub fn run_patch_subprocess(
    python_exe: &str,
    patchrun_script: &Path,
    patch_path: &Path,
    cwd: &Path,
    env: &BTreeMap<String, String>,
) -> Result<(i32, String)> {
    let out = Command::new(python_exe)
        .arg(patchrun_script)
        .arg(patch_path)
        .current_dir(cwd)
        .env_clear()
        .envs(env)
        .output()
        .with_context(|| format!("run patchrun.py on {}", patch_path.display()))?;
    let mut combined = out.stdout;
    combined.extend_from_slice(&out.stderr);
    let rc = out.status.code().unwrap_or(1);
    Ok((rc, String::from_utf8_lossy(&combined).into_owned()))
}

pub fn default_worker_script(port_root: &Path) -> PathBuf {
    retubed_core::util::runtime_dir(port_root)
        .join("recomplib")
        .join("patch_worker.py")
}

pub fn default_patchrun_script(port_root: &Path) -> PathBuf {
    retubed_core::util::runtime_dir(port_root)
        .join("recomplib")
        .join("patchrun.py")
}

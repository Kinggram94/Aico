//! Agent 后台任务（Job）系统：让长命令在后台执行，不阻塞聊天轮。
//! MVP 仅 shell worker；后续可扩展 http_poll / comfyui 观察器（对标 cat-chat naiba/jobs.py）。

use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

use serde::Serialize;

use crate::error::{AppError, AppResult};
use crate::models::now_ms;

const MAX_OUTPUT_LINES: usize = 500;
const MAX_KEPT_JOBS: usize = 50;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JobView {
    pub id: String,
    pub label: String,
    pub kind: String,
    pub status: String,
    pub exit_code: Option<i32>,
    pub started_at: i64,
    pub finished_at: Option<i64>,
    pub output_tail: Vec<String>,
}

struct JobInner {
    id: String,
    label: String,
    kind: String,
    state: Mutex<JobState>,
    output: Mutex<VecDeque<String>>,
    pid: Mutex<Option<u32>>,
    kill_requested: Mutex<bool>,
    started_at: i64,
}

#[derive(Default)]
struct JobState {
    status: String,
    exit_code: Option<i32>,
    finished_at: Option<i64>,
}

#[derive(Default)]
pub struct JobManager {
    jobs: Arc<Mutex<HashMap<String, Arc<JobInner>>>>,
    order: Arc<Mutex<VecDeque<String>>>,
}

impl JobManager {
    /// 在后台执行一条 shell 命令并立即返回 job id。
    /// 输出逐行采集（保留最近 MAX_OUTPUT_LINES 行），进程退出时更新状态。
    pub fn spawn_shell(
        &self,
        label: String,
        command: String,
        cwd: Option<PathBuf>,
    ) -> AppResult<String> {
        if command.trim().is_empty() {
            return Err(AppError::msg("命令不能为空"));
        }
        let mut cmd = build_command(&command);
        if let Some(dir) = cwd {
            cmd.current_dir(dir);
        }
        cmd.stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        let mut child = cmd
            .spawn()
            .map_err(|error| AppError::msg(format!("无法启动命令：{error}")))?;
        let pid = child.id();
        let id = format!("job_{}", &uuid::Uuid::new_v4().simple().to_string()[..8]);
        let display = if label.trim().is_empty() {
            command.chars().take(120).collect()
        } else {
            label
        };
        let job = Arc::new(JobInner {
            id: id.clone(),
            label: display,
            kind: "shell".into(),
            state: Mutex::new(JobState {
                status: "running".into(),
                exit_code: None,
                finished_at: None,
            }),
            output: Mutex::new(VecDeque::new()),
            pid: Mutex::new(Some(pid)),
            kill_requested: Mutex::new(false),
            started_at: now_ms(),
        });

        if let Some(stdout) = child.stdout.take() {
            spawn_log_reader(Arc::clone(&job), stdout);
        }
        if let Some(stderr) = child.stderr.take() {
            spawn_log_reader(Arc::clone(&job), stderr);
        }

        let waiter = Arc::clone(&job);
        std::thread::spawn(move || {
            let status = child.wait();
            let code = status.ok().and_then(|value| value.code());
            let killed = waiter
                .kill_requested
                .lock()
                .map(|flag| *flag)
                .unwrap_or(false);
            if let Ok(mut state) = waiter.state.lock() {
                state.exit_code = code;
                state.status = if killed {
                    "killed".into()
                } else if code == Some(0) {
                    "done".into()
                } else {
                    "error".into()
                };
                state.finished_at = Some(now_ms());
            }
            if let Ok(mut pid_slot) = waiter.pid.lock() {
                pid_slot.take();
            }
        });

        if let Ok(mut jobs) = self.jobs.lock() {
            jobs.insert(id.clone(), Arc::clone(&job));
        }
        if let Ok(mut order) = self.order.lock() {
            order.push_back(id.clone());
            while order.len() > MAX_KEPT_JOBS {
                let Some(oldest) = order.front().cloned() else {
                    break;
                };
                let still_running = jobs_running(&self.jobs, &oldest);
                if still_running {
                    break;
                }
                order.pop_front();
                if let Ok(mut jobs) = self.jobs.lock() {
                    jobs.remove(&oldest);
                }
            }
        }
        Ok(id)
    }

    pub fn view(&self, id: &str, tail_lines: usize) -> Option<JobView> {
        let job = Arc::clone(self.jobs.lock().ok()?.get(id)?);
        Some(job_view(&job, tail_lines))
    }

    pub fn list(&self, tail_lines: usize) -> Vec<JobView> {
        let order = self
            .order
            .lock()
            .map(|items| items.iter().cloned().collect::<Vec<_>>())
            .unwrap_or_default();
        let jobs = self.jobs.lock().ok();
        order
            .iter()
            .filter_map(|id| jobs.as_ref().and_then(|map| map.get(id).map(Arc::clone)))
            .map(|job| job_view(&job, tail_lines))
            .collect()
    }

    pub fn output_tail(&self, id: &str, lines: usize) -> Option<Vec<String>> {
        let job = self.jobs.lock().ok()?.get(id)?.clone();
        let output = job.output.lock().ok()?;
        let take = lines.clamp(1, MAX_OUTPUT_LINES);
        Some(output.iter().rev().take(take).rev().cloned().collect())
    }

    /// 阻塞轮询直到任务结束或超时；run_cancel 触发时立即返回当前视图。
    pub async fn wait(
        &self,
        id: &str,
        timeout_ms: u64,
        run_cancel: &tokio_util::sync::CancellationToken,
        tail_lines: usize,
    ) -> Option<JobView> {
        let deadline = std::time::Instant::now()
            .checked_add(std::time::Duration::from_millis(timeout_ms))
            ?;
        loop {
            let view = self.view(id, tail_lines)?;
            if view.status != "running" || std::time::Instant::now() >= deadline {
                return Some(view);
            }
            if run_cancel.is_cancelled() {
                return Some(view);
            }
            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        }
    }

    pub fn kill(&self, id: &str) -> AppResult<()> {
        let job = self
            .jobs
            .lock()
            .ok()
            .and_then(|jobs| jobs.get(id).cloned())
            .ok_or_else(|| AppError::msg(format!("任务 {id} 不存在")))?;
        if let Ok(mut flag) = job.kill_requested.lock() {
            *flag = true;
        }
        if let Ok(pid_slot) = job.pid.lock() {
            if let Some(pid) = *pid_slot {
                kill_process(pid);
            }
        }
        Ok(())
    }
}

fn jobs_running(jobs: &Arc<Mutex<HashMap<String, Arc<JobInner>>>>, id: &str) -> bool {
    jobs.lock()
        .ok()
        .and_then(|map| map.get(id).cloned())
        .map(|job| {
            job.state
                .lock()
                .map(|state| state.status == "running")
                .unwrap_or(false)
        })
        .unwrap_or(false)
}

fn job_view(job: &JobInner, tail_lines: usize) -> JobView {
    let state = job
        .state
        .lock()
        .map(|value| (value.status.clone(), value.exit_code, value.finished_at))
        .unwrap_or_default();
    let output_tail = job
        .output
        .lock()
        .map(|lines| {
            lines
                .iter()
                .rev()
                .take(tail_lines.max(1))
                .rev()
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    JobView {
        id: job.id.clone(),
        label: job.label.clone(),
        kind: job.kind.clone(),
        status: state.0,
        exit_code: state.1,
        started_at: job.started_at,
        finished_at: state.2,
        output_tail,
    }
}

fn push_line(job: &JobInner, line: String) {
    if line.trim().is_empty() {
        return;
    }
    if let Ok(mut output) = job.output.lock() {
        output.push_back(format!("[{}] {}", ms_clock(), line));
        while output.len() > MAX_OUTPUT_LINES {
            output.pop_front();
        }
    }
}

fn spawn_log_reader(job: Arc<JobInner>, reader: impl std::io::Read + Send + 'static) {
    std::thread::spawn(move || {
        let reader = BufReader::new(reader);
        for line in reader.lines().flatten() {
            push_line(&job, line);
        }
    });
}

fn ms_clock() -> String {
    chrono::Local::now().format("%H:%M:%S").to_string()
}

fn build_command(command: &str) -> Command {
    #[cfg(windows)]
    {
        let mut cmd = Command::new("cmd");
        cmd.arg("/C").arg(command);
        cmd
    }
    #[cfg(not(windows))]
    {
        let mut cmd = Command::new("sh");
        cmd.arg("-c").arg(command);
        cmd
    }
}

fn kill_process(pid: u32) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut command = Command::new("taskkill");
        command.args(["/PID", &pid.to_string(), "/T", "/F"]);
        command.creation_flags(0x0800_0000);
        let _ = command.output();
    }
    #[cfg(not(windows))]
    {
        let _ = Command::new("kill")
            .args(["-TERM", &pid.to_string()])
            .output();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wait_done(manager: &JobManager, id: &str) -> JobView {
        for _ in 0..100 {
            if let Some(view) = manager.view(id, 5) {
                if view.status != "running" {
                    return view;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        panic!("job did not finish in time");
    }

    #[test]
    fn shell_job_collects_output_and_exit_status() {
        let manager = JobManager::default();
        #[cfg(windows)]
        let command = "echo aico-job-ok";
        #[cfg(not(windows))]
        let command = "echo aico-job-ok";
        let id = manager
            .spawn_shell("echo 测试".into(), command.into(), None)
            .unwrap();
        let view = wait_done(&manager, &id);
        assert_eq!(view.status, "done");
        assert_eq!(view.exit_code, Some(0));
        let output = manager.output_tail(&id, 10).unwrap().join("\n");
        assert!(output.contains("aico-job-ok"), "output: {output}");
        assert!(manager.view(&id, 1).is_some());
        assert_eq!(manager.list(1).len(), 1);
    }

    #[test]
    fn failing_command_marks_error() {
        let manager = JobManager::default();
        #[cfg(windows)]
        let command = "cmd /C exit 3";
        #[cfg(not(windows))]
        let command = "false";
        let id = manager
            .spawn_shell(String::new(), command.into(), None)
            .unwrap();
        let view = wait_done(&manager, &id);
        assert_eq!(view.status, "error");
        assert_ne!(view.exit_code, Some(0));
    }

    #[test]
    fn kill_stops_long_running_job() {
        let manager = JobManager::default();
        #[cfg(windows)]
        let command = "ping -n 30 127.0.0.1";
        #[cfg(not(windows))]
        let command = "sleep 30";
        let id = manager
            .spawn_shell("长任务".into(), command.into(), None)
            .unwrap();
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert_eq!(manager.view(&id, 1).unwrap().status, "running");
        manager.kill(&id).unwrap();
        let view = wait_done(&manager, &id);
        assert_eq!(view.status, "killed");
    }

    #[test]
    fn kill_unknown_job_reports_error() {
        let manager = JobManager::default();
        assert!(manager.kill("job_missing").is_err());
    }
}

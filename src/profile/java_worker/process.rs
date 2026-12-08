// SPDX-License-Identifier: GPL-3.0-only
use super::{
    JARS, Lease, POLL, Plan, Request, WorkerId, migration,
    platform::{Liveness, Tree},
    protocol,
    scratch::Scratch,
};
use crate::error::{Error, Result};
use std::{
    io::{BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError},
    },
    thread,
    time::{Duration, Instant},
};

// JDK cold page faults happen after the OS creates the process. Keep this
// budget separate from the existing callback and initialization deadlines.
const HELLO_TIMEOUT: Duration = Duration::from_secs(if cfg!(target_os = "linux") { 7 } else { 3 });
const CONTROL_TIMEOUT: Duration = Duration::from_secs(3);
const INIT_TIMEOUT: Duration = Duration::from_secs(5);
const CALL_TIMEOUT: Duration = Duration::from_secs(3);
const STOP_TIMEOUT: Duration = Duration::from_millis(200);
const RETRY_DELAY: Duration = Duration::from_secs(2);

#[derive(Default)]
struct StartupTiming {
    stage: Option<Duration>,
    create: Option<Duration>,
    hello: Option<Duration>,
    stage_result: &'static str,
}

impl StartupTiming {
    fn record(&self, lease: &Lease, result: &str) {
        let millis = |duration: Option<Duration>| duration.map(|value| value.as_millis() as u64);
        let mut status = migration::lock(&lease.status);
        status.staging_ms = millis(self.stage);
        status.create_ms = millis(self.create);
        status.hello_ms = millis(self.hello);
        status.startup_result = Some(match result {
            "ready" => "ready",
            "create_error" => "create_error",
            "handshake_timeout" => "handshake_timeout",
            "handshake_error" => "handshake_error",
            _ => "registration_or_initialization_error",
        });
        #[cfg(test)]
        if std::env::var_os("HORIZON_CSL_WORKER_TIMING").is_some() {
            println!(
                "CSL_WORKER_START {{\"staging_ms\":{},\"create_ms\":{},\"hello_ms\":{},\"result\":\"{}\"}}",
                status.staging_ms.map_or(-1, |v| v as i64),
                status.create_ms.map_or(-1, |v| v as i64),
                status.hello_ms.map_or(-1, |v| v as i64),
                status.startup_result.unwrap_or("unknown"),
            );
        }
    }
}

pub(super) fn supervise(lease: &Lease, plan: &Plan, requests: Receiver<Request>) {
    let mut session: Option<Session> = None;
    let mut retry_at = Instant::now();
    while lease.active() {
        let request = match requests.recv_timeout(POLL) {
            Ok(request) => request,
            Err(RecvTimeoutError::Timeout) => {
                if session.as_mut().is_some_and(Session::exited) {
                    session = None;
                    let mut status = migration::lock(&lease.status);
                    status.state = Some("exited");
                    status.error = Some("worker_exited");
                    status.worker = None;
                    status.liveness = None;
                    retry_at = Instant::now() + RETRY_DELAY;
                }
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => break,
        };
        if !lease.active() || request.cancelled.load(Ordering::Acquire) {
            let _ = request.answer.send(Err(Error::Cancelled));
            continue;
        }
        if session.is_none() && Instant::now() < retry_at {
            let _ = request.answer.send(Err(Error::Network(format!(
                "Java Provider {} cooling down after Worker failure",
                lease.id
            ))));
            continue;
        }
        let result = (|| {
            if session.is_none() {
                session = Some(Session::launch(lease, plan, &request.cancelled)?);
            }
            let worker = session.as_mut().expect("a launched session");
            worker.exchange(
                lease,
                request.op,
                &request.args,
                CALL_TIMEOUT,
                Some(&request.cancelled),
            )
        })();
        let answer = match result {
            Ok(protocol::Reply::Ok(fields)) => Ok(fields),
            Ok(protocol::Reply::Error { code, .. }) if code == "not_found" => Err(Error::NotFound),
            Ok(protocol::Reply::Error { code, detail }) => {
                let worker = session.as_ref().expect("a live session");
                let error = Error::Network(format!(
                    "Java Provider {} Worker {} request {} {}: {code}: {detail}",
                    lease.id, worker.id, worker.request_id, request.op
                ));
                lease.failed(&error);
                Err(error)
            }
            Err(error) => {
                if let Some(mut worker) = session.take() {
                    // A serial callback may still be in Java code. Best-effort cancellation
                    // is followed by process termination without accepting any further reply.
                    if matches!(error, Error::Cancelled) || worker.timed_out {
                        worker.cancel(lease);
                    }
                }
                lease.failed(&error);
                let mut status = migration::lock(&lease.status);
                status.state = Some("cooldown");
                status.worker = None;
                status.liveness = None;
                retry_at = Instant::now() + RETRY_DELAY;
                Err(error)
            }
        };
        drop(request._permit);
        let _ = request.answer.send(answer);
    }
    drop(requests);
    if let Some(mut worker) = session {
        worker.shutdown(lease);
    }
    let mut status = migration::lock(&lease.status);
    status.state = Some("stopped");
    status.worker = None;
    status.liveness = None;
}

struct Session {
    // Removed after the supervised tree is terminated.
    _scratch: Scratch,
    id: WorkerId,
    child: Child,
    tree: Tree,
    stdin: Option<ChildStdin>,
    frames: Option<Receiver<Result<String>>>,
    reader: Option<thread::JoinHandle<()>>,
    pipe_open: Arc<AtomicBool>,
    request_id: u64,
    timed_out: bool,
}

impl Session {
    fn spawn(lease: &Lease, plan: &Plan, timing: &mut StartupTiming) -> Result<Self> {
        let staging = Instant::now();
        let id = uuid::Uuid::new_v4().simple();
        let scratch = Scratch::new(&plan.root, id)?;
        for (artifact, name) in plan.runtime.iter().zip(JARS) {
            artifact.snapshot(&plan.root, &scratch.path.join(name))?;
        }
        plan.archive
            .snapshot(&plan.root, &scratch.path.join("provider.jar"))?;
        for (index, (_, artifact)) in plan.dependencies.iter().enumerate() {
            artifact.snapshot(&plan.root, &scratch.path.join(format!("dep-{index}.jar")))?;
        }
        let java = java_command()?;
        let classpath = std::env::join_paths(JARS.iter().map(Path::new))
            .map_err(|e| Error::Invalid(e.to_string()))?;
        let mut cmd = Command::new(&java);
        if plan.restricted {
            cmd.env_clear().env("TMPDIR", "tmp");
        }
        cmd.current_dir(&scratch.path)
            .args([
                "-Xmx64m",
                "-XX:ActiveProcessorCount=2",
                "-XX:+UseSerialGC",
                "-XX:-UsePerfData",
                if plan.restricted {
                    "-Djava.io.tmpdir=tmp"
                } else {
                    "-Djava.io.tmpdir=."
                },
                "-cp",
            ])
            .arg(classpath)
            .arg("SpiSession")
            .arg(id.to_string())
            .arg(lease.generation.to_string())
            .arg(&lease.id)
            .env_remove("JDK_JAVA_OPTIONS")
            .env_remove("JAVA_TOOL_OPTIONS")
            .env_remove("_JAVA_OPTIONS")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        timing.stage = Some(staging.elapsed());
        let creation = Instant::now();
        let launch = Tree::spawn(
            &mut cmd,
            plan.schema == 2,
            plan.restricted,
            &java,
            &scratch.path,
            #[cfg(target_os = "linux")]
            Some(scratch.ledger()),
        );
        timing.create = Some(creation.elapsed());
        let (child, tree) = launch.map_err(|error| {
            let mut status = migration::lock(&lease.status);
            status.isolation_error = Some(if error.kind() == std::io::ErrorKind::Unsupported {
                "unsupported"
            } else {
                "native_launch_failed"
            });
            status.isolation_os_error = error.raw_os_error();
            Error::Network(format!(
                "Worker isolation/startup failed ({:?}, {:?})",
                error.kind(),
                error.raw_os_error()
            ))
        })?;
        let mut worker = Self {
            _scratch: scratch,
            id,
            child,
            tree,
            stdin: None,
            frames: None,
            reader: None,
            pipe_open: Arc::new(AtomicBool::new(true)),
            request_id: 0,
            timed_out: false,
        };
        worker.stdin = worker.child.stdin.take();
        let stdout = worker.child.stdout.take().expect("piped Worker stdout");
        let (send, frames) = mpsc::sync_channel(2);
        worker.frames = Some(frames);
        let pipe_open = worker.pipe_open.clone();
        worker.reader = Some(
            thread::Builder::new()
                .name("CSL Java IPC reader".into())
                .spawn(move || {
                    let mut input = BufReader::new(stdout);
                    loop {
                        let frame = protocol::read_frame(&mut input);
                        match frame {
                            Ok(Some(frame)) => {
                                if send.send(Ok(frame)).is_err() {
                                    break;
                                }
                            }
                            Err(error) => {
                                let _ = send.send(Err(error));
                                break;
                            }
                            _ => break,
                        }
                    }
                    pipe_open.store(false, Ordering::Release);
                })?,
        );
        Ok(worker)
    }

    fn launch(lease: &Lease, plan: &Plan, cancelled: &AtomicBool) -> Result<Self> {
        migration::lock(&lease.status).state = Some("starting");
        let mut timing = StartupTiming::default();
        let mut worker = match Self::spawn(lease, plan, &mut timing) {
            Ok(worker) => worker,
            Err(error) => {
                timing.record(lease, "create_error");
                return Err(Error::Network(format!(
                    "Java Provider {} launch: {error}",
                    lease.id
                )));
            }
        };
        {
            let mut status = migration::lock(&lease.status);
            status.liveness = Some(Liveness::observe(&worker.child)?);
            status.worker_pipe = Some(worker.pipe_open.clone());
            status.worker = Some(worker.id.to_string());
            status.started = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .ok()
                .map(|d| d.as_secs());
            status.isolation_error = None;
            status.isolation_os_error = None;
            if cfg!(target_os = "linux") {
                status.isolation = Some(if plan.restricted {
                    "restricted"
                } else {
                    "basic"
                });
                status.network = Some(if plan.schema == 2 || plan.restricted {
                    "socket_denied"
                } else {
                    "unrestricted"
                });
                status.process = Some("seccomp");
                status.quota = Some("file_size_32_mib");
                status.tree = Some("process_group_guardian");
            } else if cfg!(windows) {
                status.isolation = Some("basic");
                status.network = Some("unrestricted");
                status.process = Some("launcher_identity");
                status.quota = Some("job_12_processes_768_mib");
                status.tree = Some("job_object");
            } else {
                status.isolation = Some("unisolated");
            }
        }
        let start = (|| {
            let handshake = Instant::now();
            let hello = worker.control(
                lease,
                "HELLO",
                &[protocol::VERSION.into()],
                HELLO_TIMEOUT,
                Some(cancelled),
            );
            timing.hello = Some(handshake.elapsed());
            timing.stage_result = if hello.is_ok() {
                "registration_or_initialization_error"
            } else if worker.timed_out {
                "handshake_timeout"
            } else {
                "handshake_error"
            };
            let hello = hello?;
            if hello != [protocol::VERSION, "21"] {
                return Err(Error::Invalid(
                    "unsupported Java Worker IPC or JDK (requires JDK 21)".into(),
                ));
            }
            let register_args = if plan.discovered {
                vec!["discover".into()]
            } else if plan.schema == 2 {
                vec!["locked".into(), plan.dependencies.len().to_string()]
            } else {
                Vec::new()
            };
            let registered = worker.control(
                lease,
                "REGISTER",
                &register_args,
                INIT_TIMEOUT,
                Some(cancelled),
            )?;
            if !matches!(registered.as_slice(), [name, priority] if
                protocol::decode_text(name, 100).is_ok_and(|name| name.is_some_and(|name| {
                    !name.trim().is_empty() && !name.chars().any(char::is_control)
                })) && priority.parse::<i32>().is_ok())
            {
                return Err(Error::Invalid(
                    "invalid Java Provider registration metadata".into(),
                ));
            }
            worker.control(lease, "INIT", &[], INIT_TIMEOUT, Some(cancelled))?;
            worker.control(lease, "ENABLE", &[], CONTROL_TIMEOUT, Some(cancelled))?;
            if plan.schema == 2 {
                let health =
                    worker.control(lease, "HEALTH", &[], CONTROL_TIMEOUT, Some(cancelled))?;
                if health != ["ready"] {
                    return Err(Error::Invalid("invalid Worker health response".into()));
                }
            }
            Ok(())
        })();
        if let Err(error) = start {
            timing.record(lease, timing.stage_result);
            if matches!(error, Error::Cancelled) || worker.timed_out {
                worker.cancel(lease);
            }
            return Err(error);
        }
        timing.record(lease, "ready");
        migration::lock(&lease.status).state = Some("running");
        Ok(worker)
    }

    fn exited(&mut self) -> bool {
        self.tree.exited(&mut self.child).unwrap_or_else(|error| {
            log::warn!("Java Worker {} process status failure: {error}", self.id);
            true
        })
    }

    fn control(
        &mut self,
        lease: &Lease,
        op: &str,
        args: &[String],
        timeout: Duration,
        cancelled: Option<&AtomicBool>,
    ) -> Result<Vec<String>> {
        match self.exchange(lease, op, args, timeout, cancelled)? {
            protocol::Reply::Ok(fields) => Ok(fields),
            protocol::Reply::Error { code, detail } => {
                Err(self.failure(lease, op, &format!("{code}: {detail}")))
            }
        }
    }

    fn failure(&self, lease: &Lease, op: &str, reason: &str) -> Error {
        Error::Network(format!(
            "Java Provider {} Worker {} request {} {op}: {reason}",
            lease.id, self.id, self.request_id
        ))
    }

    fn send(&mut self, lease: &Lease, op: &str, args: &[String]) -> Result<String> {
        self.request_id += 1;
        let header = protocol::header(lease, self.id, self.request_id, op);
        let mut frame = header.clone();
        for field in args {
            frame.push('\t');
            frame.push_str(field);
        }
        frame.push('\n');
        // One outstanding short command per pipe. The timeout path writes at most one more.
        self.stdin
            .as_mut()
            .expect("piped Worker stdin")
            .write_all(frame.as_bytes())
            .map_err(|e| self.failure(lease, op, &e.to_string()))?;
        Ok(header)
    }

    fn exchange(
        &mut self,
        lease: &Lease,
        op: &str,
        args: &[String],
        timeout: Duration,
        cancelled: Option<&AtomicBool>,
    ) -> Result<protocol::Reply> {
        let cancelled =
            || cancelled.is_some_and(|flag| !lease.active() || flag.load(Ordering::Acquire));
        if cancelled() {
            return Err(Error::Cancelled);
        }
        let header = self.send(lease, op, args)?;
        let deadline = Instant::now() + timeout;
        self.timed_out = false;
        loop {
            let result = self
                .frames
                .as_ref()
                .expect("piped Worker stdout")
                .recv_timeout(POLL);
            if cancelled() {
                return Err(Error::Cancelled);
            }
            match result {
                Ok(frame) => {
                    return frame
                        .and_then(|s| protocol::reply(&s, &header))
                        .map_err(|e| self.failure(lease, op, &e.to_string()));
                }
                Err(RecvTimeoutError::Disconnected) => {
                    return Err(self.failure(lease, op, "Worker stdout closed"));
                }
                Err(RecvTimeoutError::Timeout) if self.exited() => {
                    return Err(self.failure(lease, op, "Worker stdout closed or process exited"));
                }
                Err(RecvTimeoutError::Timeout) if Instant::now() >= deadline => {
                    self.timed_out = true;
                    return Err(self.failure(lease, op, "deadline exceeded"));
                }
                Err(RecvTimeoutError::Timeout) => {}
            }
        }
    }

    fn cancel(&mut self, lease: &Lease) {
        let _ = self.send(lease, "CANCEL", &[self.request_id.to_string()]);
    }

    fn shutdown(&mut self, lease: &Lease) {
        if self
            .control(lease, "DISABLE", &[], STOP_TIMEOUT, None)
            .is_ok()
            && self
                .control(lease, "REVOKE", &[], STOP_TIMEOUT, None)
                .is_ok()
            && self
                .control(lease, "SHUTDOWN", &[], STOP_TIMEOUT, None)
                .is_ok()
        {
            let deadline = Instant::now() + STOP_TIMEOUT;
            while !self.exited() && Instant::now() < deadline {
                thread::sleep(POLL);
            }
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        drop(self.stdin.take());
        self.tree.terminate(&mut self.child);
        drop(self.frames.take());
        if let Some(reader) = self.reader.take() {
            // A trusted provider might accidentally leave an inherited stdout handle open
            // in a descendant. Do not block retirement on that handle.
            if reader.is_finished() {
                let _ = reader.join();
            }
        }
    }
}

fn java_command() -> Result<PathBuf> {
    let executable = if cfg!(windows) { "java.exe" } else { "java" };
    let explicit = std::env::var_os("JAVA_HOME").filter(|home| !home.is_empty());
    let home = explicit.as_ref().map(PathBuf::from);
    let path = std::env::var_os("PATH").unwrap_or_default();
    let mut candidates = home
        .iter()
        .map(|home| home.join("bin"))
        .chain(std::env::split_paths(&path).filter(|_| explicit.is_none()));
    candidates
        .find_map(|directory| {
            let path = directory.join(executable);
            if !path.is_absolute() || !path.is_file() {
                return None;
            }
            path.canonicalize().ok()
        })
        .ok_or_else(|| {
            Error::Network("Java 21 executable not found (JAVA_HOME or absolute PATH entry)".into())
        })
}

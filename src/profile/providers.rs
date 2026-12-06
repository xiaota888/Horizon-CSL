// SPDX-License-Identifier: GPL-3.0-only
use crate::{
    config::Source,
    error::{Error, Result},
};
use super::resolver::ProviderProfile;
use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

type Task = Box<dyn FnOnce() + Send + 'static>;
type Answers = mpsc::Receiver<Result<ProviderProfile>>;

pub(super) struct Pool {
    sender: mpsc::SyncSender<Task>,
    limit: usize,
}
impl Pool {
    pub fn start(limit: usize) -> std::io::Result<Self> {
        let limit = limit.clamp(2, 64);
        let (sender, receiver) = mpsc::sync_channel::<Task>(limit);
        let receiver = Arc::new(Mutex::new(receiver));
        for index in 0..limit {
            let receiver = receiver.clone();
            std::thread::Builder::new()
                .name(format!("Horizon CSL provider {index}"))
                .spawn(move || {
                    loop {
                        let next = receiver.lock().unwrap_or_else(|e| e.into_inner()).recv();
                        let Ok(task) = next else { break };
                        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(task)).is_err() {
                            log::error!("Horizon CSL Provider 工作任务异常退出");
                        }
                    }
                })?;
        }
        Ok(Self { sender, limit })
    }
}

#[derive(Default)]
pub(super) struct Prefetch {
    active: VecDeque<Answers>,
    pub cancel: Arc<AtomicBool>,
}
impl Prefetch {
    pub fn is_idle(&self) -> bool {
        self.active.is_empty()
    }

    pub fn fill<'a>(
        &mut self,
        pool: &Pool,
        global_stop: &AtomicBool,
        sources: impl IntoIterator<Item = &'a Source>,
        make_task: impl Fn(&Source, mpsc::SyncSender<Result<ProviderProfile>>) -> Task,
    ) -> Result<()> {
        for source in sources.into_iter().take(pool.limit) {
            let (send, recv) = mpsc::sync_channel(1);
            let mut task = make_task(source, send);
            loop {
                match pool.sender.try_send(task) {
                    Ok(()) => {
                        self.active.push_back(recv);
                        break;
                    }
                    Err(mpsc::TrySendError::Full(_)) if !self.active.is_empty() => return Ok(()),
                    Err(mpsc::TrySendError::Full(pending)) => {
                        if global_stop.load(Ordering::Acquire) {
                            return Err(Error::Cancelled);
                        }
                        task = pending;
                        std::thread::park_timeout(Duration::from_millis(10));
                    }
                    Err(mpsc::TrySendError::Disconnected(_)) => {
                        return Err(Error::Network("Provider 工作池已关闭".into()));
                    }
                }
            }
        }
        Ok(())
    }

    pub fn next(&mut self, global_stop: &AtomicBool) -> Result<ProviderProfile> {
        let answer = self.active.pop_front().expect("scheduled Provider");
        let deadline = Instant::now() + Duration::from_secs(120);
        loop {
            if global_stop.load(Ordering::Acquire) {
                return Err(Error::Cancelled);
            }
            match answer.recv_timeout(Duration::from_millis(100)) {
                Ok(profile) => return profile,
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    return Err(Error::Network("Provider 任务未返回结果".into()));
                }
                Err(mpsc::RecvTimeoutError::Timeout) if Instant::now() < deadline => continue,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    return Err(Error::Network("等待 Provider 响应超时".into()));
                }
            }
        }
    }
}
impl Drop for Prefetch {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Release);
    }
}

pub(super) fn can_prefetch(source: &Source) -> bool {
    match source.api.to_ascii_lowercase().as_str() {
        "mojangapi" => true,
        "customskinapi" | "customskinapiplus" | "uniskinapi" | "elybyapi" | "minecraftcapesapi"
        | "wynntilsapi" => source
            .text("root")
            .is_some_and(|url| url.starts_with("https://") || url.starts_with("http://")),
        _ => false,
    }
}

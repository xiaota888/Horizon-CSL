// SPDX-License-Identifier: GPL-3.0-only
use crate::error::{Error, Result};
use std::{
    collections::HashMap,
    hash::Hash,
    sync::{
        Arc, Condvar, Mutex, Weak,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

type Shared<T> = std::result::Result<T, Arc<Error>>;

struct Work<T> {
    result: Mutex<Option<Shared<T>>>,
    ready: Condvar,
}

pub(super) struct Flights<K, T>(Mutex<HashMap<K, Weak<Work<T>>>>);

impl<K, T> Default for Flights<K, T> {
    fn default() -> Self {
        Self(Mutex::new(HashMap::new()))
    }
}

impl<K: Hash + Eq + Clone, T: Clone> Flights<K, T> {
    pub(super) fn run(
        &self,
        key: K,
        cancel: &AtomicBool,
        action: impl FnOnce() -> Result<T>,
    ) -> Result<T> {
        if cancel.load(Ordering::Acquire) {
            return Err(Error::Cancelled);
        }
        let (work, leader) = {
            let mut jobs = self.0.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(work) = jobs.get(&key).and_then(Weak::upgrade) {
                (work, false)
            } else {
                jobs.retain(|_, work| work.strong_count() != 0);
                let work = Arc::new(Work {
                    result: Mutex::new(None),
                    ready: Condvar::new(),
                });
                jobs.insert(key.clone(), Arc::downgrade(&work));
                (work, true)
            }
        };
        if leader {
            let mut finished = Finish {
                flights: self,
                key,
                work: &work,
                result: None,
            };
            let result = action().map_err(Arc::new);
            finished.result = Some(result.clone());
            return result.map_err(|e| e.repeat());
        }

        let mut result = work.result.lock().unwrap_or_else(|e| e.into_inner());
        let deadline = Instant::now() + Duration::from_secs(120);
        loop {
            if cancel.load(Ordering::Acquire) {
                return Err(Error::Cancelled);
            }
            if let Some(value) = &*result {
                return value.clone().map_err(|e| e.repeat());
            }
            if Instant::now() >= deadline {
                return Err(Error::Network("等待共享纹理下载超时".into()));
            }
            (result, _) = work
                .ready
                .wait_timeout(result, Duration::from_millis(100))
                .unwrap_or_else(|e| e.into_inner());
        }
    }

    #[cfg(test)]
    pub(super) fn participants(&self) -> usize {
        self.0
            .lock()
            .unwrap()
            .values()
            .map(Weak::strong_count)
            .sum()
    }
}

struct Finish<'a, K: Hash + Eq, T> {
    flights: &'a Flights<K, T>,
    key: K,
    work: &'a Work<T>,
    result: Option<Shared<T>>,
}

impl<K: Hash + Eq, T> Drop for Finish<'_, K, T> {
    fn drop(&mut self) {
        // 发布结果前先移除键。现有等待者仍持有任务，下一次请求能立即重试。
        self.flights
            .0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&self.key);
        *self.work.result.lock().unwrap_or_else(|e| e.into_inner()) = Some(
            self.result
                .take()
                .unwrap_or_else(|| Err(Arc::new(Error::Cancelled))),
        );
        self.work.ready.notify_all();
    }
}

// SPDX-License-Identifier: GPL-3.0-only
use crate::{
    provider::{Model, parse_custom},
    texture,
};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::{cache::Cache, options::Options};
use std::rc::Rc;
// Kit v2 ClientSession::client_tab_list 最多提供 80 项，网络仍一次只处理一项。
const MAX_PLAYERS: usize = 80;
const PROFILE_LIMIT: usize = 32 * 1024;
const PNG_LIMIT: usize = 1024 * 1024;
const DEADLINE: u32 = 240;
const RETRY: u32 = 1200;
const REFRESH: u32 = 6000;
pub fn valid_name(name: &str) -> bool {
    (1..=16).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}
fn texture_url(root: &str, url: &str) -> bool {
    url.strip_prefix(root)
        .and_then(|s| s.strip_prefix("textures/"))
        .is_some_and(|id| {
            (1..=128).contains(&id.len())
                && id
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
        })
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Slot {
    Skin(bool),
    Cape,
}
pub enum Reply {
    Pending,
    Done(Vec<u8>),
    Failed,
    Missing,
}
pub trait Transport {
    type Handle: Copy;
    fn listed(&self, _: u128) -> (bool, bool) {
        (false, false)
    }
    fn start(&mut self, url: &str, limit: usize) -> Option<Self::Handle>;
    fn poll(&mut self, id: Self::Handle) -> Reply;
    fn cancel(&mut self, id: Self::Handle);
    fn apply(&mut self, uuid: u128, name: &str, slot: Slot, rgba: &[u8]) -> bool;
    fn clear(&mut self, uuid: u128, slot: Slot);
}
fn pixels(slot: Slot, bytes: &[u8], transparent: bool) -> Option<Vec<u8>> {
    // 先检查 IHDR，避免在 WASM 堆内为过大的图片分配空间。
    if bytes.len() > PNG_LIMIT || bytes.get(12..16)? != b"IHDR" {
        return None;
    }
    let w = u32::from_be_bytes(bytes.get(16..20)?.try_into().ok()?);
    let h = u32::from_be_bytes(bytes.get(20..24)?.try_into().ok()?);
    if w == 0 || w > 512 || h == 0 || h > 512 {
        return None;
    }
    let img = texture::decode(bytes).ok()?;
    match slot {
        Slot::Skin(_) => Some(texture::atlas_image(
            &texture::skin(img, transparent).ok()?,
            false,
        )),
        Slot::Cape if w == 2 * h || (w % 46 == 0 && h == 22 * (w / 46)) => {
            let mut data = texture::atlas_image(&texture::cape(img).ok()?, true);
            data.truncate(64 * 32 * 4);
            Some(data)
        }
        _ => None,
    }
}
#[derive(Clone)]
struct Binding {
    url: String,
    slot: Slot,
    data: Rc<[u8]>,
}
#[derive(Default)]
struct Player {
    name: String,
    applied: [Option<Binding>; 2],
    listed: (bool, bool),
    wait: u32,
}
impl Player {
    fn sync_listed<T: Transport>(&mut self, id: u128, host: &mut T) {
        let listed = host.listed(id);
        if (self.listed.0 && !listed.0) || (self.listed.1 && !listed.1) {
            self.wait = 0;
        }
        self.listed = listed;
        if listed.0 {
            self.remove(0, id, host);
        }
        if listed.1 {
            self.remove(1, id, host);
        }
    }
    fn prefers_listed(&self, slot: Slot) -> bool {
        match slot {
            Slot::Skin(_) => self.listed.0,
            Slot::Cape => self.listed.1,
        }
    }
    fn remove<T: Transport>(&mut self, index: usize, id: u128, host: &mut T) {
        if let Some(old) = self.applied[index].take() {
            host.clear(id, old.slot);
        }
    }
    fn clear<T: Transport>(&mut self, id: u128, host: &mut T) {
        for index in 0..2 {
            self.remove(index, id, host);
        }
    }
}
struct Job {
    uuid: u128,
    url: String,
    slot: Option<Slot>,
}
impl Job {
    fn limit(&self) -> usize {
        if self.slot.is_none() {
            PROFILE_LIMIT
        } else {
            PNG_LIMIT
        }
    }
}
struct Active<H> {
    job: Job,
    handle: H,
    age: u32,
}
pub struct Engine<H> {
    players: BTreeMap<u128, Player>,
    jobs: VecDeque<Job>,
    active: Option<Active<H>>,
    cache: Cache,
    options: Options,
    restore: VecDeque<(u128, usize, bool)>,
}
impl<H: Copy> Engine<H> {
    pub fn new() -> Self {
        Self {
            players: BTreeMap::new(),
            jobs: VecDeque::new(),
            active: None,
            cache: Cache::default(),
            options: Options::default(),
            restore: VecDeque::new(),
        }
    }
    pub fn reset<T: Transport<Handle = H>>(&mut self, host: &mut T) {
        if let Some(a) = self.active.take() {
            host.cancel(a.handle);
        }
        self.jobs.clear();
        self.restore.clear();
        self.cache = Cache::default();
        for (id, mut p) in std::mem::take(&mut self.players) {
            p.clear(id, host);
        }
    }
    pub fn configure<T: Transport<Handle = H>>(&mut self, host: &mut T, options: Options) {
        if self.options != options {
            self.reset(host);
            self.options = options;
        }
    }
    // 资源重载回调不能写世界。只排队，下一次 tick 再校验身份和上传。
    pub fn reloaded(&mut self) {
        self.restore.clear();
        for (id, p) in &self.players {
            for (index, binding) in p.applied.iter().enumerate() {
                if binding.is_some() {
                    self.restore.push_back((*id, index, false));
                }
            }
        }
    }
    pub fn roster<T: Transport<Handle = H>>(
        &mut self,
        host: &mut T,
        names: impl IntoIterator<Item = (u128, String)>,
    ) {
        let Some(root) = self.options.source.root() else {
            return;
        };
        let mut current = BTreeMap::new();
        let mut order = Vec::new();
        for (id, name) in names {
            if id == 0 || !valid_name(&name) || current.contains_key(&id) {
                continue;
            }
            current.insert(id, name);
            order.push(id);
            if order.len() == MAX_PLAYERS {
                break;
            }
        }
        self.players.retain(|&id, p| {
            if current.get(&id) == Some(&p.name) {
                return true;
            }
            p.clear(id, host);
            false
        });
        self.jobs.retain(|job| self.players.contains_key(&job.uuid));
        self.restore.retain(|(id, _, _)| self.players.contains_key(id));
        if self
            .active
            .as_ref()
            .is_some_and(|a| !self.players.contains_key(&a.job.uuid))
        {
            if let Some(a) = self.active.take() {
                host.cancel(a.handle);
            }
        }
        let busy: BTreeSet<_> = self.jobs.iter().map(|job| job.uuid)
            .chain(self.active.iter().map(|a| a.job.uuid))
            .collect();
        for id in order {
            let p = self.players.entry(id).or_insert_with(|| Player {
                name: current[&id].clone(),
                ..Default::default()
            });
            if self.options.prefer_profile {
                p.sync_listed(id, host);
            }
            if p.wait == 0 && !busy.contains(&id) {
                self.jobs.push_back(Job {
                    uuid: id,
                    url: format!("{root}{}.json", p.name),
                    slot: None,
                });
            }
        }
    }
    pub fn tick<T: Transport<Handle = H>>(&mut self, host: &mut T) {
        for p in self.players.values_mut() {
            p.wait = p.wait.saturating_sub(1);
        }
        let mut uploaded = false;
        if let Some(mut a) = self.active.take() {
            a.age += 1;
            match host.poll(a.handle) {
                Reply::Pending if a.age < DEADLINE => {
                    self.active = Some(a);
                }
                Reply::Pending => {
                    host.cancel(a.handle);
                    self.failed(a.job.uuid);
                }
                Reply::Missing if a.job.slot.is_none() => {
                    if let Some(p) = self.players.get_mut(&a.job.uuid) {
                        p.clear(a.job.uuid, host);
                        p.wait = RETRY;
                    }
                }
                Reply::Done(bytes) if bytes.len() <= a.job.limit() => {
                    if let Some(slot) = a.job.slot {
                        if let Some(data) = pixels(slot, &bytes, self.options.transparent) {
                            let data = Rc::<[u8]>::from(data);
                            self.cache.put(&a.job.url, slot, data.clone());
                            self.bind(host, a.job, slot, data);
                            uploaded = true;
                        } else {
                            self.failed(a.job.uuid);
                        }
                    } else {
                        self.profile(host, a.job.uuid, &bytes);
                    }
                }
                _ => self.failed(a.job.uuid),
            }
        }
        if !uploaded && let Some((id, index, retried)) = self.restore.pop_front() {
            if let Some(p) = self.players.get_mut(&id) {
                if self.options.prefer_profile {
                    p.sync_listed(id, host);
                }
                if let Some(b) = &p.applied[index]
                    && !host.apply(id, &p.name, b.slot, &b.data)
                {
                    // 宿主可能正在重建资源。保留旧绑定，稍后按当前身份重试。
                    if retried {
                        p.remove(index, id, host);
                    } else {
                        self.restore.push_back((id, index, true));
                    }
                    p.wait = RETRY;
                }
            }
            uploaded = true;
        }
        // 等待网络期间也可恢复缓存，但不能覆盖已有请求句柄。
        if self.active.is_some() {
            return;
        }
        if let Some(job) = self.jobs.pop_front() {
            if let Some(slot) = job.slot
                && let Some(data) = self.cache.get(&job.url, slot)
            {
                if uploaded {
                    self.jobs.push_front(job);
                } else {
                    self.bind(host, job, slot, data);
                }
            } else if let Some(handle) = host.start(&job.url, job.limit()) {
                self.active = Some(Active {
                    job,
                    handle,
                    age: 0,
                });
            } else {
                self.failed(job.uuid);
            }
        }
    }
    fn failed(&mut self, id: u128) {
        if let Some(p) = self.players.get_mut(&id) {
            p.wait = RETRY;
        }
    }
    fn bind<T: Transport<Handle = H>>(
        &mut self,
        host: &mut T,
        job: Job,
        slot: Slot,
        data: Rc<[u8]>,
    ) {
        let Some(p) = self.players.get_mut(&job.uuid) else {
            return;
        };
        let i = usize::from(slot == Slot::Cape);
        if self.options.prefer_profile {
            p.sync_listed(job.uuid, host);
            if p.prefers_listed(slot) {
                return;
            }
        }
        if host.apply(job.uuid, &p.name, slot, &data) {
            p.applied[i] = Some(Binding {
                url: job.url,
                slot,
                data,
            });
            self.restore.retain(|&(id, index, _)| (id, index) != (job.uuid, i));
        } else {
            p.wait = RETRY;
        }
    }
    fn profile<T: Transport<Handle = H>>(&mut self, host: &mut T, id: u128, bytes: &[u8]) {
        let Some(p) = self.players.get_mut(&id) else {
            return;
        };
        let Some(root) = self.options.source.root() else {
            return;
        };
        p.wait = RETRY;
        let Ok(json) = serde_json::from_slice::<serde_json::Value>(bytes) else {
            return;
        };
        if json
            .get("username")
            .is_some_and(|s| !s.as_str().is_some_and(|u| u.eq_ignore_ascii_case(&p.name)))
        {
            return;
        }
        // 站点错误对象不能视作清空全部纹理的指令。
        if !["skin", "cape", "skins", "textures", "elytra"]
            .iter()
            .any(|key| json.get(*key).is_some())
        {
            return;
        }
        let Ok(profile) = parse_custom(root, &json) else {
            return;
        };
        if self.options.prefer_profile {
            p.sync_listed(id, host);
        }
        let (original_skin, original_cape) = p.listed;
        p.wait = REFRESH;
        for (slot, link, skip) in [
            (
                Slot::Cape,
                profile.cape,
                self.options.hide_cape || original_cape,
            ),
            (
                Slot::Skin(profile.model == Model::Slim),
                profile.skin,
                original_skin,
            ),
        ] {
            let i = usize::from(slot == Slot::Cape);
            if skip || link.is_none() {
                p.remove(i, id, host);
                continue;
            }
            let Some(url) = link else { continue };
            if !texture_url(root, &url) {
                p.wait = RETRY;
                continue;
            }
            if p.applied[i]
                .as_ref()
                .is_some_and(|b| b.slot == slot && b.url == url)
            {
                continue;
            }
            self.jobs.push_front(Job {
                uuid: id,
                url,
                slot: Some(slot),
            });
        }
    }
}

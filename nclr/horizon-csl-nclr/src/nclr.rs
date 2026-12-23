// SPDX-License-Identifier: GPL-3.0-only
use super::engine::{Engine, Reply, Slot, Transport};
use crate::options::Options;
use mod_api::*;
use std::cell::RefCell;
struct Client<'a>(&'a mut dyn ClientHost);
impl Transport for Client<'_> {
    type Handle = HttpRequestId;
    fn listed(&self, uuid: u128) -> (bool, bool) {
        self.0
            .client_player_skin(uuid)
            .map(|t| (t.skin.is_some(), t.cape.is_some()))
            .unwrap_or_default()
    }
    fn start(&mut self, url: &str, limit: usize) -> Option<HttpRequestId> {
        let mut request = HttpRequest::get(url);
        request.max_bytes = limit as u32;
        request.timeout_ms = 8000;
        self.0.http_start(&request).ok()
    }
    fn poll(&mut self, id: HttpRequestId) -> Reply {
        match self.0.http_poll(id) {
            HttpState::Pending => Reply::Pending,
            HttpState::Ready(r) if r.status == 200 => Reply::Done(r.body),
            HttpState::Ready(r) if matches!(r.status, 404 | 410) => Reply::Missing,
            _ => Reply::Failed,
        }
    }
    fn cancel(&mut self, id: HttpRequestId) {
        self.0.http_cancel(id);
    }
    fn apply(&mut self, id: u128, name: &str, slot: Slot, data: &[u8]) -> bool {
        if !self
            .0
            .client_session()
            .client_tab_list()
            .is_some_and(|list| list.entries.iter().any(|p| p.uuid == id && p.name == name))
        {
            return false;
        }

        match slot {
            Slot::Skin(slim) => self.0.client_set_player_skin(id, slim, data),
            Slot::Cape => self.0.client_set_player_cape(id, data),
        }
    }
    fn clear(&mut self, id: u128, slot: Slot) {
        match slot {
            Slot::Skin(_) => self.0.client_clear_player_skin(id),
            Slot::Cape => self.0.client_clear_player_cape(id),
        };
    }
}
#[derive(Default)]
pub struct Mod;
thread_local! {
    static SESSION:RefCell<Option<(Engine<HttpRequestId>,u8,bool)>>=const{RefCell::new(None)};
}
fn close(host: &mut dyn ClientHost) {
    SESSION.with(|state| {
        if let Some((mut engine, _, _)) = state.take() {
            engine.reset(&mut Client(host));
        }
    });
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        for setting in [
            SettingSpec::choice(
                "source",
                "horizon_csl_nclr.source",
                [
                    "horizon_csl_nclr.little",
                    "horizon_csl_nclr.blessing",
                    "horizon_csl_nclr.off",
                ],
                0,
            )
            .tooltip("horizon_csl_nclr.source_hint"),
            SettingSpec::toggle("only_self", "horizon_csl_nclr.only_self", false),
            SettingSpec::toggle("cape", "horizon_csl_nclr.cape", true),
            SettingSpec::toggle("transparent", "horizon_csl_nclr.transparent", false),
            SettingSpec::toggle("prefer", "horizon_csl_nclr.prefer", false)
                .tooltip("horizon_csl_nclr.prefer_hint"),
        ] {
            // 设置不可用时保持网络关闭，避免注册失败导致整个模组崩溃。
            if r.register_setting(setting).is_err() {
                return;
            }
        }
    }
    fn setting_changed(&self, _: &mut dyn ClientHost, _: &mut SettingChangedEvent) {
        SESSION.with(|s| {
            if let Some((_, count, _)) = s.borrow_mut().as_mut() {
                *count = 0;
            }
        });
    }
    fn client_resources_reloaded(
        &self,
        _: &mut dyn ClientHost,
        _: &mut ClientResourcesReloadedEvent,
    ) {
        SESSION.with(|s| {
            if let Some((engine, count, _)) = s.borrow_mut().as_mut() {
                engine.reloaded();
                *count = 0;
            }
        });
    }
    fn client_level_load(&self, host: &mut dyn ClientHost, _: &mut ClientLevelLoadEvent) {
        let replacing = SESSION.with(|state| state.borrow().is_some());
        close(host);
        SESSION.with(|state| state.replace(Some((Engine::new(), 0, replacing))));
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        SESSION.with(|state| {
            let Ok(mut state) = state.try_borrow_mut() else {
                return;
            };
            let Some((engine, count, _)) = state.as_mut() else {
                return;
            };
            if host.hook_budget_remaining().is_some_and(|ms| ms < 2) {
                return;
            }
            let mut client = Client(host);
            if *count == 0 {
                let options = Options::read(
                    client.0.setting_choice("source"),
                    client.0.setting_bool("only_self"),
                    client.0.setting_bool("cape"),
                    client.0.setting_bool("transparent"),
                    client.0.setting_bool("prefer"),
                );
                engine.configure(&mut client, options);
                if options.source.root().is_none() {
                    return;
                }
                let local = client.0.local_player().map(|p| p.uuid());
                let mut list = client.0.client_session().client_tab_list();
                if let Some(tab) = list.as_mut() {
                    if let Some(i) = tab.entries.iter().position(|p| Some(p.uuid) == local) {
                        tab.entries.swap(0, i);
                    }
                }
                let names = list
                    .into_iter()
                    .flat_map(|l| l.entries)
                    .filter(|p| options.includes(p.uuid, local))
                    .map(|p| (p.uuid, p.name));
                engine.roster(&mut client, names);
            }
            *count = (*count + 1) % 20;
            engine.tick(&mut client);
        });
    }
    fn client_level_unload(&self, host: &mut dyn ClientHost, _: &mut ClientLevelUnloadEvent) {
        // 维度切换先收到新 load 再收到旧 unload。旧请求已在 load 内取消。
        let old = SESSION.with(|s| {
            s.borrow_mut()
                .as_mut()
                .is_some_and(|(_, _, pending)| std::mem::take(pending))
        });
        if !old {
            close(host);
        }
    }
    fn client_disconnecting(&self, _: &dyn ClientHost, _: &mut ClientDisconnectingEvent) {
        SESSION.with(|s| {
            s.take();
        });
    }
    fn client_stopping(&self, host: &mut dyn ClientHost, _: &mut ClientStoppingEvent) {
        close(host);
    }
}

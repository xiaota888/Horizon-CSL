// SPDX-License-Identifier: GPL-3.0-only
use crate::engine::Slot;
use std::{collections::VecDeque, rc::Rc};
const CAPACITY: usize = 64;
#[derive(Default)]
pub struct Cache(VecDeque<(String, bool, Rc<[u8]>)>);
impl Cache {
    // 皮肤模型变化只影响绑定，披风和皮肤的像素布局必须隔离。
    pub fn get(&mut self, url: &str, slot: Slot) -> Option<Rc<[u8]>> {
        let i = self
            .0
            .iter()
            .position(|(key, cape, _)| key == url && *cape == (slot == Slot::Cape))?;
        let entry = self.0.remove(i)?;
        let pixels = entry.2.clone();
        self.0.push_front(entry);
        Some(pixels)
    }
    pub fn put(&mut self, url: &str, slot: Slot, pixels: Rc<[u8]>) {
        self.0
            .push_front((url.to_owned(), slot == Slot::Cape, pixels));
        self.0.truncate(CAPACITY);
    }
}

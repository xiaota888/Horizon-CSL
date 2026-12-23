// SPDX-License-Identifier: GPL-3.0-only
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Source {
    #[default]
    LittleSkin,
    BlessingSkin,
    Off,
}
impl Source {
    pub fn root(self) -> Option<&'static str> {
        match self {
            Self::LittleSkin => Some("https://littleskin.cn/csl/"),
            Self::BlessingSkin => Some("https://skin.prinzeugen.net/"),
            Self::Off => None,
        }
    }
}
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct Options {
    pub source: Source,
    pub only_self: bool,
    pub hide_cape: bool,
    pub transparent: bool,
    pub prefer_profile: bool,
}
impl Options {
    // 注册或读取不完整时关闭外部请求，避免丢失玩家设置的查询范围。
    pub fn read(
        source: Option<u32>,
        only_self: Option<bool>,
        cape: Option<bool>,
        transparent: Option<bool>,
        prefer: Option<bool>,
    ) -> Self {
        match (source, only_self, cape, transparent, prefer) {
            (
                Some(index @ (0 | 1)),
                Some(only_self),
                Some(cape),
                Some(transparent),
                Some(prefer_profile),
            ) => Self {
                source: if index == 0 {
                    Source::LittleSkin
                } else {
                    Source::BlessingSkin
                },
                only_self,
                hide_cape: !cape,
                transparent,
                prefer_profile,
            },
            _ => Self {
                source: Source::Off,
                ..Default::default()
            },
        }
    }
    pub fn includes(&self, uuid: u128, local: Option<u128>) -> bool {
        !self.only_self || Some(uuid) == local
    }
}

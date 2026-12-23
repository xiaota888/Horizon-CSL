use crate::engine::*;
#[test]
fn names_cannot_change_paths() {
    assert!(valid_name("Alex_123"));
    for name in ["", "../", "a?b", "ab%20", "玩家", "12345678901234567"] {
        assert!(!valid_name(name));
    }
}
#[derive(Default)]
struct Mock {
    urls: Vec<(String, usize)>,
    next: Option<Reply>,
    cancelled: Vec<usize>,
    writes: Vec<(u128, Slot, usize)>,
    cleared: Vec<(u128, Slot)>,
    reject: bool,
    listed: (bool, bool),
}
impl Transport for Mock {
    type Handle = usize;
    fn listed(&self, _: u128) -> (bool, bool) {
        self.listed
    }
    fn start(&mut self, url: &str, limit: usize) -> Option<usize> {
        self.urls.push((url.to_owned(), limit));
        Some(self.urls.len())
    }
    fn poll(&mut self, _: usize) -> Reply {
        self.next.take().unwrap_or(Reply::Pending)
    }
    fn cancel(&mut self, n: usize) {
        self.cancelled.push(n);
    }
    fn apply(&mut self, id: u128, _: &str, slot: Slot, data: &[u8]) -> bool {
        if self.reject {
            return false;
        }
        self.writes.push((id, slot, data.len()));
        true
    }
    fn clear(&mut self, id: u128, slot: Slot) {
        self.cleared.push((id, slot));
    }
}
fn image(w: u32, h: u32) -> Vec<u8> {
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(w, h, image::Rgba([10, 30, 50, 255]))
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();
    bytes.into_inner()
}
fn start() -> (Engine<usize>, Mock) {
    let mut engine = Engine::new();
    let mut m = Mock::default();
    engine.roster(&mut m, [(17, "Alex".into())]);
    engine.tick(&mut m);
    (engine, m)
}
fn reply(e: &mut Engine<usize>, m: &mut Mock, bytes: Vec<u8>) {
    m.next = Some(Reply::Done(bytes));
    e.tick(m);
}
#[test]
fn profile_to_two_slots_and_release() {
    let (mut e, mut m) = start();
    assert_eq!(m.urls[0].0, "https://littleskin.cn/csl/Alex.json");
    reply(&mut e,&mut m,br#"{"username":"Alex","skins":{"slim":"a"},"textures":{"slim":"b","cape":"c"},"elytra":"ignored"}"#.to_vec());
    assert!(m.urls[1].0.ends_with("/textures/b"));
    reply(&mut e, &mut m, image(64, 32));
    assert!(m.urls[2].0.ends_with("/textures/c"));
    reply(&mut e, &mut m, image(46, 22));
    assert_eq!(
        m.writes,
        [(17, Slot::Skin(true), 16384), (17, Slot::Cape, 8192)]
    );
    e.roster(&mut m, [(17, "Alex".into())]);
    e.tick(&mut m);
    assert_eq!(m.urls.len(), 3);
    e.reset(&mut m);
    e.reset(&mut m);
    assert_eq!(m.cleared, [(17, Slot::Skin(true)), (17, Slot::Cape)]);
}
#[test]
fn invalid_skin_does_not_prevent_cape() {
    let (mut e, mut m) = start();
    reply(&mut e, &mut m, br#"{"skin":"s","cape":"c"}"#.to_vec());
    reply(&mut e, &mut m, image(1, 1));
    reply(&mut e, &mut m, image(128, 64));
    assert_eq!(m.writes, [(17, Slot::Cape, 8192)]);
}
#[test]
fn reject_bad_profiles() {
    for data in [
        br#"{"skin":"../t"}"#.to_vec(),
        br#"{"skin":"x","username":"Steve"}"#.to_vec(),
        br#"{"errno":1,"skin":"x"}"#.to_vec(),
        vec![0; 32769],
        b"null".to_vec(),
    ] {
        let (mut e, mut m) = start();
        reply(&mut e, &mut m, data);
        assert_eq!(m.urls.len(), 1);
        assert!(m.writes.is_empty());
    }
}
#[test]
fn leave_cancels_texture_and_queue() {
    let (mut e, mut m) = start();
    reply(&mut e, &mut m, br#"{"skin":"s","cape":"c"}"#.to_vec());
    e.roster(&mut m, []);
    reply(&mut e, &mut m, image(64, 64));
    assert_eq!(m.cancelled, [2]);
    assert_eq!(m.urls.len(), 2);
    assert!(m.writes.is_empty());
}
#[test]
fn renamed_uuid_cancels_old_job() {
    let (mut e, mut m) = start();
    e.roster(&mut m, [(17, "Steve".into())]);
    e.tick(&mut m);
    assert_eq!(m.cancelled, [1]);
    assert!(m.urls[1].0.ends_with("Steve.json"));
}
#[test]
fn deadline_and_retry() {
    let (mut e, mut m) = start();
    for _ in 0..240 {
        e.tick(&mut m);
    }
    assert_eq!(m.cancelled, [1]);
    for _ in 0..1200 {
        e.tick(&mut m);
    }
    e.roster(&mut m, [(17, "Alex".into())]);
    e.tick(&mut m);
    assert_eq!(m.urls.len(), 2);
}
#[test]
fn failed_response_does_not_loop() {
    let (mut e, mut m) = start();
    m.next = Some(Reply::Failed);
    e.tick(&mut m);
    for _ in 0..100 {
        e.roster(&mut m, [(17, "Alex".into())]);
        e.tick(&mut m);
    }
    assert_eq!(m.urls.len(), 1);
}
#[test]
fn refused_upload_is_not_owned() {
    let (mut e, mut m) = start();
    reply(&mut e, &mut m, br#"{"skin":"s"}"#.to_vec());
    m.reject = true;
    reply(&mut e, &mut m, image(64, 64));
    e.reset(&mut m);
    assert!(m.cleared.is_empty());
}
#[test]
fn rejects_animation_and_oversize() {
    for (w, h) in [(64, 64), (1024, 512)] {
        let (mut e, mut m) = start();
        reply(&mut e, &mut m, br#"{"cape":"c"}"#.to_vec());
        reply(&mut e, &mut m, image(w, h));
        assert!(m.writes.is_empty());
    }
}
#[test]
fn first_listed_player_is_not_displaced_by_smaller_uuid() {
    let mut e = Engine::new();
    let mut m = Mock::default();
    e.roster(&mut m, [(123, "Local".into()), (1, "Other".into())]);
    e.tick(&mut m);
    assert!(m.urls[0].0.ends_with("/Local.json"));
}
#[test]
fn refresh_removes_a_missing_slot() {
    let (mut e, mut m) = start();
    reply(&mut e, &mut m, br#"{"skin":"s"}"#.to_vec());
    reply(&mut e, &mut m, image(64, 64));
    for _ in 0..6000 {
        e.tick(&mut m);
    }
    e.roster(&mut m, [(17, "Alex".into())]);
    e.tick(&mut m);
    reply(&mut e, &mut m, br#"{"skins":{}}"#.to_vec());
    assert_eq!(m.cleared, [(17, Slot::Skin(false))]);
}

fn refresh(e: &mut Engine<usize>, m: &mut Mock) {
    for _ in 0..6000 {
        e.tick(m);
    }
    e.roster(m, [(17, "Alex".into())]);
    e.tick(m);
}
#[test]
fn unchanged_profile_keeps_current_upload() {
    let (mut e, mut m) = start();
    let body = br#"{"skin":"same"}"#;
    reply(&mut e, &mut m, body.to_vec());
    reply(&mut e, &mut m, image(64, 64));
    refresh(&mut e, &mut m);
    reply(&mut e, &mut m, body.to_vec());
    assert_eq!(m.urls.len(), 3);
    assert_eq!(m.writes.len(), 1);
}
#[test]
fn shape_change_reuses_pixels_but_switches_model() {
    let (mut e, mut m) = start();
    reply(&mut e, &mut m, br#"{"skin":"same"}"#.to_vec());
    reply(&mut e, &mut m, image(64, 64));
    refresh(&mut e, &mut m);
    reply(&mut e, &mut m, br#"{"skins":{"slim":"same"}}"#.to_vec());
    e.tick(&mut m);
    assert_eq!(m.writes.last(), Some(&(17, Slot::Skin(true), 16384)));
    assert_eq!(m.urls.len(), 3);
}
#[test]
fn invalid_refresh_does_not_clear_valid_cape() {
    let (mut e, mut m) = start();
    reply(&mut e, &mut m, br#"{"cape":"original"}"#.to_vec());
    reply(&mut e, &mut m, image(64, 32));
    refresh(&mut e, &mut m);
    reply(&mut e, &mut m, br#"{"error":"unavailable"}"#.to_vec());
    assert!(m.cleared.is_empty());
}
#[test]
fn two_people_reuse_the_same_image() {
    let mut e = Engine::new();
    let mut m = Mock::default();
    e.roster(&mut m, [(17, "Alex".into()), (18, "Steve".into())]);
    e.tick(&mut m);
    reply(&mut e, &mut m, br#"{"skin":"abc"}"#.to_vec());
    reply(&mut e, &mut m, image(64, 64));
    reply(&mut e, &mut m, br#"{"skin":"abc"}"#.to_vec());
    e.tick(&mut m);
    assert_eq!(m.urls.len(), 3);
    assert_eq!(m.writes.len(), 2);
}

use crate::options::{Options, Source};
fn both() -> (Engine<usize>, Mock) {
    let (mut e, mut m) = start();
    reply(&mut e, &mut m, br#"{"skin":"s","cape":"c"}"#.to_vec());
    reply(&mut e, &mut m, image(64, 64));
    reply(&mut e, &mut m, image(64, 32));
    (e, m)
}

#[test]
fn switching_source_cancels_and_off_stops_network() {
    let (mut e, mut m) = start();
    e.configure(
        &mut m,
        Options {
            source: Source::BlessingSkin,
            ..Default::default()
        },
    );
    e.roster(&mut m, [(17, "Alex".into())]);
    e.tick(&mut m);
    assert_eq!(m.urls[1].0, "https://skin.prinzeugen.net/Alex.json");
    reply(&mut e, &mut m, br#"{"skin":"s","cape":"c"}"#.to_vec());
    assert_eq!(m.urls[2].0, "https://skin.prinzeugen.net/textures/s");
    e.configure(
        &mut m,
        Options {
            source: Source::Off,
            ..Default::default()
        },
    );
    e.roster(&mut m, [(17, "Alex".into())]);
    e.tick(&mut m);
    assert_eq!(m.cancelled, [1, 3]);
    assert_eq!(m.urls.len(), 3);
    assert!(m.writes.is_empty());
}

#[test]
fn changing_options_discards_pixels_and_disables_cape() {
    let (mut e, mut m) = both();
    e.configure(
        &mut m,
        Options {
            hide_cape: true,
            transparent: true,
            ..Default::default()
        },
    );
    assert_eq!(m.cleared, [(17, Slot::Skin(false)), (17, Slot::Cape)]);
    e.roster(&mut m, [(17, "Alex".into())]);
    e.tick(&mut m);
    reply(&mut e, &mut m, br#"{"skin":"s","cape":"c"}"#.to_vec());
    assert_eq!(m.urls.len(), 5);
    assert!(m.urls[4].0.ends_with("/textures/s"));
    reply(&mut e, &mut m, image(64, 64));
    e.tick(&mut m);
    assert_eq!(m.urls.len(), 5);
    assert_eq!(m.writes.len(), 3);
}

#[test]
fn all_tab_entries_are_served_once_with_local_first() {
    let mut e = Engine::new();
    let mut m = Mock::default();
    let roster = || (1..=80).rev().map(|i| (i, format!("P{i}")));
    e.roster(&mut m, roster());
    for _ in 0..80 {
        m.next = Some(Reply::Missing);
        e.tick(&mut m);
        e.roster(&mut m, roster());
    }
    assert_eq!(m.urls.len(), 80);
    for (i, (url, _)) in m.urls.iter().enumerate() {
        assert!(url.ends_with(&format!("/P{}.json", 80 - i)));
    }
}

#[test]
fn late_tab_skin_wins_during_download_and_reload_without_losing_cape() {
    let mut e = Engine::new();
    let mut m = Mock::default();
    e.configure(&mut m, Options { prefer_profile: true, ..Default::default() });
    e.roster(&mut m, [(17, "Alex".into())]);
    e.tick(&mut m);
    reply(&mut e, &mut m, br#"{"skin":"s","cape":"c"}"#.to_vec());
    m.listed = (true, false);
    reply(&mut e, &mut m, image(64, 64));
    reply(&mut e, &mut m, image(64, 32));
    assert_eq!(m.writes, [(17, Slot::Cape, 8192)]);
    m.listed = (false, false);
    e.roster(&mut m, [(17, "Alex".into())]);
    e.tick(&mut m);
    reply(&mut e, &mut m, br#"{"skin":"s","cape":"c"}"#.to_vec());
    assert_eq!(m.writes.len(), 2);
    m.listed = (true, false);
    e.reloaded();
    e.tick(&mut m);
    e.tick(&mut m);
    assert_eq!(m.cleared, [(17, Slot::Skin(false))]);
    assert_eq!(m.writes.last(), Some(&(17, Slot::Cape, 8192)));
}

#[test]
fn reload_retries_transient_failure_and_stops_on_persistent_rejection() {
    let (mut e, mut m) = both();
    e.reloaded();
    m.reject = true;
    e.tick(&mut m);
    assert!(m.cleared.is_empty());
    m.reject = false;
    e.tick(&mut m);
    e.tick(&mut m);
    assert_eq!(m.writes.len(), 4);
    e.reloaded();
    m.reject = true;
    for _ in 0..8 {
        e.tick(&mut m);
    }
    assert_eq!(m.cleared.len(), 2);
    m.reject = false;
    e.tick(&mut m);
    assert_eq!(m.writes.len(), 4);
}

#[test]
fn listed_textures_take_priority_per_slot() {
    for (listed, suffix) in [
        ((true, false), "c"),
        ((false, true), "s"),
        ((true, true), ""),
    ] {
        let mut m = Mock {
            listed,
            ..Default::default()
        };
        let mut e = Engine::new();
        e.configure(
            &mut m,
            Options {
                prefer_profile: true,
                ..Default::default()
            },
        );
        e.roster(&mut m, [(17, "Alex".into())]);
        e.tick(&mut m);
        reply(&mut e, &mut m, br#"{"skin":"s","cape":"c"}"#.to_vec());
        if suffix.is_empty() {
            assert_eq!(m.urls.len(), 1);
        } else {
            assert!(m.urls[1].0.ends_with(&format!("/textures/{suffix}")));
            reply(&mut e, &mut m, image(64, 32));
            assert_eq!(m.urls.len(), 2);
        }
    }
}

#[test]
fn missing_profile_clears_both_slots_once() {
    let (mut e, mut m) = both();
    refresh(&mut e, &mut m);
    m.next = Some(Reply::Missing);
    e.tick(&mut m);
    e.reset(&mut m);
    assert_eq!(m.cleared, [(17, Slot::Skin(false)), (17, Slot::Cape)]);
}

#[test]
fn reload_restores_one_slot_per_tick_during_pending_request() {
    let (mut e, mut m) = both();
    e.roster(
        &mut m,
        [
            (17, "Alex".into()),
            (18, "Steve".into()),
            (19, "Taylor".into()),
        ],
    );
    e.tick(&mut m);
    e.reloaded();
    e.reloaded();
    assert_eq!(m.writes.len(), 2);
    for expected in [3, 4, 4] {
        e.tick(&mut m);
        assert_eq!(m.writes.len(), expected);
    }
    assert_eq!(m.urls.len(), 4);
    assert_eq!(&m.writes[0..2], &m.writes[2..4]);
    e.reset(&mut m);
    assert_eq!(m.cancelled, [4]);
}

#[test]
fn leave_mid_reload_drops_remaining_uploads() {
    let (mut e, mut m) = both();
    e.reloaded();
    e.tick(&mut m);
    e.roster(&mut m, []);
    e.tick(&mut m);
    assert_eq!(m.writes.len(), 3);
    assert_eq!(m.cleared.len(), 2);
    assert_eq!(m.urls.len(), 3);
}

#[test]
fn cache_evicts_least_recently_used_and_separates_slots() {
    let mut cache = crate::cache::Cache::default();
    let skin = Slot::Skin(false);
    for i in 0..64u8 {
        cache.put(&i.to_string(), skin, vec![i].into());
    }
    assert!(cache.get("0", Slot::Cape).is_none());
    assert!(cache.get("0", Slot::Skin(true)).is_some());
    cache.put("new", skin, vec![64].into());
    assert!(cache.get("1", skin).is_none());
    assert!(cache.get("0", skin).is_some());
}
#[test]
fn missing_settings_and_unknown_choices_do_not_send_names() {
    for index in [None, Some(2), Some(3), Some(u32::MAX)] {
        let opts = Options::read(index, Some(false), Some(true), Some(false), Some(false));
        assert!(opts.source.root().is_none());
    }
    assert!(
        Options::read(Some(0), None, Some(true), Some(false), Some(false))
            .source
            .root()
            .is_none()
    );
    assert!(
        Options::read(Some(1), Some(false), Some(true), Some(false), None)
            .source
            .root()
            .is_none()
    );
}
#[test]
fn only_self_requires_known_local_identity() {
    let opts = Options::read(Some(1), Some(true), Some(false), Some(true), Some(true));
    assert!(opts.includes(17, Some(17)));
    assert!(!opts.includes(18, Some(17)));
    assert!(!opts.includes(17, None));
    assert!(opts.hide_cape && opts.transparent && opts.prefer_profile);
    assert!(opts.source == Source::BlessingSkin);
}
#[test]
fn transparent_option_preserves_partial_alpha_on_base_layer() {
    let input = image::RgbaImage::from_pixel(64, 64, image::Rgba([4, 8, 12, 127]));
    let normal = crate::texture::skin(input.clone(), false).unwrap();
    let transparent = crate::texture::skin(input, true).unwrap();
    assert_eq!(normal.get_pixel(10, 10)[3], 255);
    assert_eq!(transparent.get_pixel(10, 10)[3], 127);
}

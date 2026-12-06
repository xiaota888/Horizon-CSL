// SPDX-License-Identifier: GPL-3.0-only
use std::collections::BTreeSet;

#[derive(PartialEq, Eq)]
pub struct View {
    pub epoch: u64,
    pub observer: u128,
    pub target: Option<(u32, Option<u128>)>,
    pub target_cape: Option<String>,
    pub skins_revision: u64,
    pub listed: BTreeSet<u128>,
}

/// The menu keeps copies of member portraits. Withdraw the snapshot if the
/// camera, player list, connection or textures it came from have changed.
pub fn refresh(previous: &mut Option<View>, current: Option<View>) -> bool {
    if *previous == current {
        return false;
    }
    *previous = current;
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cape_only_change_withdraws_the_same_targets_menu() {
        let view = |cape: &str| {
            Some(View {
                epoch: 7,
                observer: 1,
                target: Some((11, Some(2))),
                target_cape: Some(cape.to_owned()),
                skins_revision: 9,
                listed: [1, 2, 3].into_iter().collect(),
            })
        };
        let mut previous = view("cape-a");
        assert!(refresh(&mut previous, view("cape-b")));
        assert!(!refresh(&mut previous, view("cape-b")));
    }

    #[test]
    fn camera_and_roster_transitions_invalidate_old_portraits() {
        let mut old = None;
        let view = |epoch, target, revision, listed: &[u128]| {
            Some(View {
                epoch,
                observer: 1,
                target,
                target_cape: None,
                skins_revision: revision,
                listed: listed.iter().copied().collect(),
            })
        };
        assert!(refresh(&mut old, view(1, None, 1, &[1, 2, 3])));
        assert!(refresh(
            &mut old,
            view(1, Some((20, Some(2))), 1, &[1, 2, 3])
        ));
        assert!(!refresh(
            &mut old,
            view(1, Some((20, Some(2))), 1, &[1, 2, 3])
        ));
        assert!(refresh(
            &mut old,
            view(1, Some((30, Some(3))), 1, &[1, 2, 3])
        ));
        assert!(refresh(
            &mut old,
            view(1, Some((30, Some(3))), 2, &[1, 2, 3])
        ));
        assert!(refresh(&mut old, view(1, None, 2, &[1, 2])));
        assert!(refresh(&mut old, view(2, None, 2, &[1, 2])));
        assert!(refresh(&mut old, None));
        assert!(!refresh(&mut old, None));
    }

    #[test]
    fn camera_entity_id_reuse_and_dimension_changes_do_not_reuse_the_menu() {
        let snapshot = |epoch, target, ids: &[u128]| {
            Some(View {
                epoch,
                observer: 7,
                target,
                target_cape: None,
                skins_revision: 5,
                listed: ids.iter().copied().collect(),
            })
        };
        let mut menu = snapshot(1, Some((49, Some(21))), &[7, 21, 22]);
        assert!(refresh(&mut menu, snapshot(1, None, &[7, 22])));
        assert!(refresh(&mut menu, snapshot(2, None, &[7, 22])));
        assert!(refresh(
            &mut menu,
            snapshot(2, Some((49, Some(22))), &[7, 22])
        ));
        assert!(refresh(
            &mut menu,
            snapshot(2, Some((49, Some(22))), &[7, 21, 22])
        ));
        assert!(!refresh(
            &mut menu,
            snapshot(2, Some((49, Some(22))), &[7, 21, 22])
        ));
    }
}

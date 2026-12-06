use super::*;

fn scene() -> (ObjectStore, GObjectId, GObjectId) {
    let mut store = ObjectStore::new();
    let parent = store.create(ObjectType::Component);
    let owner = store.create(ObjectType::Component);
    store.set_parent(owner, Some(parent));
    store.set_size(parent, 101., 81.);
    store.set_size(owner, 20., 10.);
    (store, parent, owner)
}

#[test]
fn control_center_preserves_half_pixels_and_ignores_scale_and_anchor_pivot() {
    let (mut store, parent, owner) = scene();
    store.set_scale(owner, 2., 3.);
    store.set_pivot(owner, 0.5, 0.5, true);
    assert!(store.center_on(owner, parent, false));
    assert_eq!(store.position_of(owner), Some(Point::new(40.5, 35.5)));
    store.set_size(parent, 9., 7.);
    assert_eq!(store.position_of(owner), Some(Point::new(40.5, 35.5)));
    assert!(store.center_on(owner, parent, false));
    assert_eq!(store.position_of(owner), Some(Point::new(-5.5, -1.5)));
}

#[test]
fn restrained_control_center_tracks_parent_and_self_resize_and_keeps_existing_relations() {
    let (mut store, parent, owner) = scene();
    assert!(store.center_on(owner, parent, true));
    assert!(store.has_relation(owner, parent, RelationType::CenterCenter));
    assert!(store.has_relation(owner, parent, RelationType::MiddleMiddle));
    assert!(!store.add_relation(owner, parent, RelationType::CenterCenter, true));
    store.set_size(parent, 121., 101.);
    assert_eq!(store.position_of(owner), Some(Point::new(50.5, 45.5)));
    store.set_size(owner, 30., 20.);
    assert_eq!(store.position_of(owner), Some(Point::new(45.5, 40.5)));
    assert!(store.center_on(owner, parent, false));
    store.set_size(parent, 141., 121.);
    assert_eq!(store.position_of(owner), Some(Point::new(55.5, 50.5)));
    store.remove_relation(owner, parent, RelationType::CenterCenter);
    store.remove_relation(owner, parent, RelationType::MiddleMiddle);
    store.set_size(parent, 161., 141.);
    assert_eq!(store.position_of(owner), Some(Point::new(55.5, 50.5)));
}

#[test]
fn invalid_center_target_does_not_move_or_attach_relations() {
    let (mut store, parent, owner) = scene();
    let before = store.position_of(owner);
    assert!(!store.center_on(owner, owner, true));
    store.remove(parent);
    assert!(!store.center_on(owner, parent, true));
    assert_eq!(store.position_of(owner), None);
    let replacement = store.create(ObjectType::Component);
    assert!(!store.center_on(replacement, parent, true));
    assert_eq!(store.position_of(replacement), before);
}

#[test]
fn detached_center_follows_target_but_self_resize_matches_unparented_native_objects() {
    let (mut store, target, owner) = scene();
    store.detach_from_parent(owner);
    assert!(store.center_on(owner, target, true));
    store.set_size(owner, 40., 30.);
    assert_eq!(store.position_of(owner), Some(Point::new(40.5, 35.5)));
    store.set_size(target, 121., 101.);
    assert_eq!(store.position_of(owner), Some(Point::new(50.5, 45.5)));
    assert!(store.center_on(owner, target, false));
    assert_eq!(store.position_of(owner), Some(Point::new(40.5, 35.5)));
}

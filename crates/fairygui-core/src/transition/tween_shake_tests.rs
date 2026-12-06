use super::*;
use crate::package::ObjectType;

fn fixture() -> (ObjectStore, GObjectId, Tween) {
    let mut store = ObjectStore::new();
    let id = store.create(ObjectType::Component);
    store.set_xy(id, 100., 50.);
    let start = TweenValue {
        x: 100.,
        y: 50.,
        ..Default::default()
    };
    let tween = Tween::new(id, TweenProperty::Xy)
        .from_to(start, start)
        .with_duration(1.)
        .with_shake(16.);
    (store, id, tween)
}
fn assert_offset(store: &ObjectStore, id: GObjectId, radius: f32) {
    let object = store.object(id).unwrap();
    assert!(((object.x() - 100.).abs() - radius).abs() < 0.0001);
    assert!(((object.y() - 50.).abs() - radius).abs() < 0.0001);
}

#[test]
fn shake_uses_eased_decay_without_accumulation_or_snapping() {
    let (mut store, id, tween) = fixture();
    let mut tween = tween.with_delay(0.5).with_snapping(true);
    assert!(tween.advance(&mut store, 0.25));
    assert_offset(&store, id, 0.);
    // Default QuadOut: 16 * (1 - 0.4375), not a rounded offset.
    assert!(tween.advance(&mut store, 0.5));
    assert_offset(&store, id, 9.);
    tween.seek(0.875, &mut store);
    assert_offset(&store, id, 6.25);
    // A repeated seek samples again around the original position.
    for _ in 0..32 {
        tween.seek(0.875, &mut store);
        assert_offset(&store, id, 6.25);
    }
    assert!(!tween.advance(&mut store, 0.625));
    assert_offset(&store, id, 0.);
    assert!(tween.is_completed());
}

#[test]
fn shake_repeats_mirror_eased_time_and_restore_start_on_finite_finish() {
    let (mut store, id, tween) = fixture();
    let mut tween = tween.with_repeat(1, true);
    tween.seek(0.25, &mut store);
    assert_offset(&store, id, 9.);
    tween.seek(1.25, &mut store);
    assert_offset(&store, id, 1.);
    tween.seek(1.75, &mut store);
    assert_offset(&store, id, 9.);
    tween.kill(true, &mut store);
    assert_offset(&store, id, 0.);
    assert!(tween.is_completed());
    assert!(tween.is_killed());
}

#[test]
fn shake_stop_keeps_sample_and_infinite_finish_uses_native_two_cycle_sample() {
    let (mut store, id, mut tween) = fixture();
    tween.seek(0.5, &mut store);
    assert_offset(&store, id, 4.);
    tween.kill(false, &mut store);
    assert_offset(&store, id, 4.);
    assert!(!tween.is_completed());
    let (mut store, id, mut tween) = fixture();
    tween = tween.with_repeat(-1, false);
    tween.kill(true, &mut store);
    assert_offset(&store, id, 16.);
    assert!(!tween.is_completed());
    assert!(tween.is_killed());
}

#[test]
fn zero_duration_shake_finishes_at_origin_and_path_selection_is_exclusive() {
    let (mut store, id, tween) = fixture();
    let mut tween = tween.with_duration(0.);
    assert!(!tween.advance(&mut store, 0.1));
    assert_offset(&store, id, 0.);
    let (mut store, id, tween) = fixture();
    let path = GPath::new(&[
        crate::transition::PathPoint::straight(0., 0.),
        crate::transition::PathPoint::straight(20., 40.),
    ]);
    let mut tween = tween.along_path(path.clone()).with_ease(0);
    tween.seek(0.5, &mut store);
    assert_eq!(
        (store.object(id).unwrap().x(), store.object(id).unwrap().y()),
        (10., 20.)
    );
    let mut tween = tween.with_shake(16.);
    tween.seek(0.5, &mut store);
    assert_offset(&store, id, 8.);
}

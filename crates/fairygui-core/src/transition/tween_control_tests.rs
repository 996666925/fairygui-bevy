use super::*;
use crate::package::ObjectType;
fn fixture(repeat: i32, yoyo: bool) -> (ObjectStore, GObjectId) {
    let mut store = ObjectStore::new();
    let owner = store.create(ObjectType::Component);
    store.add_tween(
        Tween::new(owner, TweenProperty::Rotation)
            .from_to(
                TweenValue {
                    x: 10.,
                    ..Default::default()
                },
                TweenValue {
                    x: 90.,
                    ..Default::default()
                },
            )
            .with_duration(1.)
            .with_delay(0.5)
            .with_ease(0)
            .with_repeat(repeat, yoyo),
    );
    (store, owner)
}
#[test]
fn seek_before_start_records_delay_time_and_seeking_back_after_start_clamps_to_delay() {
    let (mut store, owner) = fixture(0, false);
    assert_eq!(
        store
            .tween_state(owner, TweenProperty::Rotation)
            .unwrap()
            .value()
            .x,
        10.
    );
    assert!(store.seek_tween(owner, TweenProperty::Rotation, 0.25));
    assert_eq!(
        store
            .tween_state(owner, TweenProperty::Rotation)
            .unwrap()
            .elapsed(),
        0.25
    );
    store.advance_tweens(0.5);
    assert_eq!(store.object(owner).unwrap().rotation(), 30.);
    assert!(store.seek_tween(owner, TweenProperty::Rotation, 0.));
    assert_eq!(
        store
            .tween_state(owner, TweenProperty::Rotation)
            .unwrap()
            .elapsed(),
        0.5
    );
    assert_eq!(store.object(owner).unwrap().rotation(), 10.);
    for time in [f32::NAN, -1., f32::INFINITY] {
        assert!(!store.seek_tween(owner, TweenProperty::Rotation, time));
    }
    assert_eq!(
        store
            .tween_state(owner, TweenProperty::Rotation)
            .unwrap()
            .elapsed(),
        0.5
    );
}
#[test]
fn finishing_respects_finite_yoyo_parity_and_infinite_native_two_cycle_sample() {
    for (repeat, yoyo, expected) in [
        (0, false, 90.),
        (1, true, 10.),
        (2, true, 90.),
        (1, false, 90.),
        (-1, true, 10.),
        (-1, false, 10.),
    ] {
        let (mut store, owner) = fixture(repeat, yoyo);
        assert!(store.finish_tween(owner, TweenProperty::Rotation));
        assert_eq!(
            store.object(owner).unwrap().rotation(),
            expected,
            "repeat {repeat}, yoyo {yoyo}"
        );
        assert!(store.tween_state(owner, TweenProperty::Rotation).is_none());
        assert!(!store.finish_tween(owner, TweenProperty::Rotation));
        assert_eq!(
            store.take_tween_completions(),
            [TweenCompletion {
                owner,
                property: TweenProperty::Rotation,
                all_completed: repeat >= 0
            }]
        );
        store.advance_tweens(5.);
        assert!(store.take_tween_completions().is_empty());
    }
}
#[test]
fn paused_or_zero_speed_end_seek_waits_for_a_nonzero_advance_without_resampling() {
    let (mut store, owner) = fixture(0, false);
    store.set_tween_paused(owner, TweenProperty::Rotation, true);
    assert!(store.seek_tween(owner, TweenProperty::Rotation, 2.));
    assert_eq!(store.object(owner).unwrap().rotation(), 90.);
    store.advance_tweens(1.);
    assert!(store.take_tween_completions().is_empty());
    store.set_tween_paused(owner, TweenProperty::Rotation, false);
    store.set_tween_time_scale(owner, TweenProperty::Rotation, 0.);
    store.advance_tweens(1.);
    assert!(store.take_tween_completions().is_empty());
    for scale in [f32::NAN, -1., f32::INFINITY] {
        assert!(!store.set_tween_time_scale(owner, TweenProperty::Rotation, scale));
    }
    store.set_rotation(owner, 45.);
    store.set_tween_time_scale(owner, TweenProperty::Rotation, 2.);
    store.advance_tweens(0.1);
    assert_eq!(
        store.object(owner).unwrap().rotation(),
        45.,
        "already completed seeks do not apply their final sample twice"
    );
    assert_eq!(
        store.take_tween_completions(),
        [TweenCompletion {
            owner,
            property: TweenProperty::Rotation,
            all_completed: true
        }]
    );
}

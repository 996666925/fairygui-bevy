use super::*;
use crate::package::ObjectType;

const PROPERTY: TweenProperty = TweenProperty::Rotation;
fn fixture() -> (ObjectStore, GObjectId) {
    let mut store = ObjectStore::new();
    let owner = store.create(ObjectType::Component);
    store.add_tween(
        Tween::new(owner, PROPERTY)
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
            .with_ease(0),
    );
    (store, owner)
}
fn state(store: &ObjectStore, owner: GObjectId) -> TweenState {
    store.tween_state(owner, PROPERTY).unwrap()
}
fn close(actual: f32, expected: f32) {
    assert!((actual - expected).abs() < 0.0001, "{actual} != {expected}");
}
#[test]
fn live_timing_and_ease_keep_elapsed_and_sample_until_next_seek() {
    let (mut store, owner) = fixture();
    store.seek_tween(owner, PROPERTY, 0.75);
    close(state(&store, owner).value().x, 30.);
    assert!(store.set_tween_duration(owner, PROPERTY, 2.));
    assert!(store.set_tween_delay(owner, PROPERTY, 0.25));
    assert!(store.set_tween_ease(owner, PROPERTY, 5));
    close(state(&store, owner).elapsed(), 0.75);
    close(store.object(owner).unwrap().rotation(), 30.);
    store.seek_tween(owner, PROPERTY, 0.75);
    close(store.object(owner).unwrap().rotation(), 45.);
    store.advance_tweens(0.5);
    close(store.object(owner).unwrap().rotation(), 70.);
    assert!(store.take_tween_completions().is_empty());
}
#[test]
fn live_elastic_parameters_apply_on_next_sample() {
    let (mut store, owner) = fixture();
    store.seek_tween(owner, PROPERTY, 0.75);
    assert!(store.set_tween_ease(owner, PROPERTY, 23)); // ElasticOut
    assert!(store.set_tween_ease_overshoot_or_amplitude(owner, PROPERTY, 2.));
    assert!(store.set_tween_ease_period(owner, PROPERTY, 0.4));
    close(state(&store, owner).value().x, 30.);
    store.seek_tween(owner, PROPERTY, 0.75);
    // Official ElasticOut: 1 + 2 * 2^-2.5 * sin((.25 - .4/12) * 2pi/.4).
    close(state(&store, owner).value().x, 82.67949);
    assert_eq!(state(&store, owner).ease_overshoot_or_amplitude(), 2.);
    assert_eq!(state(&store, owner).ease_period(), 0.4);
}
#[test]
fn live_repeat_can_change_infinite_playback_to_finite_yoyo() {
    let (mut store, owner) = fixture();
    assert!(store.set_tween_repeat(owner, PROPERTY, -2, false));
    store.seek_tween(owner, PROPERTY, 2.25);
    close(state(&store, owner).value().x, 70.);
    assert!(store.set_tween_repeat(owner, PROPERTY, 1, true));
    close(state(&store, owner).elapsed(), 2.25);
    close(state(&store, owner).value().x, 70.);
    store.advance_tweens(0.125);
    close(state(&store, owner).value().x, 20.);
    store.advance_tweens(0.125);
    close(store.object(owner).unwrap().rotation(), 10.);
    assert_eq!(
        store.take_tween_completions(),
        [TweenCompletion {
            owner,
            property: PROPERTY,
            all_completed: true
        }]
    );
    store.advance_tweens(1.);
    assert!(store.take_tween_completions().is_empty());
}
#[test]
fn live_snapping_and_unknown_ease_apply_without_restarting() {
    let (mut store, owner) = fixture();
    store.seek_tween(owner, PROPERTY, 0.833);
    close(state(&store, owner).value().x, 36.64);
    assert!(store.set_tween_snapping(owner, PROPERTY, true));
    close(state(&store, owner).value().x, 36.64);
    assert!(state(&store, owner).snapping());
    store.seek_tween(owner, PROPERTY, 0.833);
    assert_eq!(state(&store, owner).value().x, 37.);
    store.set_tween_snapping(owner, PROPERTY, false);
    store.set_tween_ease(owner, PROPERTY, i32::MAX);
    store.seek_tween(owner, PROPERTY, 0.75);
    close(state(&store, owner).value().x, 45.); // Native fallback is QuadOut.
}
#[test]
fn invalid_live_values_leave_entire_state_unchanged() {
    let (mut store, owner) = fixture();
    store.seek_tween(owner, PROPERTY, 0.75);
    let before = state(&store, owner);
    for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert!(!store.set_tween_duration(owner, PROPERTY, value));
        assert!(!store.set_tween_delay(owner, PROPERTY, value));
        assert!(!store.set_tween_ease_period(owner, PROPERTY, value));
        assert!(!store.set_tween_ease_overshoot_or_amplitude(owner, PROPERTY, value));
    }
    assert!(!store.set_tween_duration(owner, PROPERTY, -1.));
    assert!(!store.set_tween_delay(owner, PROPERTY, -1.));
    assert_eq!(state(&store, owner), before);
    assert!(store.set_tween_ease_period(owner, PROPERTY, -0.2));
    assert!(store.set_tween_ease_overshoot_or_amplitude(owner, PROPERTY, -1.));
    assert!(!store.set_tween_duration(owner, TweenProperty::Alpha, 1.));
    store.remove(owner);
    assert!(!store.set_tween_repeat(owner, PROPERTY, 2, true));
    assert!(!store.set_tween_snapping(owner, PROPERTY, true));
    assert!(!store.set_tween_ease(owner, PROPERTY, 0));
}
#[test]
fn configuration_does_not_revive_completed_seek_but_reseeking_does() {
    let (mut store, owner) = fixture();
    store.set_tween_paused(owner, PROPERTY, true);
    store.seek_tween(owner, PROPERTY, 1.5);
    assert!(state(&store, owner).is_completed());
    store.set_tween_duration(owner, PROPERTY, 3.);
    assert!(state(&store, owner).is_completed());
    store.seek_tween(owner, PROPERTY, 1.5);
    assert!(!state(&store, owner).is_completed());
    close(state(&store, owner).value().x, 36.666668);
    store.seek_tween(owner, PROPERTY, 3.5);
    store.set_tween_repeat(owner, PROPERTY, -1, true);
    store.set_rotation(owner, 42.);
    store.set_tween_paused(owner, PROPERTY, false);
    store.advance_tweens(0.1);
    assert_eq!(store.object(owner).unwrap().rotation(), 42.);
    assert_eq!(
        store.take_tween_completions(),
        [TweenCompletion {
            owner,
            property: PROPERTY,
            all_completed: true
        }]
    );
}
#[test]
fn shortening_to_zero_duration_finishes_on_advance_including_infinite_repeat() {
    for repeat in [0, -1, 1] {
        let (mut store, owner) = fixture();
        store.seek_tween(owner, PROPERTY, 0.75);
        store.set_tween_repeat(owner, PROPERTY, repeat, true);
        assert!(store.set_tween_duration(owner, PROPERTY, 0.));
        assert!(!state(&store, owner).is_completed());
        close(store.object(owner).unwrap().rotation(), 30.);
        store.advance_tweens(0.01);
        assert_eq!(store.object(owner).unwrap().rotation(), 90.);
        assert_eq!(
            store.take_tween_completions(),
            [TweenCompletion {
                owner,
                property: PROPERTY,
                all_completed: true
            }]
        );
    }
}

use super::*;
use crate::package::ObjectType;
fn fixture(repeat: i32, yoyo: bool, breakpoint: Option<f32>) -> (ObjectStore, GObjectId) {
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
            .with_repeat(repeat, yoyo)
            .with_breakpoint(breakpoint),
    );
    (store, owner)
}
fn expect_completion(store: &mut ObjectStore, owner: GObjectId, all_completed: bool) {
    assert_eq!(
        store.take_tween_completions(),
        [TweenCompletion {
            owner,
            property: TweenProperty::Rotation,
            all_completed
        }]
    );
    assert!(store.tween_state(owner, TweenProperty::Rotation).is_none());
    store.advance_tweens(10.);
    assert!(store.take_tween_completions().is_empty());
}
#[test]
fn breakpoint_uses_time_after_delay_and_samples_native_repeat_yoyo_order() {
    // Native checks breakpoint before cycle folding, then natural completion can override it.
    for (repeat, yoyo, breakpoint, expected, all) in [
        (0, false, 0., 10., false),
        (0, false, 0.25, 30., false),
        (0, false, 1., 90., true),
        (0, false, 2., 90., true),
        (1, false, 1., 10., false),
        (1, true, 1., 90., false),
        (1, true, 1.25, 70., false),
        (1, true, 2., 10., true),
        (-1, false, 2., 10., false),
        (-1, true, 1.25, 70., false),
    ] {
        let (mut store, owner) = fixture(repeat, yoyo, Some(breakpoint));
        store.advance_tweens(0.25);
        assert!(store.take_tween_completions().is_empty());
        store.advance_tweens(10.);
        assert_eq!(
            store.object(owner).unwrap().rotation(),
            expected,
            "{repeat}, {yoyo}, {breakpoint}"
        );
        expect_completion(&mut store, owner, all);
    }
}
#[test]
fn forced_finish_uses_breakpoint_before_finite_or_infinite_cycle_end() {
    for repeat in [0, 3, -1] {
        let (mut store, owner) = fixture(repeat, true, Some(0.25));
        assert!(store.finish_tween(owner, TweenProperty::Rotation));
        assert_eq!(store.object(owner).unwrap().rotation(), 30.);
        expect_completion(&mut store, owner, false);
    }
}
#[test]
fn paused_end_seek_exposes_completion_without_dispatch_and_can_be_rewound() {
    let (mut store, owner) = fixture(-1, true, Some(1.25));
    store.set_tween_paused(owner, TweenProperty::Rotation, true);
    assert!(store.seek_tween(owner, TweenProperty::Rotation, 3.));
    let state = store.tween_state(owner, TweenProperty::Rotation).unwrap();
    assert_eq!(state.breakpoint(), Some(1.25));
    assert!(state.is_completed());
    assert!(!state.all_completed());
    assert_eq!(state.value().x, 70.);
    store.advance_tweens(1.);
    assert!(store.take_tween_completions().is_empty());
    // Clearing the breakpoint alone does not resurrect a completed seek.
    assert!(store.set_tween_breakpoint(owner, TweenProperty::Rotation, None));
    assert!(
        store
            .tween_state(owner, TweenProperty::Rotation)
            .unwrap()
            .is_completed()
    );
    store.seek_tween(owner, TweenProperty::Rotation, 1.);
    assert!(
        !store
            .tween_state(owner, TweenProperty::Rotation)
            .unwrap()
            .is_completed()
    );
    store.set_tween_paused(owner, TweenProperty::Rotation, false);
    store.advance_tweens(3.);
    assert!(store.take_tween_completions().is_empty());
    assert!(store.tween_state(owner, TweenProperty::Rotation).is_some());
}
#[test]
fn breakpoint_edits_validate_preserve_and_apply_at_next_update() {
    let (mut store, owner) = fixture(0, false, None);
    store.advance_tweens(1.);
    assert_eq!(store.object(owner).unwrap().rotation(), 50.);
    for invalid in [f32::NAN, f32::INFINITY, -0.1] {
        assert!(!store.set_tween_breakpoint(owner, TweenProperty::Rotation, Some(invalid)));
    }
    assert!(store.set_tween_breakpoint(owner, TweenProperty::Rotation, Some(0.25)));
    assert_eq!(store.object(owner).unwrap().rotation(), 50.);
    store.advance_tweens(0.01);
    assert_eq!(store.object(owner).unwrap().rotation(), 30.);
    expect_completion(&mut store, owner, false);
}
#[test]
fn shake_restores_origin_at_breakpoint_and_stopped_completions_are_suppressed() {
    let mut store = ObjectStore::new();
    let owner = store.create(ObjectType::Component);
    let start = TweenValue {
        x: 100.,
        y: 50.,
        ..Default::default()
    };
    store.add_tween(
        Tween::new(owner, TweenProperty::Xy)
            .from_to(start, start)
            .with_duration(2.)
            .with_shake(16.)
            .with_breakpoint(Some(0.5)),
    );
    store.advance_tweens(0.5);
    assert_eq!(
        (
            store.object(owner).unwrap().x(),
            store.object(owner).unwrap().y()
        ),
        (100., 50.)
    );
    assert_eq!(
        store.take_tween_completions(),
        [TweenCompletion {
            owner,
            property: TweenProperty::Xy,
            all_completed: false
        }]
    );
    let (mut store, owner) = fixture(0, false, Some(0.25));
    store.advance_tweens(1.);
    store.kill_tween_property(owner, TweenProperty::Rotation);
    assert!(store.take_tween_completions().is_empty());
    assert!(!store.set_tween_breakpoint(owner, TweenProperty::Rotation, None));
}

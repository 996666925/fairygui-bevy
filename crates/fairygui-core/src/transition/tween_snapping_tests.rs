//! Snapping samples from the official GTweener (JavaScript Math.round).
use super::*;
use crate::package::ObjectType;

fn sample(value: f32, path: bool) -> f32 {
    let mut store = ObjectStore::new();
    let owner = store.create(ObjectType::Component);
    let mut tween = Tween::new(
        owner,
        if path {
            TweenProperty::Xy
        } else {
            TweenProperty::Rotation
        },
    )
    .from_to(
        TweenValue {
            x: value,
            ..Default::default()
        },
        TweenValue {
            x: value,
            ..Default::default()
        },
    )
    .with_duration(1.)
    .with_ease(0)
    .with_snapping(true);
    if path {
        // Keep a nonzero segment so the native zero-length-path rule does not apply.
        tween = tween.along_path(GPath::new(&[
            crate::transition::PathPoint::straight(value, 0.),
            crate::transition::PathPoint::straight(value, 10.),
        ]));
    }
    tween.seek(0.5, &mut store);
    tween.value().x
}
#[test]
fn negative_half_samples_round_toward_positive_infinity_for_values_and_paths() {
    for path in [false, true] {
        for (value, expected) in [
            (-100.5, -100.),
            (-10.5, -10.),
            (-1.5, -1.),
            (-0.5, -0.),
            (-0.25, -0.),
            (0.5, 1.),
            (1.5, 2.),
        ] {
            let actual = sample(value, path);
            assert_eq!(
                actual.to_bits(),
                (expected as f32).to_bits(),
                "sample {value}, path {path}"
            );
        }
    }
}
#[test]
fn rounding_preserves_f32_values_adjacent_to_ties_and_large_integers() {
    for path in [false, true] {
        for (value, expected) in [
            (0.5_f32.next_down(), 0.),
            (0.5_f32.next_up(), 1.),
            ((-0.5_f32).next_down(), -1.),
            ((-0.5_f32).next_up(), -0.),
            ((-1.5_f32).next_down(), -2.),
            ((-1.5_f32).next_up(), -1.),
            (8_388_609., 8_388_609.),
            (-8_388_609., -8_388_609.),
            (16_777_216., 16_777_216.),
            (-16_777_216., -16_777_216.),
        ] {
            let actual = sample(value, path);
            assert_eq!(
                actual.to_bits(),
                (expected as f32).to_bits(),
                "sample {value}, path {path}"
            );
        }
    }
}
#[test]
fn yoyo_crosses_negative_half_coordinates_without_an_extra_pixel() {
    let mut store = ObjectStore::new();
    let owner = store.create(ObjectType::Component);
    store.add_tween(
        Tween::new(owner, TweenProperty::Xy)
            .from_to(
                TweenValue {
                    x: -11.,
                    y: -21.,
                    ..Default::default()
                },
                TweenValue {
                    x: -10.,
                    y: -20.,
                    ..Default::default()
                },
            )
            .with_duration(1.)
            .with_ease(0)
            .with_repeat(1, true)
            .with_snapping(true),
    );
    for (time, x, y) in [
        (0., -11., -21.),
        (0.5, -10., -20.),
        (1., -10., -20.),
        (1.5, -10., -20.),
        (2., -11., -21.),
    ] {
        assert!(store.seek_tween(owner, TweenProperty::Xy, time));
        let value = store.tween_state(owner, TweenProperty::Xy).unwrap().value();
        assert_eq!(value.position(), Point::new(x, y), "time {time}");
        assert_eq!(store.object(owner).unwrap().position(), Point::new(x, y));
    }
}

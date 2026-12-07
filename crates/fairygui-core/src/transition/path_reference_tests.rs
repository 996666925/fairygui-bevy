//! Samples produced by executing the official GPath from FairyGUI-layabox/source/bin/fairygui.js.
use super::*;
fn cases() -> Vec<(&'static str, Vec<PathPoint>, usize, f32, Vec<(f32, Point)>)> {
    vec![
        (
            "single_spline_to_straight",
            vec![
                PathPoint::spline(40.0, 30.0),
                PathPoint::straight(140.0, 130.0),
            ],
            1,
            141.4213562,
            vec![
                (0.0, Point::new(40.0, 30.0)),
                (0.125, Point::new(48.3984375, 38.3984375)),
                (0.25, Point::new(60.3125, 50.3125)),
                (0.5, Point::new(90.0, 80.0)),
                (0.75, Point::new(119.6875, 109.6875)),
                (0.875, Point::new(131.6015625, 121.6015625)),
                (1.0, Point::new(140.0, 130.0)),
            ],
        ),
        (
            "isolated_spline_between_lines",
            vec![
                PathPoint::straight(10.0, 20.0),
                PathPoint::spline(110.0, 20.0),
                PathPoint::straight(210.0, 120.0),
                PathPoint::straight(310.0, 120.0),
            ],
            3,
            341.4213562,
            vec![
                (0.0, Point::new(10.0, 20.0)),
                (0.125, Point::new(52.67766953, 20.0)),
                (0.25, Point::new(95.35533906, 20.0)),
                (0.5, Point::new(160.0, 70.0)),
                (0.75, Point::new(224.6446609, 120.0)),
                (0.875, Point::new(267.3223305, 120.0)),
                (1.0, Point::new(310.0, 120.0)),
            ],
        ),
        (
            "single_spline_before_bezier",
            vec![
                PathPoint::spline(40.0, 30.0),
                PathPoint::bezier(140.0, 130.0, Point::new(210.0, 210.0)),
                PathPoint::straight(300.0, 30.0),
            ],
            2,
            330.1009789,
            vec![
                (0.0, Point::new(40.0, 30.0)),
                (0.125, Point::new(64.8742194, 54.8742194)),
                (0.25, Point::new(100.3843949, 90.38439485)),
                (0.5, Point::new(157.8464536, 145.9597305)),
                (0.75, Point::new(225.0971504, 137.7188586)),
                (0.875, Point::new(261.5920561, 96.29417766)),
                (1.0, Point::new(300.0, 30.0)),
            ],
        ),
        (
            "separated_single_splines",
            vec![
                PathPoint::spline(10.0, 20.0),
                PathPoint::straight(110.0, 20.0),
                PathPoint::spline(210.0, 120.0),
                PathPoint::straight(310.0, 120.0),
            ],
            3,
            341.4213562,
            vec![
                (0.0, Point::new(10.0, 20.0)),
                (0.125, Point::new(50.8863467, 20.0)),
                (0.25, Point::new(99.77475644, 20.0)),
                (0.5, Point::new(160.0, 70.0)),
                (0.75, Point::new(220.2252436, 120.0)),
                (0.875, Point::new(269.1136533, 120.0)),
                (1.0, Point::new(310.0, 120.0)),
            ],
        ),
        (
            "zero_length_offset",
            vec![
                PathPoint::straight(40.0, 30.0),
                PathPoint::straight(40.0, 30.0),
            ],
            1,
            0.0,
            vec![
                (0.0, Point::new(0.0, 0.0)),
                (0.125, Point::new(0.0, 0.0)),
                (0.25, Point::new(0.0, 0.0)),
                (0.5, Point::new(0.0, 0.0)),
                (0.75, Point::new(0.0, 0.0)),
                (0.875, Point::new(0.0, 0.0)),
                (1.0, Point::new(40.0, 30.0)),
            ],
        ),
        (
            "zero_length_spline",
            vec![
                PathPoint::spline(40.0, 30.0),
                PathPoint::straight(40.0, 30.0),
            ],
            1,
            0.0,
            vec![
                (0.0, Point::new(0.0, 0.0)),
                (0.125, Point::new(0.0, 0.0)),
                (0.25, Point::new(0.0, 0.0)),
                (0.5, Point::new(0.0, 0.0)),
                (0.75, Point::new(0.0, 0.0)),
                (0.875, Point::new(0.0, 0.0)),
                (1.0, Point::new(40.0, 30.0)),
            ],
        ),
        (
            "leading_zero_segment",
            vec![
                PathPoint::straight(40.0, 30.0),
                PathPoint::spline(40.0, 30.0),
                PathPoint::straight(140.0, 130.0),
            ],
            2,
            141.4213562,
            vec![
                (0.0, Point::new(40.0, 30.0)),
                (0.125, Point::new(48.3984375, 38.3984375)),
                (0.25, Point::new(60.3125, 50.3125)),
                (0.5, Point::new(90.0, 80.0)),
                (0.75, Point::new(119.6875, 109.6875)),
                (0.875, Point::new(131.6015625, 121.6015625)),
                (1.0, Point::new(140.0, 130.0)),
            ],
        ),
        (
            "trailing_zero_segment",
            vec![
                PathPoint::spline(40.0, 30.0),
                PathPoint::straight(140.0, 130.0),
                PathPoint::straight(140.0, 130.0),
            ],
            2,
            141.4213562,
            vec![
                (0.0, Point::new(40.0, 30.0)),
                (0.125, Point::new(48.3984375, 38.3984375)),
                (0.25, Point::new(60.3125, 50.3125)),
                (0.5, Point::new(90.0, 80.0)),
                (0.75, Point::new(119.6875, 109.6875)),
                (0.875, Point::new(131.6015625, 121.6015625)),
                (1.0, Point::new(140.0, 130.0)),
            ],
        ),
        (
            "zero_chord_bezier",
            vec![
                PathPoint::bezier(40.0, 30.0, Point::new(200.0, 300.0)),
                PathPoint::straight(40.0, 30.0),
            ],
            1,
            0.0,
            vec![
                (0.0, Point::new(0.0, 0.0)),
                (0.125, Point::new(0.0, 0.0)),
                (0.25, Point::new(0.0, 0.0)),
                (0.5, Point::new(0.0, 0.0)),
                (0.75, Point::new(0.0, 0.0)),
                (0.875, Point::new(0.0, 0.0)),
                (1.0, Point::new(40.0, 30.0)),
            ],
        ),
    ]
}
fn close(actual: Point, expected: Point, case: &str, t: f32) {
    assert!(
        (actual.x - expected.x).abs() < 0.001 && (actual.y - expected.y).abs() < 0.001,
        "{case} t={t}: expected {expected:?}, got {actual:?}"
    );
}
#[test]
fn isolated_splines_and_zero_length_segments_match_native_samples() {
    for (name, points, count, length, samples) in cases() {
        let path = GPath::new(&points);
        assert_eq!(path.segment_count(), count, "{name}");
        assert!((path.length() - length).abs() < 0.001, "{name}");
        for (t, expected) in samples {
            close(path.point_at(t), expected, name, t);
        }
    }
}
#[test]
fn exported_transition_path_preserves_relative_start_with_mixed_curve_segments() {
    use crate::transition::{TransitionValue, TweenConfig};
    for (name, points, _, _, samples) in cases() {
        let config = TweenConfig {
            duration: 1.,
            ease_type: 0,
            repeat: 1,
            yoyo: true,
            end_label: None,
            path: Some(GPath::new(&points)),
            start_value: TransitionValue::Pair {
                use_x: true,
                use_y: true,
                x: 23.,
                y: -17.,
            },
            end_value: TransitionValue::Pair {
                use_x: true,
                use_y: true,
                x: 999.,
                y: 999.,
            },
        };
        for (t, expected) in samples {
            let TransitionValue::Pair { x, y, .. } = config.value_at(config.progress_at(t)) else {
                panic!("missing path value")
            };
            close(
                Point::new(x, y),
                Point::new(expected.x + 23., expected.y - 17.),
                name,
                t,
            );
        }
    }
}

use super::*;
use fairygui_core::transition::{
    ActionType, Transition, TransitionItem, TransitionValue, TweenConfig,
};

fn source() -> Transition {
    let mut transition = Transition::default();
    transition.name = "t0".into();
    transition.items = vec![TransitionItem {
        action: ActionType::Alpha,
        time: 0.,
        target_index: -1,
        label: Some("start".into()),
        value: TransitionValue::None,
        tween: Some(TweenConfig {
            duration: 1.,
            ease_type: 0,
            repeat: 0,
            yoyo: false,
            end_label: Some("end".into()),
            path: None,
            start_value: TransitionValue::Scalar(0.),
            end_value: TransitionValue::Scalar(1.),
        }),
    }];
    transition
}

#[test]
fn label_snapshots_cover_endpoints_and_detect_schema_changes_without_replaying_value_edits() {
    let mut source = source();
    let snapshot = GuiTransitionState::from_transition(&source);
    assert_eq!(snapshot.label_names(), &["end", "start"]);
    assert!(snapshot.matches_label_names(&["start", "end"]));
    assert!(snapshot.matches(&source));
    source.items[0].tween.as_mut().unwrap().start_value = TransitionValue::Scalar(0.5);
    assert!(snapshot.matches(&source));
    source.items.push(source.items[0].clone());
    assert!(
        snapshot.matches(&source),
        "duplicate labels do not alter the name schema"
    );
    source.items[1].label = Some("added".into());
    assert!(!snapshot.matches(&source));
    let updated = GuiTransitionState::from_transition(&source);
    assert_eq!(updated.label_names(), &["added", "end", "start"]);
    assert!(!updated.matches_label_names(&["start", "end"]));
    source.items[0].tween.as_mut().unwrap().end_label = None;
    source.items[1].tween.as_mut().unwrap().end_label = None;
    assert!(!updated.matches(&source));
    let updated = GuiTransitionState::from_transition(&source);
    assert_eq!(updated.label_names(), &["added", "start"]);
}

#[test]
fn empty_and_missing_labels_have_the_same_schema_and_do_not_dirty_snapshots() {
    let mut source = source();
    source.items[0].label = None;
    source.items[0].tween.as_mut().unwrap().end_label = Some(String::new());
    let snapshot = GuiTransitionState::from_transition(&source);
    assert!(snapshot.label_names().is_empty());
    assert!(snapshot.matches_label_names(&[]));
    source.items[0].label = Some(String::new());
    source.items[0].tween.as_mut().unwrap().end_label = None;
    assert!(snapshot.matches(&source));
}

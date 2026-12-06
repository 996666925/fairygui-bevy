use super::*;
use crate::{
    FairyGuiPlugin, FairyGuiRoot, FuiAsset, GuiMut, GuiQuery, GuiRootView, GuiTransform,
    GuiTransitionCallback, GuiTransitionComplete, GuiTransitionHook, GuiTransitions,
};
use bevy::ecs::system::SystemState;
use fairygui_core::FuiPackage;

fn fixture() -> (App, Entity, Entity, Entity) {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        bevy::asset::AssetPlugin::default(),
        FairyGuiPlugin,
    ))
    .init_resource::<ButtonInput<MouseButton>>()
    .add_message::<bevy::input::mouse::MouseWheel>()
    .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_millis(100),
    ));
    let package = FuiPackage::parse(
        "Transition",
        include_bytes!("../../fairygui-core/tests/fixtures/Transition.fui"),
    )
    .unwrap();
    let asset = app
        .world_mut()
        .resource_mut::<Assets<FuiAsset>>()
        .add(FuiAsset {
            package,
            res_key: "ui/Transition".into(),
        });
    let owner = app
        .world_mut()
        .spawn(FairyGuiRoot::new(asset, "PowerUp"))
        .id();
    app.update();
    let view = app.world().get::<GuiRootView>(owner).unwrap().0;
    let mut query = SystemState::<GuiQuery>::new(app.world_mut());
    let value = query
        .get(app.world())
        .unwrap()
        .find_by_name(owner, "value")
        .unwrap();
    (app, owner, view, value)
}
fn edit<R>(
    app: &mut App,
    owner: Entity,
    f: impl FnOnce(&mut GuiTransitionMut<'_, '_, '_>) -> R,
) -> R {
    let mut state = SystemState::<GuiMut>::new(app.world_mut());
    let value = f(&mut state
        .get_mut(app.world_mut())
        .unwrap()
        .transition_mut(owner, "t0")
        .unwrap());
    state.apply(app.world_mut());
    value
}
fn xy(app: &App, entity: Entity) -> Vec2 {
    app.world().get::<GuiTransform>(entity).unwrap().position
}

#[test]
fn entity_transition_edits_project_exported_values_duration_targets_and_pause_without_replay() {
    let (mut app, owner, view, value) = fixture();
    let duration = app
        .world()
        .get::<GuiTransitions>(view)
        .unwrap()
        .get("t0")
        .unwrap()
        .duration();
    edit(&mut app, owner, |transition| {
        assert_eq!(transition.name(), "t0");
        assert_eq!(
            transition.set_value("play_num_now", TransitionEditValue::Pair { x: 10., y: 20. }),
            Ok(2)
        );
        transition
            .set_value("end", TransitionEditValue::Pair { x: 60., y: -100. })
            .unwrap();
        transition.set_duration("play_num_now", 0.5).unwrap();
        transition.set_target("play_num_now", Some(value)).unwrap();
        let start = transition.label_time("play_num_now").unwrap() + 0.25;
        assert!(transition.play(TransitionPlayOptions {
            start_time: start,
            ..default()
        }));
        assert!(transition.set_paused(true));
    });
    app.update();
    assert!((xy(&app, value) - Vec2::new(38., 20.)).length() < 0.001);
    let snapshot = app
        .world()
        .get::<GuiTransitions>(view)
        .unwrap()
        .get("t0")
        .unwrap()
        .clone();
    assert!(snapshot.is_paused() && snapshot.is_playing());
    assert_eq!(snapshot.duration(), duration);
    app.update();
    assert_eq!(
        app.world().get::<GuiTransitions>(view).unwrap().get("t0"),
        Some(&snapshot)
    );
    edit(&mut app, view, |transition| {
        assert!(transition.set_time_scale(2.));
        assert!(transition.set_paused(false));
    });
    app.update();
    let state = app
        .world()
        .get::<GuiTransitions>(view)
        .unwrap()
        .get("t0")
        .unwrap();
    assert_eq!(state.time_scale(), 2.);
    assert_eq!(state.play_generation(), snapshot.play_generation());
    assert!(state.time() > snapshot.time());
}

#[test]
fn entity_transition_retargeting_live_tween_uses_child_owner_and_none_restores_self() {
    let (mut app, owner, _, value) = fixture();
    let external = app
        .world_mut()
        .spawn(FairyGuiRoot::from_type(crate::ObjectType::Component).with_parent(owner))
        .id();
    app.update();
    let external_view = app.world().get::<GuiRootView>(external).unwrap().0;
    edit(&mut app, owner, |transition| {
        transition.set_duration("play_num_now", 2.).unwrap();
        transition
            .set_value("play_num_now", TransitionEditValue::Pair { x: 10., y: 20. })
            .unwrap();
        transition
            .set_value("end", TransitionEditValue::Pair { x: 60., y: -100. })
            .unwrap();
        transition.set_target("play_num_now", Some(value)).unwrap();
        let start = transition.label_time("play_num_now").unwrap() + 0.1;
        assert!(transition.play(TransitionPlayOptions {
            start_time: start,
            ..default()
        }));
    });
    app.update();
    let old = xy(&app, value);
    edit(&mut app, owner, |transition| {
        transition
            .set_target("play_num_now", Some(external))
            .unwrap();
    });
    app.update();
    assert_eq!(xy(&app, value), old);
    assert_ne!(xy(&app, external_view), Vec2::ZERO);
    let held = xy(&app, external_view);
    edit(&mut app, owner, |transition| {
        transition.set_target("play_num_now", None).unwrap();
    });
    app.update();
    assert_eq!(xy(&app, external_view), held);
    let window_view = app.world().get::<GuiRootView>(owner).unwrap().0;
    assert_ne!(xy(&app, window_view), Vec2::ZERO);
}

#[test]
fn entity_transition_editor_rejects_unready_owners_and_invalid_targets_atomically() {
    let (mut app, owner, view, value) = fixture();
    let empty = app
        .world_mut()
        .spawn(FairyGuiRoot::from_type(crate::ObjectType::Component))
        .id();
    let unavailable = app.world().resource::<Assets<FuiAsset>>().reserve_handle();
    let pending = app
        .world_mut()
        .spawn(FairyGuiRoot::new(unavailable, "Main"))
        .id();
    let missing = app.world_mut().spawn_empty().id();
    app.world_mut().despawn(missing);
    app.update();
    let mut service = SystemState::<GuiMut>::new(app.world_mut());
    {
        let mut gui = service.get_mut(app.world_mut()).unwrap();
        for invalid in [empty, pending, missing] {
            assert!(gui.transition_mut(invalid, "t0").is_none());
        }
        assert!(gui.transition_mut(owner, "missing").is_none());
        let mut transition = gui.transition_mut(owner, "t0").unwrap();
        transition.set_target("play_num_now", Some(value)).unwrap();
        for invalid in [empty, pending, missing] {
            assert_eq!(
                transition.set_target("play_num_now", Some(invalid)),
                Err(TransitionEditError::InvalidTarget)
            );
        }
        assert_eq!(
            transition.set_value("end", TransitionEditValue::Scalar(1.)),
            Err(TransitionEditError::IncompatibleValue {
                label: "end".into(),
                action: fairygui_core::transition::ActionType::Xy
            })
        );
        assert_eq!(
            transition.set_duration("play_num_now", f32::NAN),
            Err(TransitionEditError::InvalidValue)
        );
        assert!(matches!(
            transition.set_value("missing", TransitionEditValue::Visible(false)),
            Err(TransitionEditError::LabelNotFound(_))
        ));
    }
    service.apply(app.world_mut());
    app.world_mut()
        .get_mut::<FairyGuiRoot>(owner)
        .unwrap()
        .item_name = "GoodHit".into();
    {
        let mut gui = service.get_mut(app.world_mut()).unwrap();
        assert!(gui.transition_mut(owner, "t0").is_none());
        assert!(gui.transition_mut(view, "t0").is_some());
    }
}

#[test]
fn entity_transition_hooks_deliver_once_and_clearing_preserves_label_notifications() {
    #[derive(Resource, Default)]
    struct Seen {
        callbacks: Vec<u64>,
        labels: usize,
    }
    let (mut app, owner, view, _) = fixture();
    app.init_resource::<Seen>();
    app.world_mut()
        .entity_mut(view)
        .observe(|event: On<GuiTransitionCallback>, mut seen: ResMut<Seen>| {
            seen.callbacks.push(event.callback.listener)
        })
        .observe(|_: On<GuiTransitionHook>, mut seen: ResMut<Seen>| seen.labels += 1);
    edit(&mut app, owner, |transition| {
        transition.set_hook("play_num_now", Some(42)).unwrap();
        assert!(transition.play(default()));
    });
    for _ in 0..80 {
        app.update();
    }
    assert_eq!(app.world().resource::<Seen>().callbacks, [42]);
    let labels = app.world().resource::<Seen>().labels;
    assert!(labels > 0);
    edit(&mut app, owner, |transition| {
        transition.clear_hooks().unwrap();
        assert!(transition.play(default()));
    });
    for _ in 0..80 {
        app.update();
    }
    assert_eq!(app.world().resource::<Seen>().callbacks, [42]);
    assert!(app.world().resource::<Seen>().labels > labels);
}

#[test]
fn entity_transition_autoplay_snapshot_and_live_repeat_count_follow_stage_lifecycle() {
    let (mut app, owner, view, _) = fixture();
    edit(&mut app, owner, |transition| {
        assert_eq!(
            transition.set_auto_play_with_options(true, -1, 0.2),
            Ok(true)
        );
        assert_eq!(
            transition.set_auto_play_with_options(true, 4, 1.),
            Ok(false)
        );
    });
    app.update();
    let snapshot = app
        .world()
        .get::<GuiTransitions>(view)
        .unwrap()
        .get("t0")
        .unwrap();
    assert!(snapshot.auto_play() && snapshot.is_playing());
    assert_eq!(snapshot.auto_play_times(), -1);
    assert_eq!(snapshot.auto_play_delay(), 0.2);
    let generation = snapshot.play_generation();
    edit(&mut app, owner, |transition| {
        assert!(transition.change_play_times(1));
    });
    let mut completed = Vec::new();
    for _ in 0..80 {
        app.update();
        completed.extend(
            app.world_mut()
                .resource_mut::<Messages<GuiTransitionComplete>>()
                .drain(),
        );
    }
    assert!(
        completed
            .iter()
            .any(|event| event.entity == view && event.play_generation == generation)
    );
    edit(&mut app, owner, |transition| {
        assert_eq!(transition.set_auto_play(false), Ok(true));
    });
    app.update();
    assert!(
        !app.world()
            .get::<GuiTransitions>(view)
            .unwrap()
            .get("t0")
            .unwrap()
            .auto_play()
    );
    let tick = app
        .world()
        .entity(view)
        .get_ref::<GuiTransitions>()
        .unwrap()
        .last_changed();
    app.update();
    assert_eq!(
        app.world()
            .entity(view)
            .get_ref::<GuiTransitions>()
            .unwrap()
            .last_changed(),
        tick
    );
}

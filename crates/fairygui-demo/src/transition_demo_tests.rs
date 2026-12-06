use super::*;
use crate::demos::{self, DemoRootKind};
use bevy::ecs::system::SystemState;

fn fixture(index: usize) -> (App, Entity, Entity) {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        bevy::asset::AssetPlugin::default(),
        FairyGuiPlugin,
    ))
    .init_asset::<bevy::audio::AudioSource>()
    .init_resource::<ButtonInput<MouseButton>>()
    .init_resource::<ButtonInput<KeyCode>>()
    .init_resource::<DemoController>()
    .add_message::<bevy::input::mouse::MouseWheel>()
    .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_millis(25),
    ))
    .add_systems(
        Update,
        demos::initialize_demo_roots.in_set(GuiSystems::Initialize),
    );
    install(&mut app);
    let package = fairygui_bevy::core::FuiPackage::parse(
        "Transition",
        include_bytes!("../assets/ui/Transition.fui"),
    )
    .unwrap();
    let asset = app
        .world_mut()
        .resource_mut::<Assets<FuiAsset>>()
        .add(FuiAsset {
            package,
            res_key: "ui/Transition".into(),
        });
    let menu = app
        .world_mut()
        .spawn(FairyGuiRoot::new(asset.clone(), "Main"))
        .id();
    app.world_mut().resource_mut::<DemoController>().root_owner = Some(menu);
    let name = [
        Boss::ITEM_NAME,
        BossSkill::ITEM_NAME,
        Trap::ITEM_NAME,
        GoodHit::ITEM_NAME,
        PowerUp::ITEM_NAME,
        PathDemo::ITEM_NAME,
    ][index];
    let owner = app
        .world_mut()
        .spawn((
            FairyGuiRoot::new(asset, name),
            DemoRootKind::TransitionSample { index },
        ))
        .id();
    for _ in 0..3 {
        app.update();
    }
    let view = app.world().get::<GuiRootView>(owner).unwrap().0;
    (app, owner, view)
}
fn edit(app: &mut App, owner: Entity, f: impl FnOnce(&mut GuiTransitionMut<'_, '_, '_>)) {
    let mut params = SystemState::<GuiMut>::new(app.world_mut());
    f(&mut params
        .get_mut(app.world_mut())
        .unwrap()
        .transition_mut(owner, "t0")
        .unwrap());
    params.apply(app.world_mut());
}
fn key(app: &mut App, key: KeyCode) {
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(key);
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .reset_all();
}
fn snapshot(app: &App, view: Entity) -> &GuiTransitionState {
    app.world()
        .get::<GuiTransitions>(view)
        .unwrap()
        .get("t0")
        .unwrap()
}

#[test]
fn all_exported_samples_bind_start_and_restore_the_menu_after_stopping() {
    for index in 0..6 {
        let (mut app, owner, view) = fixture(index);
        assert!(snapshot(&app, view).is_playing(), "sample {index}");
        assert!(
            app.world()
                .resource::<DemoController>()
                .transition_sample
                .is_some()
        );
        edit(&mut app, owner, |transition| {
            assert!(transition.stop(false, false));
        });
        for _ in 0..3 {
            app.update();
        }
        assert!(!app.world().entities().contains(owner));
        assert!(!app.world().entities().contains(view));
        let controller = app.world().resource::<DemoController>();
        assert!(controller.transition_sample_owner.is_none());
        assert!(controller.transition_sample.is_none());
        let mut query = SystemState::<GuiQuery>::new(app.world_mut());
        let gui = query.get(app.world()).unwrap();
        let group = gui
            .child_by_name(
                app.world().resource::<DemoController>().root_owner.unwrap(),
                "g0",
            )
            .unwrap();
        assert!(gui.display(group).unwrap().visible);
    }
}

#[test]
fn keyboard_controls_read_current_playback_state_and_preserve_generation_until_reverse() {
    let (mut app, owner, view) = fixture(0);
    edit(&mut app, owner, |transition| {
        assert!(transition.set_paused(true));
        assert!(transition.set_time_scale(3.));
    });
    app.update();
    let generation = snapshot(&app, view).play_generation();
    key(&mut app, KeyCode::Space);
    assert!(!snapshot(&app, view).is_paused());
    assert_eq!(snapshot(&app, view).play_generation(), generation);
    key(&mut app, KeyCode::ArrowDown);
    assert_eq!(snapshot(&app, view).time_scale(), 1.5);
    key(&mut app, KeyCode::Space);
    let paused = snapshot(&app, view).time();
    for _ in 0..4 {
        app.update();
    }
    assert_eq!(snapshot(&app, view).time(), paused);
    key(&mut app, KeyCode::KeyR);
    assert!(snapshot(&app, view).is_reversed());
    assert!(!snapshot(&app, view).is_paused());
    assert!(snapshot(&app, view).play_generation() > generation);
}

#[test]
fn power_up_numbers_start_at_the_typed_label_and_keep_the_native_independent_clock() {
    let (mut app, owner, view) = fixture(4);
    let value = app
        .world()
        .get::<NumberTween>(view)
        .unwrap()
        .binding
        .value
        .entity();
    assert_eq!(app.world().get::<GuiText>(value).unwrap().value(), "10000");
    for _ in 0..150 {
        if app
            .world()
            .get::<NumberTween>(view)
            .unwrap()
            .elapsed
            .is_some()
        {
            break;
        }
        app.update();
    }
    assert!(
        app.world()
            .get::<NumberTween>(view)
            .unwrap()
            .elapsed
            .is_some()
    );
    edit(&mut app, owner, |transition| {
        transition.set_paused(true);
        transition.set_time_scale(0.25);
    });
    app.update();
    let paused = snapshot(&app, view).time();
    for _ in 0..14 {
        app.update();
    }
    assert_eq!(snapshot(&app, view).time(), paused);
    assert_eq!(app.world().get::<GuiText>(value).unwrap().value(), "12000");
    assert!(
        app.world()
            .get::<NumberTween>(view)
            .unwrap()
            .elapsed
            .is_none()
    );
    assert!(app.world().entities().contains(owner));
}

#[test]
fn stale_completion_and_replaced_views_cannot_close_a_new_sample() {
    let (mut app, owner, view) = fixture(0);
    let generation = snapshot(&app, view).play_generation();
    edit(&mut app, owner, |transition| {
        transition.set_paused(true);
    });
    app.update();
    app.world_mut().trigger(GuiTransitionComplete {
        entity: view,
        transition: "t0".into(),
        play_generation: generation.wrapping_sub(1),
    });
    app.update();
    assert!(app.world().entities().contains(owner));
    assert!(
        !app.world()
            .get::<Playback<BossT0Label>>(view)
            .unwrap()
            .completed_generation
            .is_some()
    );
    // An already accepted completion can still be pending when another
    // observer restarts this same instance before the Respond cleanup.
    app.world_mut()
        .get_mut::<Playback<BossT0Label>>(view)
        .unwrap()
        .completed_generation = Some(generation);
    edit(&mut app, owner, |transition| {
        assert!(transition.play(default()));
        assert!(transition.set_paused(true));
    });
    app.update();
    assert!(snapshot(&app, view).play_generation() > generation);
    assert!(app.world().entities().contains(owner));
    let new_owner = app.world_mut().spawn_empty().id();
    app.world_mut()
        .resource_mut::<DemoController>()
        .transition_sample_owner = Some(new_owner);
    edit(&mut app, owner, |transition| {
        transition.stop(false, false);
    });
    for _ in 0..3 {
        app.update();
    }
    assert!(!app.world().entities().contains(owner));
    assert_eq!(
        app.world()
            .resource::<DemoController>()
            .transition_sample_owner,
        Some(new_owner)
    );
    assert!(app.world().entities().contains(new_owner));
}

#[test]
fn natural_completion_is_observed_on_its_view_and_releases_the_sample() {
    let (mut app, owner, view) = fixture(0);
    for _ in 0..500 {
        if !app.world().entities().contains(owner) {
            break;
        }
        app.update();
    }
    assert!(!app.world().entities().contains(owner));
    assert!(!app.world().entities().contains(view));
    assert!(
        app.world()
            .resource::<DemoController>()
            .transition_sample
            .is_none()
    );
}

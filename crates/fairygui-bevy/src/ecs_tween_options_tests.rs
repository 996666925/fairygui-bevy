use super::*;
use crate::core::package::ObjectType;
use crate::{FairyGuiPlugin, FairyGuiRoot, GuiProgressState, GuiWorldExt};

#[derive(Resource, Default)]
struct Completed(Vec<(GuiTweenProperty, f64)>);
fn completed(
    event: On<GuiTweenComplete>,
    values: Query<&GuiProgressState>,
    mut result: ResMut<Completed>,
) {
    result
        .0
        .push((event.property, values.get(event.entity).unwrap().value()));
}
fn fixture() -> (App, Entity) {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        bevy::asset::AssetPlugin::default(),
        FairyGuiPlugin,
    ))
    .init_resource::<ButtonInput<MouseButton>>()
    .init_resource::<Completed>()
    .add_message::<bevy::input::mouse::MouseWheel>()
    .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::ZERO,
    ));
    let owner = app
        .world_mut()
        .spawn(FairyGuiRoot::from_type(ObjectType::ProgressBar))
        .id();
    app.update();
    app.world_mut().gui_mut(owner).unwrap().set_progress(0.);
    app.update();
    let view = app.world().get::<crate::GuiRootView>(owner).unwrap().0;
    app.world_mut().entity_mut(view).observe(completed);
    (app, owner)
}
fn advance(app: &mut App, seconds: f32) {
    app.world_mut()
        .non_send_mut::<crate::GuiRuntime>()
        .store_mut()
        .advance_tweens(seconds);
    app.update();
}
fn value(app: &App, owner: Entity) -> f64 {
    let view = app.world().get::<crate::GuiRootView>(owner).unwrap().0;
    app.world().get::<GuiProgressState>(view).unwrap().value()
}
#[test]
fn repeated_progress_uses_native_easing_and_preserves_raw_values_and_disposal() {
    let (mut app, owner) = fixture();
    assert!(app.world_mut().gui_mut(owner).unwrap().tween_with_options(
        GuiTweenTarget::Progress(100.),
        GuiTweenOptions {
            duration: 5.,
            repeat: -1,
            ..default()
        }
    ));
    advance(&mut app, 2.5);
    assert_eq!(value(&app, owner), 75.);
    let view = app.world().get::<crate::GuiRootView>(owner).unwrap().0;
    assert!(
        app.world()
            .get::<GuiProgressState>(view)
            .unwrap()
            .is_tweening()
    );
    advance(&mut app, 2.5);
    assert_eq!(value(&app, owner), 0.);
    advance(&mut app, 2.5);
    assert_eq!(value(&app, owner), 75.);
    assert!(app.world().resource::<Completed>().0.is_empty());
    app.world_mut()
        .gui_mut(owner)
        .unwrap()
        .stop_tween(GuiTweenProperty::Progress);
    advance(&mut app, 1.);
    assert_eq!(value(&app, owner), 75.);
    assert!(
        !app.world()
            .get::<GuiProgressState>(view)
            .unwrap()
            .is_tweening()
    );
    app.world_mut().gui_mut(owner).unwrap().tween_with_options(
        GuiTweenTarget::Progress(150.),
        GuiTweenOptions {
            duration: 1.,
            ease: 0,
            ..default()
        },
    );
    advance(&mut app, 1.);
    assert_eq!(value(&app, owner), 150.);
    assert_eq!(
        app.world().get::<GuiProgressState>(view).unwrap().percent(),
        1.
    );
    assert_eq!(
        app.world().resource::<Completed>().0,
        [(GuiTweenProperty::Progress, 150.)]
    );
    app.world_mut().gui_mut(owner).unwrap().tween_with_options(
        GuiTweenTarget::Progress(0.),
        GuiTweenOptions {
            duration: 1.,
            repeat: -1,
            ..default()
        },
    );
    app.world_mut().despawn(owner);
    app.update();
    assert_eq!(
        app.world()
            .non_send::<crate::GuiRuntime>()
            .store()
            .tween_count(),
        0
    );
}
#[test]
fn delay_speed_yoyo_snapping_and_validation_preserve_active_tweens() {
    let (mut app, owner) = fixture();
    let options = GuiTweenOptions {
        duration: 1.,
        delay: 0.5,
        ease: 0,
        repeat: 1,
        yoyo: true,
        snapping: true,
        time_scale: 2.,
        ..default()
    };
    app.world_mut()
        .gui_mut(owner)
        .unwrap()
        .tween_with_options(GuiTweenTarget::Progress(9.), options);
    for invalid in [
        GuiTweenOptions {
            duration: f32::NAN,
            ..options
        },
        GuiTweenOptions {
            delay: -1.,
            ..options
        },
        GuiTweenOptions {
            time_scale: f32::INFINITY,
            ..options
        },
    ] {
        assert!(
            !app.world_mut()
                .gui_mut(owner)
                .unwrap()
                .tween_with_options(GuiTweenTarget::Progress(99.), invalid)
        );
    }
    assert!(
        !app.world_mut()
            .gui_mut(owner)
            .unwrap()
            .tween_with_options(GuiTweenTarget::Progress(f32::NAN), options)
    );
    advance(&mut app, 0.125);
    assert_eq!(value(&app, owner), 0.);
    advance(&mut app, 0.375);
    assert_eq!(value(&app, owner), 5.);
    advance(&mut app, 0.5);
    assert_eq!(value(&app, owner), 5.);
    advance(&mut app, 0.25);
    assert_eq!(value(&app, owner), 0.);
    assert_eq!(
        app.world().resource::<Completed>().0,
        [(GuiTweenProperty::Progress, 0.)]
    );
}
#[test]
fn zero_duration_honors_delay_and_zero_speed_and_wrong_control_is_rejected() {
    let (mut app, owner) = fixture();
    app.world_mut().gui_mut(owner).unwrap().tween_with_options(
        GuiTweenTarget::Progress(8.),
        GuiTweenOptions {
            delay: 0.5,
            ..default()
        },
    );
    assert_eq!(value(&app, owner), 0.);
    advance(&mut app, 0.25);
    assert_eq!(value(&app, owner), 0.);
    advance(&mut app, 0.25);
    assert_eq!(value(&app, owner), 8.);
    assert_eq!(app.world().resource::<Completed>().0.len(), 1);
    app.world_mut().gui_mut(owner).unwrap().tween_with_options(
        GuiTweenTarget::Progress(20.),
        GuiTweenOptions {
            time_scale: 0.,
            ..default()
        },
    );
    advance(&mut app, 5.);
    assert_eq!(value(&app, owner), 8.);
    assert_eq!(app.world().resource::<Completed>().0.len(), 1);
    let panel = app
        .world_mut()
        .spawn(FairyGuiRoot::from_type(ObjectType::Component))
        .id();
    app.update();
    assert!(
        !app.world_mut()
            .gui_mut(panel)
            .unwrap()
            .tween_with_options(GuiTweenTarget::Progress(5.), GuiTweenOptions::default())
    );
}

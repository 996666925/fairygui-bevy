use super::*;
use crate::core::package::ObjectType;
use crate::{FairyGuiPlugin, FairyGuiRoot, GuiRootView, GuiWorldExt};

fn fixture() -> (App, Entity, Entity) {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        bevy::asset::AssetPlugin::default(),
        FairyGuiPlugin,
    ))
    .init_resource::<ButtonInput<MouseButton>>()
    .add_message::<bevy::input::mouse::MouseWheel>()
    .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::ZERO,
    ));
    let owner = app
        .world_mut()
        .spawn(FairyGuiRoot::from_type(ObjectType::Component))
        .id();
    app.update();
    let view = app.world().get::<GuiRootView>(owner).unwrap().0;
    (app, owner, view)
}
fn seek(app: &mut App, owner: Entity, seconds: f32) {
    app.world_mut()
        .gui_mut(owner)
        .unwrap()
        .tween_mut(GuiTweenProperty::Rotation)
        .unwrap()
        .seek(seconds);
    app.update();
}
fn rotation(app: &App, view: Entity) -> f32 {
    app.world()
        .get::<crate::GuiTransform>(view)
        .unwrap()
        .rotation()
}
fn close(actual: f32, expected: f32) {
    assert!(
        (actual - expected).abs() < 0.002,
        "expected {expected}, got {actual}"
    );
}
#[test]
fn default_elastic_and_unknown_ease_ids_match_native_property_samples() {
    let (mut app, owner, view) = fixture();
    // Quarter-time samples recorded from the official JS evaluator.
    for (ease, expected) in [
        (22, -0.5524272),
        (23, 70.08444),
        (24, 2.579667),
        (31, 43.75),
        (-1, 43.75),
    ] {
        app.world_mut().gui_mut(owner).unwrap().set_rotation(0.);
        assert!(app.world_mut().gui_mut(view).unwrap().tween_with_options(
            GuiTweenTarget::Rotation(100.),
            GuiTweenOptions {
                duration: 1.,
                ease,
                ..default()
            }
        ));
        seek(&mut app, owner, 0.25);
        close(rotation(&app, view), expected);
        seek(&mut app, owner, 1.);
        close(rotation(&app, view), 100.);
    }
}
#[test]
fn custom_parameters_survive_state_projection_pause_yoyo_and_finish() {
    let (mut app, owner, view) = fixture();
    assert!(app.world_mut().gui_mut(owner).unwrap().tween_with_options(
        GuiTweenTarget::Rotation(100.),
        GuiTweenOptions {
            duration: 2.5,
            ease: 23,
            ease_overshoot_or_amplitude: 2.,
            ease_period: 0.7,
            repeat: 1,
            yoyo: true,
            ..default()
        }
    ));
    app.world_mut()
        .gui_mut(view)
        .unwrap()
        .tween_mut(GuiTweenProperty::Rotation)
        .unwrap()
        .set_paused(true);
    seek(&mut app, owner, 0.625);
    close(rotation(&app, view), 67.088646);
    let projected = app
        .world()
        .get::<GuiTweens>(view)
        .unwrap()
        .get(GuiTweenProperty::Rotation)
        .unwrap();
    assert_eq!(projected.ease_type(), 23);
    assert_eq!(projected.ease_overshoot_or_amplitude(), 2.);
    assert_eq!(projected.ease_period(), 0.7);
    assert!(projected.is_paused());
    seek(&mut app, owner, 4.375);
    close(rotation(&app, view), 67.088646);
    app.world_mut()
        .gui_mut(view)
        .unwrap()
        .tween_mut(GuiTweenProperty::Rotation)
        .unwrap()
        .finish();
    app.update();
    close(rotation(&app, view), 0.);
    assert!(app.world().get::<GuiTweens>(view).is_none());
}
#[test]
fn invalid_easing_parameters_preserve_running_tween_and_other_eases_ignore_them() {
    let (mut app, owner, view) = fixture();
    let base = GuiTweenOptions {
        duration: 2.,
        ease: 0,
        ..default()
    };
    assert!(
        app.world_mut()
            .gui_mut(owner)
            .unwrap()
            .tween_with_options(GuiTweenTarget::Rotation(100.), base)
    );
    for invalid in [
        GuiTweenOptions {
            ease_period: f32::NAN,
            ..base
        },
        GuiTweenOptions {
            ease_period: f32::INFINITY,
            ..base
        },
        GuiTweenOptions {
            ease_overshoot_or_amplitude: f32::NAN,
            ..base
        },
        GuiTweenOptions {
            ease_overshoot_or_amplitude: f32::NEG_INFINITY,
            ..base
        },
    ] {
        assert!(
            !app.world_mut()
                .gui_mut(view)
                .unwrap()
                .tween_with_options(GuiTweenTarget::Rotation(999.), invalid)
        );
    }
    seek(&mut app, owner, 1.);
    close(rotation(&app, view), 50.);
    app.world_mut().gui_mut(view).unwrap().set_rotation(0.);
    assert!(app.world_mut().gui_mut(owner).unwrap().tween_with_options(
        GuiTweenTarget::Rotation(100.),
        GuiTweenOptions {
            ease_period: -1.,
            ease_overshoot_or_amplitude: -2.,
            ..base
        }
    ));
    seek(&mut app, owner, 1.);
    close(rotation(&app, view), 50.);
}

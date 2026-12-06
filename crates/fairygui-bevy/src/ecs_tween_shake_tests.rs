use super::*;
use crate::core::{
    package::ObjectType,
    transition::{GPath, PathPoint},
};
use crate::{FairyGuiPlugin, FairyGuiRoot, GuiColor, GuiRootView, GuiWorldExt};

#[derive(Resource, Default)]
struct Completed(Vec<(Entity, GuiTweenProperty, Vec2)>);
fn completed(event: On<GuiTweenComplete>, gui: crate::GuiQuery, mut done: ResMut<Completed>) {
    assert!(gui.tween(event.entity, event.property).is_none());
    done.0.push((
        event.entity,
        event.property,
        gui.transform(event.entity).unwrap().position(),
    ));
}
fn fixture() -> (App, Entity, Entity) {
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
        .spawn(FairyGuiRoot::from_type(ObjectType::Image).with_position(Vec2::new(100., 50.)))
        .id();
    app.update();
    let view = app.world().get::<GuiRootView>(owner).unwrap().0;
    app.world_mut().entity_mut(view).observe(completed);
    (app, owner, view)
}
fn advance(app: &mut App, seconds: f32) {
    app.world_mut()
        .non_send_mut::<crate::GuiRuntime>()
        .store_mut()
        .advance_tweens(seconds);
    app.update();
}
fn position(app: &App, view: Entity) -> Vec2 {
    app.world()
        .get::<crate::GuiTransform>(view)
        .unwrap()
        .position()
}
fn shake(app: &mut App, entity: Entity, options: GuiTweenOptions) {
    assert!(
        app.world_mut()
            .gui_mut(entity)
            .unwrap()
            .tween_with_options(GuiTweenTarget::Shake { amplitude: 16. }, options)
    );
}
fn assert_radius(app: &App, view: Entity, radius: f32) {
    let offset = (position(app, view) - Vec2::new(100., 50.)).abs();
    assert!(
        (offset - Vec2::splat(radius)).length() < 0.0001,
        "offset={offset:?}"
    );
}

#[test]
fn shake_delay_pause_seek_speed_and_finish_publish_final_geometry_once() {
    let (mut app, owner, view) = fixture();
    shake(
        &mut app,
        owner,
        GuiTweenOptions {
            duration: 1.,
            delay: 0.5,
            snapping: true,
            ..default()
        },
    );
    advance(&mut app, 0.25);
    assert_radius(&app, view, 0.);
    advance(&mut app, 0.5);
    assert_radius(&app, view, 9.);
    let held = position(&app, view);
    app.world_mut()
        .gui_mut(view)
        .unwrap()
        .tween_mut(GuiTweenProperty::Xy)
        .unwrap()
        .set_paused(true);
    advance(&mut app, 3.);
    assert_eq!(position(&app, view), held);
    app.world_mut()
        .gui_mut(owner)
        .unwrap()
        .tween_mut(GuiTweenProperty::Xy)
        .unwrap()
        .seek(0.875);
    app.update();
    assert_radius(&app, view, 6.25);
    {
        let mut object = app.world_mut().gui_mut(owner).unwrap();
        let mut tween = object.tween_mut(GuiTweenProperty::Xy).unwrap();
        assert!(tween.set_time_scale(2.));
        assert!(tween.set_paused(false));
    }
    advance(&mut app, 0.0625);
    assert_radius(&app, view, 4.);
    app.world_mut()
        .gui_mut(view)
        .unwrap()
        .tween_mut(GuiTweenProperty::Xy)
        .unwrap()
        .finish();
    app.update();
    assert_radius(&app, view, 0.);
    assert!(app.world().get::<GuiTweens>(view).is_none());
    assert_eq!(
        app.world().resource::<Completed>().0,
        vec![(view, GuiTweenProperty::Xy, Vec2::new(100., 50.))]
    );
    advance(&mut app, 10.);
    assert_eq!(app.world().resource::<Completed>().0.len(), 1);
}

#[test]
fn shake_shares_xy_replacement_but_runs_alongside_color_and_rejects_invalid_amplitude() {
    let (mut app, owner, view) = fixture();
    shake(
        &mut app,
        owner,
        GuiTweenOptions {
            duration: 1.,
            ease: 0,
            ..default()
        },
    );
    for amplitude in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert!(!app.world_mut().gui_mut(view).unwrap().tween_with_options(
            GuiTweenTarget::Shake { amplitude },
            GuiTweenOptions::default()
        ));
    }
    app.world_mut()
        .gui_mut(owner)
        .unwrap()
        .tween(GuiTweenTarget::Color(Color::BLACK), 1., 0);
    advance(&mut app, 0.5);
    assert_radius(&app, view, 8.);
    assert_eq!(
        app.world().get::<GuiColor>(view).unwrap().0.to_srgba().red,
        127. / 255.
    );
    let held = position(&app, view);
    let target = Vec2::new(200., 160.);
    app.world_mut()
        .gui_mut(view)
        .unwrap()
        .tween(GuiTweenTarget::Position(target), 1., 0);
    advance(&mut app, 0.5);
    assert!((position(&app, view) - held.lerp(target, 0.5)).length() < 0.0001);
    advance(&mut app, 0.5);
    assert_eq!(position(&app, view), target);
    assert_eq!(app.world().resource::<Completed>().0.len(), 2);
    shake(
        &mut app,
        owner,
        GuiTweenOptions {
            duration: 1.,
            ..default()
        },
    );
    app.world_mut().gui_mut(view).unwrap().tween(
        GuiTweenTarget::Path(GPath::new(&[
            PathPoint::straight(0., 0.),
            PathPoint::straight(20., 40.),
        ])),
        1.,
        0,
    );
    advance(&mut app, 1.);
    assert_eq!(position(&app, view), Vec2::new(20., 40.));
    assert_eq!(app.world().resource::<Completed>().0.len(), 3);
}

#[test]
fn shake_stop_keeps_offset_zero_duration_finishes_and_disposal_suppresses_completion() {
    let (mut app, owner, view) = fixture();
    shake(
        &mut app,
        owner,
        GuiTweenOptions {
            duration: 1.,
            ..default()
        },
    );
    advance(&mut app, 0.5);
    let held = position(&app, view);
    app.world_mut()
        .gui_mut(view)
        .unwrap()
        .stop_tween(GuiTweenProperty::Xy);
    advance(&mut app, 1.);
    assert_eq!(position(&app, view), held);
    assert!(app.world().resource::<Completed>().0.is_empty());
    shake(&mut app, owner, GuiTweenOptions::default());
    app.update();
    assert_eq!(position(&app, view), held);
    assert_eq!(app.world().resource::<Completed>().0.len(), 1);
    shake(&mut app, owner, GuiTweenOptions::default());
    shake(
        &mut app,
        view,
        GuiTweenOptions {
            duration: 0.25,
            ..default()
        },
    );
    app.world_mut().entity_mut(owner).despawn();
    advance(&mut app, 1.);
    assert!(app.world().get_entity(view).is_err());
    assert_eq!(app.world().resource::<Completed>().0.len(), 1);
}

#[test]
fn negative_amplitude_and_yoyo_repetitions_match_native_envelope() {
    let (mut app, owner, view) = fixture();
    assert!(app.world_mut().gui_mut(owner).unwrap().tween_with_options(
        GuiTweenTarget::Shake { amplitude: -16. },
        GuiTweenOptions {
            duration: 1.,
            repeat: 1,
            yoyo: true,
            ..default()
        }
    ));
    advance(&mut app, 1.25);
    assert_radius(&app, view, 1.);
    assert!(app.world().resource::<Completed>().0.is_empty());
    advance(&mut app, 0.5);
    assert_radius(&app, view, 9.);
    advance(&mut app, 0.25);
    assert_radius(&app, view, 0.);
    assert_eq!(app.world().resource::<Completed>().0.len(), 1);
}

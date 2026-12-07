use super::*;
use crate::core::{
    package::ObjectType,
    transition::{GPath, PathPoint},
};
use crate::{FairyGuiPlugin, FairyGuiRoot, GuiRootView, GuiWorldExt};
#[derive(Resource, Default)]
struct Done(Vec<(GuiTweenProperty, bool, Vec2)>);
fn done(event: On<GuiTweenComplete>, gui: crate::GuiQuery, mut events: ResMut<Done>) {
    assert!(gui.tween(event.entity, event.property).is_none());
    events.0.push((
        event.property,
        event.all_completed,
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
    .init_resource::<Done>()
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
    app.world_mut().entity_mut(view).observe(done);
    (app, owner, view)
}
fn advance(app: &mut App, dt: f32) {
    app.world_mut()
        .non_send_mut::<crate::GuiRuntime>()
        .store_mut()
        .advance_tweens(dt);
    app.update();
}
fn position(app: &App, view: Entity) -> Vec2 {
    app.world()
        .get::<crate::GuiTransform>(view)
        .unwrap()
        .position()
}
#[test]
fn delayed_breakpoint_projects_final_position_and_reports_truncated_completion_once() {
    let (mut app, owner, view) = fixture();
    assert!(app.world_mut().gui_mut(owner).unwrap().tween_with_options(
        GuiTweenTarget::Position(Vec2::new(100., 200.)),
        GuiTweenOptions {
            duration: 2.,
            delay: 0.5,
            ease: 0,
            breakpoint: Some(0.5),
            ..default()
        }
    ));
    advance(&mut app, 0.75);
    assert_eq!(position(&app, view), Vec2::new(12.5, 25.));
    let state = app
        .world()
        .get::<GuiTweens>(view)
        .unwrap()
        .get(GuiTweenProperty::Xy)
        .unwrap();
    assert_eq!(state.breakpoint(), Some(0.5));
    assert!(!state.is_completed());
    assert!(!state.all_completed());
    advance(&mut app, 1.);
    assert_eq!(position(&app, view), Vec2::new(25., 50.));
    assert_eq!(
        app.world().resource::<Done>().0,
        [(GuiTweenProperty::Xy, false, Vec2::new(25., 50.))]
    );
    advance(&mut app, 1.);
    assert_eq!(app.world().resource::<Done>().0.len(), 1);
}
#[test]
fn live_breakpoint_edit_paused_seek_clear_and_finish_follow_native_order() {
    let (mut app, owner, view) = fixture();
    app.world_mut().gui_mut(owner).unwrap().tween_with_options(
        GuiTweenTarget::Position(Vec2::splat(100.)),
        GuiTweenOptions {
            duration: 1.,
            repeat: 1,
            yoyo: true,
            ease: 0,
            ..default()
        },
    );
    {
        let mut object = app.world_mut().gui_mut(view).unwrap();
        let mut tween = object.tween_mut(GuiTweenProperty::Xy).unwrap();
        assert!(tween.set_breakpoint(Some(1.25)));
        tween.set_paused(true);
        tween.seek(5.);
    }
    advance(&mut app, 1.);
    assert_eq!(position(&app, view), Vec2::splat(75.));
    let state = app
        .world()
        .get::<GuiTweens>(view)
        .unwrap()
        .get(GuiTweenProperty::Xy)
        .unwrap();
    assert!(state.is_completed());
    assert!(!state.all_completed());
    assert!(app.world().resource::<Done>().0.is_empty());
    {
        let mut object = app.world_mut().gui_mut(owner).unwrap();
        let mut tween = object.tween_mut(GuiTweenProperty::Xy).unwrap();
        for invalid in [-1., f32::INFINITY, f32::NAN] {
            assert!(!tween.set_breakpoint(Some(invalid)));
        }
        assert_eq!(tween.state().unwrap().breakpoint(), Some(1.25));
        assert!(tween.set_breakpoint(None));
        tween.seek(1.);
        assert!(!tween.state().unwrap().is_completed());
        assert!(tween.finish());
    }
    app.update();
    assert_eq!(position(&app, view), Vec2::ZERO);
    assert_eq!(
        app.world().resource::<Done>().0,
        [(GuiTweenProperty::Xy, true, Vec2::ZERO)]
    );
}
#[test]
fn invalid_options_and_replacement_preserve_one_completion_for_the_live_tween() {
    let (mut app, owner, view) = fixture();
    let options = GuiTweenOptions {
        duration: 2.,
        breakpoint: Some(0.5),
        ease: 0,
        ..default()
    };
    app.world_mut()
        .gui_mut(owner)
        .unwrap()
        .tween_with_options(GuiTweenTarget::Position(Vec2::splat(100.)), options);
    for invalid in [-1., f32::NAN, f32::INFINITY] {
        assert!(!app.world_mut().gui_mut(owner).unwrap().tween_with_options(
            GuiTweenTarget::Position(Vec2::splat(999.)),
            GuiTweenOptions {
                breakpoint: Some(invalid),
                ..options
            }
        ));
    }
    advance(&mut app, 0.25);
    assert_eq!(position(&app, view), Vec2::splat(12.5));
    app.world_mut()
        .gui_mut(view)
        .unwrap()
        .tween_mut(GuiTweenProperty::Xy)
        .unwrap()
        .finish();
    // Replacing a finished but not dispatched tween cancels its queued event.
    app.world_mut().gui_mut(owner).unwrap().tween_with_options(
        GuiTweenTarget::Path(GPath::new(&[
            PathPoint::straight(10., 20.),
            PathPoint::straight(110., 220.),
        ])),
        GuiTweenOptions {
            duration: 1.,
            breakpoint: Some(0.25),
            ease: 0,
            ..default()
        },
    );
    advance(&mut app, 1.);
    assert_eq!(position(&app, view), Vec2::new(35., 70.));
    assert_eq!(
        app.world().resource::<Done>().0,
        [(GuiTweenProperty::Xy, false, Vec2::new(35., 70.))]
    );
}
#[test]
fn natural_end_overrides_late_breakpoint_but_infinite_finish_is_not_all_completed() {
    let (mut app, owner, view) = fixture();
    app.world_mut().gui_mut(owner).unwrap().tween_with_options(
        GuiTweenTarget::Position(Vec2::splat(100.)),
        GuiTweenOptions {
            duration: 1.,
            breakpoint: Some(2.),
            ease: 0,
            ..default()
        },
    );
    advance(&mut app, 3.);
    assert!(app.world().resource::<Done>().0[0].1);
    app.world_mut().gui_mut(owner).unwrap().tween_with_options(
        GuiTweenTarget::Position(Vec2::splat(200.)),
        GuiTweenOptions {
            duration: 1.,
            repeat: -1,
            ease: 0,
            ..default()
        },
    );
    app.world_mut()
        .gui_mut(view)
        .unwrap()
        .tween_mut(GuiTweenProperty::Xy)
        .unwrap()
        .finish();
    app.update();
    assert!(!app.world().resource::<Done>().0[1].1);
    assert_eq!(position(&app, view), Vec2::splat(100.));
    // Pending truncated completion is also removed on disposal.
    app.world_mut().gui_mut(owner).unwrap().tween_with_options(
        GuiTweenTarget::Position(Vec2::ZERO),
        GuiTweenOptions {
            duration: 1.,
            breakpoint: Some(0.),
            ..default()
        },
    );
    app.world_mut()
        .gui_mut(view)
        .unwrap()
        .tween_mut(GuiTweenProperty::Xy)
        .unwrap()
        .finish();
    app.world_mut().entity_mut(owner).despawn();
    app.update();
    assert!(app.world().get_entity(view).is_err());
    assert_eq!(app.world().resource::<Done>().0.len(), 2);
}

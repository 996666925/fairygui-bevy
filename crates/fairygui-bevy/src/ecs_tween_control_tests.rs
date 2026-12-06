use super::*;
use crate::core::package::ObjectType;
use crate::{FairyGuiPlugin, FairyGuiRoot, GuiQuery, GuiRootView, GuiWorldExt};
use bevy::ecs::system::SystemState;
#[derive(Resource, Default)]
struct Events(Vec<(Entity, GuiTweenProperty, bool)>);
fn complete(event: On<GuiTweenComplete>, gui: GuiQuery, mut events: ResMut<Events>) {
    events.0.push((
        event.entity,
        event.property,
        gui.tween(event.entity, event.property).is_none(),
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
    .init_resource::<Events>()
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
    app.world_mut().entity_mut(view).observe(complete);
    app.world_mut().gui_mut(owner).unwrap().tween_with_options(
        GuiTweenTarget::Rotation(100.),
        GuiTweenOptions {
            duration: 1.,
            delay: 0.5,
            ease: 0,
            ..default()
        },
    );
    app.update();
    (app, owner, view)
}
fn query(app: &mut App, owner: Entity) -> GuiTweenState {
    let mut state = SystemState::<GuiQuery>::new(app.world_mut());
    *state
        .get(app.world())
        .unwrap()
        .tween(owner, GuiTweenProperty::Rotation)
        .unwrap()
}
fn edit<R>(app: &mut App, owner: Entity, action: impl FnOnce(&mut GuiTweenMut) -> R) -> R {
    let mut state = SystemState::<crate::GuiMut>::new(app.world_mut());
    let result = action(
        &mut state
            .get_mut(app.world_mut())
            .unwrap()
            .tween_mut(owner, GuiTweenProperty::Rotation)
            .unwrap(),
    );
    state.apply(app.world_mut());
    result
}
fn advance(app: &mut App, dt: f32) {
    app.world_mut()
        .non_send_mut::<crate::GuiRuntime>()
        .store_mut()
        .advance_tweens(dt);
    app.update();
}
#[test]
fn owner_and_view_control_the_same_live_tween_and_idle_snapshots_do_not_change() {
    let (mut app, owner, view) = fixture();
    assert_eq!(query(&mut app, owner), query(&mut app, view));
    let initial = query(&mut app, owner);
    assert_eq!(initial.duration(), 1.);
    assert_eq!(initial.delay(), 0.5);
    assert_eq!(initial.elapsed(), 0.);
    app.world_mut().clear_trackers();
    app.update();
    assert!(
        !app.world()
            .entity(view)
            .get_ref::<GuiTweens>()
            .unwrap()
            .is_changed()
    );
    edit(&mut app, owner, |tween| {
        assert!(tween.seek(0.75));
        assert!(tween.set_paused(true));
    });
    advance(&mut app, 0.5);
    assert_eq!(query(&mut app, view).elapsed(), 0.75);
    assert_eq!(query(&mut app, view).value().x, 25.);
    assert!(query(&mut app, view).is_paused());
    edit(&mut app, view, |tween| {
        assert!(tween.set_paused(false));
        assert!(tween.set_time_scale(2.));
    });
    advance(&mut app, 0.125);
    assert_eq!(query(&mut app, view).value().x, 50.);
    assert_eq!(query(&mut app, view).time_scale(), 2.);
    edit(&mut app, owner, |tween| {
        assert!(tween.finish());
        assert!(tween.state().is_none());
        assert!(!tween.finish());
    });
    app.update();
    assert!(app.world().get::<GuiTweens>(view).is_none());
    assert_eq!(
        app.world().resource::<Events>().0,
        [(view, GuiTweenProperty::Rotation, true)]
    );
}
#[test]
fn replacements_pending_completions_stop_and_stale_owners_are_isolated() {
    let (mut app, owner, view) = fixture();
    edit(&mut app, owner, |tween| {
        tween.finish();
    });
    app.world_mut().gui_mut(view).unwrap().tween_with_options(
        GuiTweenTarget::Rotation(200.),
        GuiTweenOptions {
            duration: 2.,
            ease: 0,
            ..default()
        },
    );
    app.update();
    assert!(app.world().resource::<Events>().0.is_empty());
    assert_eq!(query(&mut app, owner).duration(), 2.);
    edit(&mut app, owner, |tween| tween.stop());
    app.update();
    assert!(app.world().get::<GuiTweens>(view).is_none());
    assert!(app.world().resource::<Events>().0.is_empty());
    app.world_mut()
        .gui_mut(owner)
        .unwrap()
        .tween(GuiTweenTarget::Rotation(300.), 1., 0);
    // Removing a root configuration invalidates its alias immediately, before Sync.
    app.world_mut().entity_mut(owner).remove::<FairyGuiRoot>();
    let mut state = SystemState::<crate::GuiMut>::new(app.world_mut());
    assert!(
        state
            .get_mut(app.world_mut())
            .unwrap()
            .tween_mut(owner, GuiTweenProperty::Rotation)
            .is_none()
    );
    app.update();
    assert!(app.world().get_entity(view).is_err());
    assert!(app.world().resource::<Events>().0.is_empty());
}

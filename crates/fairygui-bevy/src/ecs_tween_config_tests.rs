use super::*;
use crate::core::package::ObjectType;
use crate::{FairyGuiPlugin, FairyGuiRoot, GuiQuery, GuiRootView, GuiWorldExt};
use bevy::ecs::system::SystemState;

const PROPERTY: GuiTweenProperty = GuiTweenProperty::Rotation;
#[derive(Resource, Default)]
struct Completions(Vec<GuiTweenComplete>);
fn completed(event: On<GuiTweenComplete>, gui: GuiQuery, mut events: ResMut<Completions>) {
    assert!(gui.tween(event.entity, event.property).is_none());
    events.0.push(*event);
}
fn fixture() -> (App, Entity, Entity) {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        bevy::asset::AssetPlugin::default(),
        FairyGuiPlugin,
    ))
    .init_resource::<ButtonInput<MouseButton>>()
    .init_resource::<Completions>()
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
    app.world_mut().entity_mut(view).observe(completed);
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
fn edit(app: &mut App, entity: Entity, action: impl FnOnce(&mut GuiTweenMut)) {
    let mut state = SystemState::<crate::GuiMut>::new(app.world_mut());
    action(
        &mut state
            .get_mut(app.world_mut())
            .unwrap()
            .tween_mut(entity, PROPERTY)
            .unwrap(),
    );
    state.apply(app.world_mut());
}
fn snapshot(app: &App, view: Entity) -> GuiTweenState {
    *app.world()
        .get::<GuiTweens>(view)
        .unwrap()
        .get(PROPERTY)
        .unwrap()
}
#[test]
fn owner_and_view_edit_configuration_without_replacing_the_live_tween() {
    let (mut app, owner, view) = fixture();
    edit(&mut app, owner, |tween| {
        tween.set_paused(true);
        tween.seek(0.75);
        assert_eq!(tween.state().unwrap().value().x, 25.);
        assert!(tween.set_duration(2.));
        assert!(tween.set_delay(0.25));
        assert!(tween.set_ease(5));
        assert!(tween.set_ease_overshoot_or_amplitude(2.));
        assert!(tween.set_ease_period(0.4));
        assert!(tween.set_repeat(1, true));
        assert!(tween.set_snapping(true));
        assert_eq!(tween.state().unwrap().elapsed(), 0.75);
        assert_eq!(tween.state().unwrap().value().x, 25.);
    });
    app.update();
    let projected = snapshot(&app, view);
    assert_eq!(projected.duration(), 2.);
    assert_eq!(projected.delay(), 0.25);
    assert_eq!(projected.ease_type(), 5);
    assert_eq!(projected.ease_overshoot_or_amplitude(), 2.);
    assert_eq!(projected.ease_period(), 0.4);
    assert_eq!(projected.repeat(), 1);
    assert!(projected.yoyo() && projected.snapping() && projected.is_paused());
    edit(&mut app, view, |tween| {
        tween.seek(0.75);
    });
    app.update();
    assert_eq!(snapshot(&app, view).value().x, 44.);
    edit(&mut app, owner, |tween| {
        tween.finish();
    });
    app.update();
    assert!(app.world().get::<GuiTweens>(view).is_none());
    assert_eq!(
        app.world().resource::<Completions>().0,
        [GuiTweenComplete {
            entity: view,
            property: PROPERTY,
            all_completed: true
        }]
    );
    app.update();
    assert_eq!(app.world().resource::<Completions>().0.len(), 1);
}
#[test]
fn rejected_configuration_does_not_dirty_the_ecs_snapshot() {
    let (mut app, owner, view) = fixture();
    let before = snapshot(&app, view);
    app.world_mut().clear_trackers();
    edit(&mut app, owner, |tween| {
        for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert!(!tween.set_duration(value));
            assert!(!tween.set_delay(value));
            assert!(!tween.set_ease_period(value));
            assert!(!tween.set_ease_overshoot_or_amplitude(value));
        }
        assert!(!tween.set_duration(-1.));
        assert!(!tween.set_delay(-1.));
        assert_eq!(tween.state(), Some(before));
    });
    app.update();
    assert_eq!(snapshot(&app, view), before);
    assert!(
        !app.world()
            .entity(view)
            .get_ref::<GuiTweens>()
            .unwrap()
            .is_changed()
    );
}
#[test]
fn configuration_preserves_pending_completion_and_replacement_cancels_it() {
    let (mut app, owner, view) = fixture();
    edit(&mut app, owner, |tween| {
        tween.set_paused(true);
        tween.seek(1.5);
        tween.set_duration(5.);
        tween.set_repeat(-1, true);
        assert!(tween.state().unwrap().all_completed());
        tween.set_paused(false);
    });
    app.world_mut()
        .non_send_mut::<crate::GuiRuntime>()
        .store_mut()
        .advance_tweens(0.1);
    app.world_mut()
        .gui_mut(owner)
        .unwrap()
        .tween(GuiTweenTarget::Rotation(200.), 1., 0);
    app.update();
    assert!(app.world().resource::<Completions>().0.is_empty());
    assert_eq!(snapshot(&app, view).value().x, 100.);
    edit(&mut app, owner, |tween| {
        tween.set_repeat(1, true);
        tween.finish();
    });
    app.update();
    assert_eq!(app.world().resource::<Completions>().0.len(), 1);
    assert_eq!(app.world().resource::<Completions>().0[0].entity, view);
}
#[test]
fn live_delay_can_postpone_an_unstarted_tween_without_replacing_it() {
    let (mut app, owner, view) = fixture();
    edit(&mut app, owner, |tween| {
        tween.seek(0.25);
        tween.set_delay(2.);
    });
    app.world_mut()
        .non_send_mut::<crate::GuiRuntime>()
        .store_mut()
        .advance_tweens(0.5);
    app.update();
    assert_eq!(snapshot(&app, view).elapsed(), 0.75);
    assert_eq!(snapshot(&app, view).value().x, 0.);
    edit(&mut app, view, |tween| {
        tween.set_delay(0.);
    });
    app.world_mut()
        .non_send_mut::<crate::GuiRuntime>()
        .store_mut()
        .advance_tweens(0.125);
    app.update();
    assert_eq!(snapshot(&app, view).value().x, 87.5);
}

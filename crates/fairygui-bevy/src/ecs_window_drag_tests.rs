use super::*;
use crate::{
    GuiDragEnd, GuiDragMove, GuiDragStart, GuiEventType, GuiObjectDrag, GuiObjectDragState,
};
use fairygui_core::object::EventKind;

#[derive(Resource, Default)]
struct Seen(Vec<(Entity, EventKind, Option<u64>)>);
fn observe<E: GuiEventType>(event: On<E>, mut seen: ResMut<Seen>) {
    if !event.event.bubbling {
        seen.0
            .push((event.entity, event.event.kind.clone(), event.event.touch_id));
    }
}
fn setup() -> (App, Entity, Entity, Entity, Entity) {
    let (mut app, window, owner, other, _) = scene();
    let state = app.world().get::<GuiWindowState>(owner).unwrap();
    let view = state.view();
    let area = state.drag_area().unwrap();
    app.init_resource::<Seen>();
    for entity in [view, area] {
        app.world_mut()
            .entity_mut(entity)
            .observe(observe::<GuiDragStart>)
            .observe(observe::<GuiDragMove>)
            .observe(observe::<GuiDragEnd>);
    }
    app.update();
    (app, window, owner, other, area)
}
fn position(app: &App, owner: Entity) -> Vec2 {
    let view = app.world().get::<GuiWindowState>(owner).unwrap().view();
    app.world().get::<GuiTransform>(view).unwrap().position
}
fn move_pointer(app: &mut App, window: Entity, touch: bool, pos: Vec2) {
    if touch {
        app.world_mut().write_message(TouchInput {
            window,
            id: 41,
            phase: TouchPhase::Moved,
            position: pos,
            force: None,
        });
    } else {
        app.world_mut()
            .get_mut::<Window>(window)
            .unwrap()
            .set_cursor_position(Some(pos));
    }
    app.update();
}
fn release(app: &mut App, window: Entity, touch: bool) {
    if touch {
        app.world_mut().write_message(TouchInput {
            window,
            id: 41,
            phase: TouchPhase::Ended,
            position: Vec2::new(55.4, 66.6),
            force: None,
        });
    } else {
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .release(MouseButton::Left);
    }
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .clear();
}
#[test]
fn title_drag_hands_off_at_threshold_and_publishes_window_events_for_mouse_and_touch() {
    for touch in [false, true] {
        let (mut app, window, owner, _, area) = setup();
        let view = app.world().get::<GuiWindowState>(owner).unwrap().view();
        let origin = position(&app, owner);
        press(&mut app, window, area, touch, false);
        move_pointer(&mut app, window, touch, Vec2::splat(12.));
        assert_eq!(position(&app, owner), origin);
        assert!(app.world().resource::<Seen>().0.is_empty());
        move_pointer(&mut app, window, touch, Vec2::splat(40.));
        assert_eq!(position(&app, owner), origin);
        let id = touch.then_some(41);
        assert_eq!(
            app.world().resource::<Seen>().0,
            [(area, EventKind::DragStart, id)]
        );
        assert!(
            app.world()
                .get::<GuiWindowState>(owner)
                .unwrap()
                .is_dragging()
        );
        assert!(
            app.world()
                .get::<GuiObjectDragState>(owner)
                .unwrap()
                .is_dragging()
        );
        assert_eq!(
            app.world()
                .get::<GuiObjectDragState>(owner)
                .unwrap()
                .touch_id(),
            id
        );
        assert_eq!(
            app.world().get::<GuiObjectDragState>(owner),
            app.world().get::<GuiObjectDragState>(view)
        );
        move_pointer(&mut app, window, touch, Vec2::new(55.4, 66.6));
        assert_eq!(position(&app, owner), origin + Vec2::new(15., 27.));
        let count = app.world().resource::<Seen>().0.len();
        app.update();
        assert_eq!(app.world().resource::<Seen>().0.len(), count);
        release(&mut app, window, touch);
        assert!(
            !app.world()
                .get::<GuiWindowState>(owner)
                .unwrap()
                .is_dragging()
        );
        assert!(app.world().get::<GuiObjectDragState>(owner).is_none());
        assert_eq!(
            app.world().resource::<Seen>().0.last(),
            Some(&(view, EventKind::DragEnd, id))
        );
        app.update();
        assert_eq!(app.world().resource::<Seen>().0.len(), count + 1);
    }
}
#[test]
fn explicit_stop_cancels_window_gesture_without_end_or_restart() {
    let (mut app, window, owner, _, area) = setup();
    press(&mut app, window, area, false, false);
    move_pointer(&mut app, window, false, Vec2::splat(40.));
    let before = position(&app, owner);
    assert!(
        app.world_mut()
            .run_system_once(move |mut drag: GuiObjectDrag| drag.stop(owner))
            .unwrap()
    );
    assert!(
        !app.world()
            .non_send::<GuiRuntime>()
            .window(
                app.world()
                    .non_send::<GuiRuntime>()
                    .window_index(object(&app, owner))
                    .unwrap()
            )
            .unwrap()
            .is_dragging()
    );
    move_pointer(&mut app, window, false, Vec2::splat(60.));
    release(&mut app, window, false);
    assert_eq!(position(&app, owner), before);
    assert!(
        !app.world()
            .get::<GuiWindowState>(owner)
            .unwrap()
            .is_dragging()
    );
    assert_eq!(app.world().resource::<Seen>().0.len(), 1);
}
#[test]
fn disabling_or_hiding_a_window_ends_active_title_drag_once() {
    for hide in [false, true] {
        let (mut app, window, owner, _, area) = setup();
        press(&mut app, window, area, false, false);
        move_pointer(&mut app, window, false, Vec2::splat(40.));
        if hide {
            app.world_mut()
                .get_mut::<FairyGuiWindow>(owner)
                .unwrap()
                .visible = false;
        } else {
            app.world_mut()
                .get_mut::<FairyGuiWindow>(owner)
                .unwrap()
                .draggable = false;
        }
        app.update();
        move_pointer(&mut app, window, false, Vec2::splat(60.));
        release(&mut app, window, false);
        assert!(
            !app.world()
                .get::<GuiWindowState>(owner)
                .unwrap()
                .is_dragging()
        );
        assert_eq!(
            app.world()
                .resource::<Seen>()
                .0
                .iter()
                .filter(|(_, kind, _)| *kind == EventKind::DragEnd)
                .count(),
            1
        );
    }
}
#[test]
fn explicit_window_drag_updates_both_state_views_and_replaces_title_drag() {
    let (mut app, window, owner, _, area) = setup();
    press(&mut app, window, area, false, false);
    move_pointer(&mut app, window, false, Vec2::splat(40.));
    assert!(
        app.world_mut()
            .run_system_once(move |mut drag: GuiObjectDrag| drag.start(owner, None))
            .unwrap()
    );
    app.update();
    assert!(
        app.world()
            .get::<GuiWindowState>(owner)
            .unwrap()
            .is_dragging()
    );
    assert!(
        app.world()
            .get::<GuiObjectDragState>(owner)
            .unwrap()
            .is_dragging()
    );
    let origin = position(&app, owner);
    move_pointer(&mut app, window, false, Vec2::splat(50.));
    assert_eq!(position(&app, owner), origin + Vec2::splat(10.));
    release(&mut app, window, false);
    assert!(
        !app.world()
            .get::<GuiWindowState>(owner)
            .unwrap()
            .is_dragging()
    );
    assert_eq!(
        app.world()
            .resource::<Seen>()
            .0
            .iter()
            .filter(|(_, kind, _)| *kind == EventKind::DragEnd)
            .count(),
        2
    );
}

#[test]
fn window_drag_uses_current_parent_transform_after_threshold() {
    let (mut app, window, owner, _, area) = setup();
    press(&mut app, window, area, false, false);
    move_pointer(&mut app, window, false, Vec2::splat(40.));
    let id = object(&app, owner);
    let before = app
        .world()
        .non_send::<GuiRuntime>()
        .store()
        .local_to_global(id, fairygui_core::Point::ZERO)
        .unwrap();
    {
        let mut runtime = app.world_mut().non_send_mut::<GuiRuntime>();
        let parent = runtime.store().object(id).unwrap().parent().unwrap();
        runtime.store_mut().set_scale(parent, 2., 3.);
    }
    move_pointer(&mut app, window, false, Vec2::splat(60.));
    let after = app
        .world()
        .non_send::<GuiRuntime>()
        .store()
        .local_to_global(id, fairygui_core::Point::ZERO)
        .unwrap();
    assert!((after.x - before.x - 20.).abs() <= 1.);
    assert!((after.y - before.y - 20.).abs() <= 1.5);
    assert!(
        app.world()
            .get::<GuiWindowState>(owner)
            .unwrap()
            .is_dragging()
    );
}

#[test]
fn stopping_a_pending_title_drag_never_starts_or_emits_drag_events() {
    let (mut app, window, owner, _, area) = setup();
    let before = position(&app, owner);
    press(&mut app, window, area, false, false);
    assert!(
        app.world_mut()
            .run_system_once(move |mut drag: GuiObjectDrag| drag.stop(owner))
            .unwrap()
    );
    move_pointer(&mut app, window, false, Vec2::splat(60.));
    release(&mut app, window, false);
    assert_eq!(position(&app, owner), before);
    assert!(app.world().resource::<Seen>().0.is_empty());
    assert!(
        !app.world()
            .get::<GuiWindowState>(owner)
            .unwrap()
            .is_dragging()
    );
}

#[test]
fn drag_start_observer_can_cancel_window_before_any_drag_move() {
    for touch in [false, true] {
        let (mut app, window, owner, _, area) = setup();
        app.world_mut().entity_mut(area).observe(
            move |_: On<GuiDragStart>, mut drag: GuiObjectDrag| {
                assert!(drag.stop(owner));
            },
        );
        let before = position(&app, owner);
        press(&mut app, window, area, touch, false);
        move_pointer(&mut app, window, touch, Vec2::splat(40.));
        move_pointer(&mut app, window, touch, Vec2::splat(60.));
        release(&mut app, window, touch);
        assert_eq!(position(&app, owner), before);
        assert_eq!(
            app.world().resource::<Seen>().0,
            [(area, EventKind::DragStart, touch.then_some(41))]
        );
        assert!(
            !app.world()
                .get::<GuiWindowState>(owner)
                .unwrap()
                .is_dragging()
        );
        assert!(app.world().get::<GuiObjectDragState>(owner).is_none());
    }
}

#[test]
fn window_component_position_edit_updates_the_active_title_drag_origin() {
    for touch in [false, true] {
        let (mut app, window, owner, _, area) = setup();
        press(&mut app, window, area, touch, false);
        move_pointer(&mut app, window, touch, Vec2::splat(40.));
        move_pointer(&mut app, window, touch, Vec2::splat(50.));
        let edited = position(&app, owner) + Vec2::new(100., 200.);
        let view = app.world().get::<GuiWindowState>(owner).unwrap().view();
        app.world_mut()
            .get_mut::<GuiTransform>(view)
            .unwrap()
            .position = edited;
        app.update();
        assert_eq!(position(&app, owner), edited);
        move_pointer(&mut app, window, touch, Vec2::splat(60.));
        assert_eq!(position(&app, owner), edited + Vec2::splat(20.));
        move_pointer(&mut app, window, touch, Vec2::splat(70.));
        assert_eq!(position(&app, owner), edited + Vec2::splat(30.));
        assert!(
            app.world()
                .get::<GuiWindowState>(owner)
                .unwrap()
                .is_dragging()
        );
        release(&mut app, window, touch);
    }
}

#[test]
fn entity_drag_area_replacement_and_clear_cancel_captured_mouse_and_touch_gestures() {
    for touch in [false, true] {
        let (mut app, host, owner, _, old_area) = setup();
        let (new_owner, new_area) = super::parts::part(&mut app, Some(owner), ObjectType::Graph);
        press(&mut app, host, old_area, touch, false);
        move_pointer(&mut app, host, touch, Vec2::splat(40.));
        assert!(
            app.world()
                .get::<GuiWindowState>(owner)
                .unwrap()
                .is_dragging()
        );
        let before = position(&app, owner);
        assert!(
            app.world_mut()
                .gui_set_window_drag_area(owner, Some(new_owner))
        );
        move_pointer(&mut app, host, touch, Vec2::splat(60.));
        assert_eq!(position(&app, owner), before);
        assert!(
            !app.world()
                .get::<GuiWindowState>(owner)
                .unwrap()
                .is_dragging()
        );
        release(&mut app, host, touch);
        press(&mut app, host, new_area, touch, false);
        move_pointer(&mut app, host, touch, Vec2::splat(90.));
        assert!(
            app.world()
                .get::<GuiWindowState>(owner)
                .unwrap()
                .is_dragging()
        );
        assert!(app.world_mut().gui_set_window_drag_area(owner, None));
        move_pointer(&mut app, host, touch, Vec2::splat(120.));
        assert_eq!(position(&app, owner), before);
        assert!(
            !app.world()
                .get::<GuiWindowState>(owner)
                .unwrap()
                .is_dragging()
        );
        release(&mut app, host, touch);
    }
}

use super::*;

#[path = "ecs_drag_position_tests.rs"]
mod position;
use crate::{GuiInputState, GuiObjectDrag, GuiPointerId};
use bevy::ecs::system::RunSystemOnce;

fn start(app: &mut App, entity: Entity, touch: Option<u64>) -> bool {
    app.world_mut()
        .run_system_once(move |mut drag: GuiObjectDrag| {
            let started = drag.start(entity, touch);
            if started {
                assert!(drag.is_dragging(entity));
            }
            started
        })
        .unwrap()
}
fn stop(app: &mut App, entity: Entity) -> bool {
    app.world_mut()
        .run_system_once(move |mut drag: GuiObjectDrag| {
            let stopped = drag.stop(entity);
            assert!(!drag.is_dragging(entity));
            stopped
        })
        .unwrap()
}
fn send_touch(app: &mut App, window: Entity, id: u64, phase: TouchPhase, position: Vec2) {
    app.world_mut().write_message(TouchInput {
        window,
        id,
        phase,
        position,
        force: None,
    });
    app.update();
}

#[test]
fn explicit_mouse_needs_no_draggable_or_press_and_stops_without_an_end_event() {
    let (mut app, window, _, control, _) = fixture();
    app.world_mut().entity_mut(control).remove::<GuiDraggable>();
    app.update();
    let origin = at(&app, control);
    assert!(start(&mut app, control, None));
    move_mouse(&mut app, window, Vec2::new(12.4, 13.6));
    assert_eq!(at(&app, control), origin + Vec2::new(2., 4.));
    assert!(
        app.world()
            .get::<GuiObjectDragState>(control)
            .unwrap()
            .is_dragging()
    );
    assert_eq!(
        app.world().resource::<Events>().0,
        [(EventKind::DragMove, None)]
    );
    let state = app.world().resource::<GuiInputState>();
    let capture = state
        .capture(GuiPointerId::Mouse(MouseButton::Left))
        .unwrap();
    assert_eq!(capture.target(), control);
    assert!(capture.is_dragging() && capture.suppresses_click());
    assert!(state.wants_pointer_input());
    let tick = app
        .world()
        .entity(control)
        .get_ref::<GuiObjectDragState>()
        .unwrap()
        .last_changed();
    app.update();
    assert_eq!(
        app.world()
            .entity(control)
            .get_ref::<GuiObjectDragState>()
            .unwrap()
            .last_changed(),
        tick
    );
    assert!(stop(&mut app, control));
    assert!(!stop(&mut app, control));
    move_mouse(&mut app, window, Vec2::splat(60.));
    assert_eq!(at(&app, control), origin + Vec2::new(2., 4.));
    assert_eq!(
        app.world().resource::<Events>().0,
        [(EventKind::DragMove, None)]
    );
    assert!(app.world().get::<GuiObjectDragState>(control).is_none());
}

#[test]
fn explicit_replacement_ends_old_motion_and_failed_start_preserves_current_drag() {
    let (mut app, window, _, control, other) = fixture();
    let origin = at(&app, control);
    assert!(start(&mut app, control, None));
    let missing = app.world_mut().spawn_empty().id();
    assert!(!start(&mut app, missing, None));
    assert!(!start(&mut app, other, Some(999)));
    move_mouse(&mut app, window, Vec2::splat(30.));
    assert_eq!(at(&app, control), origin + Vec2::splat(20.));
    assert!(start(&mut app, other, None));
    let old = at(&app, control);
    let next = at(&app, other);
    move_mouse(&mut app, window, Vec2::splat(40.));
    assert_eq!(at(&app, control), old);
    assert_eq!(at(&app, other), next + Vec2::splat(10.));
    assert_eq!(
        app.world().resource::<Events>().0,
        [(EventKind::DragMove, None), (EventKind::DragEnd, None)]
    );
}

#[test]
fn explicit_takeover_from_automatic_drag_and_release_emit_one_end_without_click() {
    let (mut app, window, _, control, _) = fixture();
    mouse(&mut app, true);
    move_mouse(&mut app, window, Vec2::splat(40.));
    assert!(start(&mut app, control, None));
    app.update(); // Flush the previous automatic session's queued DragEnd.
    assert_eq!(
        app.world().resource::<Events>().0.last(),
        Some(&(EventKind::DragEnd, None))
    );
    app.world_mut().resource_mut::<Events>().0.clear();
    let origin = at(&app, control);
    move_mouse(&mut app, window, Vec2::splat(45.));
    assert_eq!(at(&app, control), origin + Vec2::splat(5.));
    mouse(&mut app, false);
    assert_eq!(
        app.world().resource::<Events>().0,
        [(EventKind::DragMove, None), (EventKind::DragEnd, None)]
    );
    app.update();
    assert_eq!(app.world().resource::<Events>().0.len(), 2);
}

#[test]
fn explicit_finger_can_start_outside_gui_and_ignores_other_fingers_and_mouse() {
    let (mut app, window, _, control, _) = fixture();
    app.world_mut().entity_mut(control).remove::<GuiDraggable>();
    let mut hovered = app.world_mut().query_filtered::<Entity, With<Hovered>>();
    let entities: Vec<_> = hovered.iter(app.world()).collect();
    for entity in entities {
        app.world_mut().entity_mut(entity).insert(Hovered(false));
    }
    send_touch(&mut app, window, 17, TouchPhase::Started, Vec2::splat(100.));
    assert!(
        app.world()
            .resource::<GuiInputState>()
            .captures()
            .is_empty()
    );
    assert!(start(&mut app, control, Some(17)));
    let origin = at(&app, control);
    move_mouse(&mut app, window, Vec2::splat(300.));
    send_touch(&mut app, window, 18, TouchPhase::Started, Vec2::splat(50.));
    send_touch(&mut app, window, 18, TouchPhase::Moved, Vec2::splat(80.));
    assert_eq!(at(&app, control), origin);
    send_touch(
        &mut app,
        window,
        17,
        TouchPhase::Moved,
        Vec2::new(104.4, 106.6),
    );
    assert_eq!(at(&app, control), origin + Vec2::new(4., 7.));
    let state = app.world().get::<GuiObjectDragState>(control).unwrap();
    assert_eq!(state.touch_id(), Some(17));
    assert_eq!(
        app.world().resource::<GuiInputState>().captured_touch(17),
        Some(control)
    );
    send_touch(
        &mut app,
        window,
        17,
        TouchPhase::Canceled,
        Vec2::splat(110.),
    );
    assert_eq!(
        app.world().resource::<Events>().0,
        [
            (EventKind::DragMove, Some(17)),
            (EventKind::DragEnd, Some(17))
        ]
    );
    assert!(!start(&mut app, control, Some(17)));
}

#[test]
fn explicit_drag_uses_live_bounds_and_cancels_on_invalid_bounds_or_focus_loss() {
    let (mut app, window, _, control, _) = fixture();
    app.world_mut().entity_mut(control).insert(GuiDraggable {
        bounds: Some(GuiDragBounds::Stage(fairygui_core::geom::Rect::new(
            250., 260., 200., 180.,
        ))),
    });
    assert!(start(&mut app, control, None));
    move_mouse(&mut app, window, Vec2::splat(20.));
    assert_eq!(at(&app, control), Vec2::new(250., 260.));
    app.world_mut().entity_mut(control).insert(GuiDraggable {
        bounds: Some(GuiDragBounds::Stage(fairygui_core::geom::Rect::new(
            f32::NAN,
            0.,
            100.,
            100.,
        ))),
    });
    app.update();
    assert_eq!(
        app.world().resource::<Events>().0.last(),
        Some(&(EventKind::DragEnd, None))
    );
    assert!(!start(&mut app, control, None));
    app.world_mut().entity_mut(control).remove::<GuiDraggable>();
    assert!(start(&mut app, control, None));
    app.world_mut().get_mut::<Window>(window).unwrap().focused = false;
    app.update();
    assert_eq!(
        app.world()
            .resource::<Events>()
            .0
            .iter()
            .filter(|(kind, _)| *kind == EventKind::DragEnd)
            .count(),
        2
    );
    assert!(
        app.world()
            .resource::<GuiInputState>()
            .captures()
            .is_empty()
    );
}

#[test]
fn mouse_pressed_after_explicit_start_is_owned_and_never_clicks() {
    let (mut app, _, _, control, _) = fixture();
    assert!(start(&mut app, control, None));
    mouse(&mut app, true);
    mouse(&mut app, false);
    assert_eq!(
        app.world().resource::<Events>().0,
        [(EventKind::DragEnd, None)]
    );
}

#[test]
fn stopping_pending_automatic_drag_prevents_threshold_start() {
    let (mut app, window, _, control, _) = fixture();
    let origin = at(&app, control);
    mouse(&mut app, true);
    assert!(stop(&mut app, control));
    move_mouse(&mut app, window, Vec2::splat(100.));
    mouse(&mut app, false);
    assert_eq!(at(&app, control), origin);
    assert!(app.world().resource::<Events>().0.is_empty());
}

#[test]
fn explicit_roots_and_windows_publish_owner_state_and_cancel_stale_templates() {
    for is_window in [false, true] {
        let (mut app, window, page, _, _) = fixture();
        let asset = app.world().get::<FairyGuiRoot>(page).unwrap().asset.clone();
        let owner = if is_window {
            let mut source = crate::FairyGuiWindow::new(asset, "WindowA");
            source.center_on_create = false;
            app.world_mut().spawn(source).id()
        } else {
            app.world_mut()
                .spawn(FairyGuiRoot::new(asset, "Button1"))
                .id()
        };
        app.update();
        let view = app.world().get::<crate::GuiRootView>(owner).unwrap().0;
        let origin = at(&app, view);
        assert!(start(&mut app, owner, None));
        move_mouse(&mut app, window, Vec2::splat(30.));
        assert_eq!(at(&app, view), origin + Vec2::splat(20.));
        assert!(
            app.world()
                .get::<GuiObjectDragState>(owner)
                .unwrap()
                .is_dragging()
        );
        assert_eq!(
            app.world().get::<GuiObjectDragState>(owner),
            app.world().get::<GuiObjectDragState>(view)
        );
        if is_window {
            app.world_mut()
                .get_mut::<crate::FairyGuiWindow>(owner)
                .unwrap()
                .item_name = "WindowB".into();
        } else {
            app.world_mut()
                .get_mut::<FairyGuiRoot>(owner)
                .unwrap()
                .item_name = "Button2".into();
        }
        assert!(!start(&mut app, owner, None));
        app.update();
        assert!(app.world().get::<GuiObjectDragState>(owner).is_none());
        assert!(
            app.world()
                .non_send::<GuiRuntime>()
                .active_object_drags
                .is_empty()
        );
    }
}

#[test]
fn explicit_finger_takeover_detaches_other_pointers_pending_threshold() {
    let (mut app, window, _, control, _) = fixture();
    send_touch(&mut app, window, 71, TouchPhase::Started, Vec2::splat(100.));
    mouse(&mut app, true);
    assert!(start(&mut app, control, Some(71)));
    app.update();
    assert!(
        app.world()
            .get::<GuiObjectDragState>(control)
            .unwrap()
            .is_dragging()
    );
    assert!(app.world().resource::<Events>().0.is_empty());
    let origin = at(&app, control);
    move_mouse(&mut app, window, Vec2::splat(60.));
    assert_eq!(at(&app, control), origin);
    assert!(
        app.world()
            .get::<GuiObjectDragState>(control)
            .unwrap()
            .is_dragging()
    );
    send_touch(&mut app, window, 71, TouchPhase::Moved, Vec2::splat(110.));
    assert_eq!(at(&app, control), origin + Vec2::splat(10.));
    send_touch(&mut app, window, 71, TouchPhase::Ended, Vec2::splat(110.));
    assert_eq!(
        app.world().resource::<Events>().0,
        [
            (EventKind::DragMove, Some(71)),
            (EventKind::DragEnd, Some(71))
        ]
    );
}

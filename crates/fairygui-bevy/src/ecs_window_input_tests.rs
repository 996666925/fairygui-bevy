use super::*;
use crate::{FairyGuiRoot, GuiClick, GuiConfig, GuiMouseDown, GuiOpaque, GuiRootView};
use bevy::{
    input::touch::{TouchInput, TouchPhase},
    picking::{
        backend::HitData,
        hover::{HoverMap, Hovered},
        pointer::PointerId,
    },
    ui::{ComputedStackIndex, RelativeCursorPosition},
    window::PrimaryWindow,
};
use fairygui_core::package::ObjectType;

#[test]
fn global_window_defaults_are_captured_and_explicit_overrides_can_be_reset() {
    let (mut app, asset) = app(false);
    app.world_mut()
        .resource_mut::<GuiConfig>()
        .window
        .bring_to_front_on_click = false;
    let pending = app
        .world_mut()
        .spawn(FairyGuiWindow::new(asset.clone(), "WindowA"))
        .id();
    app.update();
    assert!(app.world().get::<GuiWindowState>(pending).is_none());
    app.world_mut()
        .resource_mut::<GuiConfig>()
        .window
        .bring_to_front_on_click = true;
    load(&mut app, &asset);
    app.update();
    assert!(
        app.world()
            .get::<GuiWindowState>(pending)
            .unwrap()
            .bring_to_front_on_click()
    );
    app.world_mut()
        .resource_mut::<GuiConfig>()
        .window
        .bring_to_front_on_click = false;
    app.world_mut()
        .get_mut::<FairyGuiWindow>(pending)
        .unwrap()
        .draggable = false;
    let next = app
        .world_mut()
        .spawn(FairyGuiWindow::new(asset, "WindowA"))
        .id();
    app.update();
    assert!(
        app.world()
            .get::<GuiWindowState>(pending)
            .unwrap()
            .bring_to_front_on_click()
    );
    assert!(
        !app.world()
            .get::<GuiWindowState>(next)
            .unwrap()
            .bring_to_front_on_click()
    );
    app.world_mut()
        .get_mut::<FairyGuiWindow>(pending)
        .unwrap()
        .bring_to_front_on_click = Some(false);
    app.world_mut()
        .get_mut::<FairyGuiWindow>(next)
        .unwrap()
        .bring_to_front_on_click = Some(true);
    app.update();
    assert!(
        !app.world()
            .get::<GuiWindowState>(pending)
            .unwrap()
            .bring_to_front_on_click()
    );
    assert!(
        app.world()
            .get::<GuiWindowState>(next)
            .unwrap()
            .bring_to_front_on_click()
    );
    app.world_mut()
        .get_mut::<FairyGuiWindow>(pending)
        .unwrap()
        .bring_to_front_on_click = None;
    app.world_mut()
        .get_mut::<FairyGuiWindow>(next)
        .unwrap()
        .bring_to_front_on_click = None;
    app.update();
    assert!(
        app.world()
            .get::<GuiWindowState>(pending)
            .unwrap()
            .bring_to_front_on_click()
    );
    assert!(
        !app.world()
            .get::<GuiWindowState>(next)
            .unwrap()
            .bring_to_front_on_click()
    );
}

fn scene() -> (App, Entity, Entity, Entity, Entity) {
    let (mut app, asset) = app(true);
    let mut window = Window {
        focused: true,
        ..default()
    };
    window.set_cursor_position(Some(Vec2::splat(10.)));
    let window = app.world_mut().spawn((window, PrimaryWindow)).id();
    let first = app
        .world_mut()
        .spawn(FairyGuiWindow::new(asset.clone(), "WindowA"))
        .id();
    app.update();
    let second = app
        .world_mut()
        .spawn(FairyGuiWindow::new(asset, "WindowB"))
        .id();
    let body = app
        .world_mut()
        .spawn((
            FairyGuiRoot::from_type(ObjectType::Component)
                .with_parent(first)
                .with_size(Vec2::splat(80.)),
            GuiOpaque(true),
        ))
        .id();
    app.update();
    let body = app.world().get::<GuiRootView>(body).unwrap().0;
    (app, window, first, second, body)
}
fn top(app: &App) -> GObjectId {
    app.world()
        .non_send::<GuiRuntime>()
        .root
        .as_ref()
        .unwrap()
        .popups()
        .last()
        .unwrap()
}
fn press(app: &mut App, window: Entity, target: Entity, touch: bool, right: bool) {
    if touch {
        app.init_resource::<HoverMap>();
        app.world_mut().resource_mut::<HoverMap>().insert(
            PointerId::Touch(41),
            [(
                target,
                HitData::new(Entity::PLACEHOLDER, 0., Some(Vec3::ZERO), None),
            )]
            .into(),
        );
        app.world_mut().write_message(TouchInput {
            window,
            id: 41,
            phase: TouchPhase::Started,
            position: Vec2::splat(10.),
            force: None,
        });
    } else {
        let views: Vec<_> = app
            .world_mut()
            .query_filtered::<Entity, With<GObjectRef>>()
            .iter(app.world())
            .collect();
        for view in views {
            app.world_mut()
                .entity_mut(view)
                .insert(Hovered(view == target));
        }
        app.world_mut().entity_mut(target).insert((
            ComputedStackIndex(200),
            RelativeCursorPosition {
                cursor_over: true,
                normalized: Some(Vec2::ZERO),
            },
        ));
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(if right {
                MouseButton::Right
            } else {
                MouseButton::Left
            });
    }
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .clear();
}

#[test]
fn mouse_and_touch_raise_from_content_without_dragging() {
    for touch in [false, true] {
        let (mut app, window, first, second, body) = scene();
        assert_eq!(top(&app), object(&app, second));
        press(&mut app, window, body, touch, false);
        assert_eq!(top(&app), object(&app, first));
        assert!(
            !app.world()
                .get::<GuiWindowState>(first)
                .unwrap()
                .is_dragging()
        );
        let view = app.world().get::<GuiWindowState>(first).unwrap().view();
        let other = app.world().get::<GuiWindowState>(second).unwrap().view();
        assert!(
            app.world().get::<bevy::ui::ZIndex>(view).unwrap().0
                > app.world().get::<bevy::ui::ZIndex>(other).unwrap().0
        );
    }
}

#[test]
fn disabled_auto_raise_preserves_title_drag_and_manual_raise() {
    for touch in [false, true] {
        let (mut app, window, first, second, _) = scene();
        app.world_mut()
            .get_mut::<FairyGuiWindow>(first)
            .unwrap()
            .bring_to_front_on_click = Some(false);
        app.update();
        let title = app
            .world()
            .get::<GuiWindowState>(first)
            .unwrap()
            .drag_area()
            .unwrap();
        press(&mut app, window, title, touch, false);
        assert_eq!(top(&app), object(&app, second));
        let before = app
            .world()
            .get::<GuiTransform>(app.world().get::<GuiWindowState>(first).unwrap().view())
            .unwrap()
            .position;
        if touch {
            app.world_mut().write_message(TouchInput {
                window,
                id: 41,
                phase: TouchPhase::Moved,
                position: Vec2::new(40., 35.),
                force: None,
            });
        } else {
            app.world_mut()
                .get_mut::<Window>(window)
                .unwrap()
                .set_cursor_position(Some(Vec2::new(40., 35.)));
        }
        app.update();
        let state = app.world().get::<GuiWindowState>(first).unwrap();
        assert!(state.is_dragging());
        assert_eq!(
            app.world()
                .get::<GuiTransform>(state.view())
                .unwrap()
                .position,
            before
        );
        if touch {
            app.world_mut().write_message(TouchInput {
                window,
                id: 41,
                phase: TouchPhase::Moved,
                position: Vec2::new(50., 45.),
                force: None,
            });
        } else {
            app.world_mut()
                .get_mut::<Window>(window)
                .unwrap()
                .set_cursor_position(Some(Vec2::new(50., 45.)));
        }
        app.update();
        let state = app.world().get::<GuiWindowState>(first).unwrap();
        assert_eq!(
            app.world()
                .get::<GuiTransform>(state.view())
                .unwrap()
                .position,
            before + Vec2::splat(10.)
        );
        assert_eq!(top(&app), object(&app, second));
        app.world_mut()
            .gui_mut(first)
            .unwrap()
            .bring_window_to_front();
        app.update();
        assert_eq!(top(&app), object(&app, first));
    }
}

#[test]
fn right_press_and_stopped_bubbling_do_not_raise_window() {
    let (mut app, window, first, second, body) = scene();
    press(&mut app, window, body, false, true);
    assert_eq!(top(&app), object(&app, second));
    app.world_mut()
        .entity_mut(body)
        .observe(|mut event: On<GuiMouseDown>| event.propagate(false));
    press(&mut app, window, body, false, false);
    assert_eq!(top(&app), object(&app, second));
    assert!(
        app.world()
            .get::<GuiWindowState>(first)
            .unwrap()
            .bring_to_front_on_click()
    );
}

#[test]
fn native_grip_boundary_does_not_raise_its_window() {
    let (mut app, window, first, second, _) = scene();
    let slider = app
        .world_mut()
        .spawn(
            FairyGuiRoot::from_type(ObjectType::Slider)
                .with_parent(first)
                .with_size(Vec2::new(100., 20.)),
        )
        .id();
    app.update();
    let grip = app
        .world_mut()
        .spawn((
            FairyGuiRoot::from_type(ObjectType::Component)
                .with_parent(slider)
                .with_size(Vec2::splat(20.)),
            GuiOpaque(true),
            crate::GuiName::new("grip"),
        ))
        .id();
    app.update();
    let grip = app.world().get::<GuiRootView>(grip).unwrap().0;
    press(&mut app, window, grip, false, false);
    assert_eq!(top(&app), object(&app, second));
}

#[test]
fn opening_a_combo_keeps_its_dropdown_above_the_raised_window() {
    let (mut app, window, first, second, _) = scene();
    let asset = app
        .world()
        .get::<FairyGuiWindow>(first)
        .unwrap()
        .asset
        .clone()
        .unwrap();
    let combo = app
        .world_mut()
        .spawn((
            FairyGuiRoot::new(asset, "ComboBox").with_parent(first),
            GuiOpaque(true),
        ))
        .id();
    app.update();
    let combo = app.world().get::<GuiRootView>(combo).unwrap().0;
    press(&mut app, window, combo, false, false);
    let popup = app
        .world()
        .get::<crate::GuiComboBoxState>(combo)
        .unwrap()
        .dropdown()
        .unwrap();
    let popup_object = app.world().get::<GObjectRef>(popup).unwrap().0;
    assert_eq!(top(&app), popup_object);
    assert_eq!(
        app.world()
            .non_send::<GuiRuntime>()
            .root
            .as_ref()
            .unwrap()
            .popups()
            .collect::<Vec<_>>(),
        [object(&app, second), object(&app, first), popup_object]
    );
}

#[test]
fn modal_window_blocks_background_mouse_and_touch_promotion() {
    for touch in [false, true] {
        let (mut app, window, first, second, body) = scene();
        app.world_mut()
            .get_mut::<FairyGuiWindow>(second)
            .unwrap()
            .modal = true;
        app.update();
        press(&mut app, window, body, touch, false);
        assert_eq!(top(&app), object(&app, second));
        app.world_mut()
            .gui_mut(first)
            .unwrap()
            .bring_window_to_front();
        app.update();
        assert_eq!(top(&app), object(&app, second));
    }
}

#[path = "ecs_window_drag_tests.rs"]
mod drag;
#[path = "ecs_window_parts_tests.rs"]
mod parts;

#[test]
fn replacing_window_content_cancels_old_title_drag_and_binds_new_close_button() {
    let (mut app, host, first, _, _) = scene();
    let old_title = app
        .world()
        .get::<GuiWindowState>(first)
        .unwrap()
        .drag_area()
        .unwrap();
    press(&mut app, host, old_title, false, false);
    app.world_mut()
        .get_mut::<Window>(host)
        .unwrap()
        .set_cursor_position(Some(Vec2::new(40., 35.)));
    app.update();
    assert!(
        app.world()
            .get::<GuiWindowState>(first)
            .unwrap()
            .is_dragging()
    );
    let window_id = object(&app, first);
    let (close, title) = {
        let mut runtime = app.world_mut().non_send_mut::<GuiRuntime>();
        let store = runtime.store_mut();
        let content = store.create(ObjectType::Component);
        store.set_size(content, 300., 200.);
        let frame = store.create(ObjectType::Component);
        store.set_name(frame, "frame");
        store.set_parent(frame, Some(content));
        let title = store.create(ObjectType::Graph);
        store.set_name(title, "dragArea");
        store.set_size(title, 200., 30.);
        store.set_parent(title, Some(frame));
        let close = store.create(ObjectType::Button);
        store.set_name(close, "closeButton");
        store.set_size(close, 30., 30.);
        store.set_component_opaque(close, true);
        store.set_parent(close, Some(frame));
        let index = runtime.window_index(window_id).unwrap();
        assert!(runtime.set_window_content(index, Some(content)));
        (close, title)
    };
    app.update();
    let state = app.world().get::<GuiWindowState>(first).unwrap();
    assert!(!state.is_dragging());
    let initial = app
        .world()
        .get::<GuiTransform>(state.view())
        .unwrap()
        .position;
    app.world_mut()
        .get_mut::<Window>(host)
        .unwrap()
        .set_cursor_position(Some(Vec2::new(60., 55.)));
    app.update();
    let state = app.world().get::<GuiWindowState>(first).unwrap();
    assert_eq!(
        app.world()
            .get::<GuiTransform>(state.view())
            .unwrap()
            .position,
        initial
    );
    let title_view = app
        .world()
        .non_send::<GuiRuntime>()
        .entity_of(title)
        .unwrap();
    assert_eq!(state.drag_area(), Some(title_view));
    let close_view = app
        .world()
        .non_send::<GuiRuntime>()
        .entity_of(close)
        .unwrap();
    assert_eq!(state.close_button(), Some(close_view));
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .release(MouseButton::Left);
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .clear();
    press(&mut app, host, close_view, false, false);
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .release(MouseButton::Left);
    app.update();
    assert!(
        !app.world()
            .get::<GuiWindowState>(first)
            .unwrap()
            .is_showing()
    );
}

fn click(app: &mut App, host: Entity, target: Entity, touch: bool) {
    press(app, host, target, touch, false);
    if touch {
        app.world_mut().write_message(TouchInput {
            window: host,
            id: 41,
            phase: TouchPhase::Ended,
            position: Vec2::splat(10.),
            force: None,
        });
    } else {
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .release(MouseButton::Left);
    }
    app.update();
}

// Use an independently interactive child. Decorative components are deliberately
// captured as their enclosing button by the pointer router.
fn close_child(app: &mut App, owner: Entity) -> (Entity, Entity) {
    let close = app
        .world()
        .get::<GuiWindowState>(owner)
        .unwrap()
        .close_button()
        .unwrap();
    let child = app
        .world_mut()
        .spawn((
            FairyGuiRoot::from_type(ObjectType::Button)
                .with_parent(close)
                .with_size(Vec2::splat(10.)),
            GuiOpaque(true),
        ))
        .id();
    app.update();
    (close, app.world().get::<GuiRootView>(child).unwrap().0)
}

#[test]
fn window_close_click_stopped_at_a_descendant_keeps_the_window_visible() {
    for touch in [false, true] {
        let (mut app, host, first, _, _) = scene();
        let (_, child) = close_child(&mut app, first);
        app.world_mut()
            .entity_mut(child)
            .observe(|mut event: On<GuiClick>| event.propagate(false));
        click(&mut app, host, child, touch);
        assert!(
            app.world()
                .get::<GuiWindowState>(first)
                .unwrap()
                .is_showing()
        );
        assert!(app.world().get::<FairyGuiWindow>(first).unwrap().visible);
    }
}

#[test]
fn window_close_click_bubbles_from_a_descendant_and_retains_the_window() {
    for touch in [false, true] {
        let (mut app, host, first, _, _) = scene();
        let (close, child) = close_child(&mut app, first);
        let id = object(&app, first);
        click(&mut app, host, child, touch);
        assert!(
            !app.world()
                .get::<GuiWindowState>(first)
                .unwrap()
                .is_showing()
        );
        assert!(!app.world().get::<FairyGuiWindow>(first).unwrap().visible);
        assert_eq!(object(&app, first), id);
        assert!(app.world().get::<GObjectRef>(close).is_some());
        app.world_mut().gui_mut(first).unwrap().show_window();
        app.update();
        assert!(
            app.world()
                .get::<GuiWindowState>(first)
                .unwrap()
                .is_showing()
        );
        assert_eq!(object(&app, first), id);
    }
}

#[test]
fn window_close_click_stopped_at_the_button_still_runs_its_close_listener() {
    for touch in [false, true] {
        let (mut app, host, first, _, _) = scene();
        let (close, child) = close_child(&mut app, first);
        app.world_mut()
            .entity_mut(close)
            .observe(|mut event: On<GuiClick>| event.propagate(false));
        click(&mut app, host, child, touch);
        assert!(
            !app.world()
                .get::<GuiWindowState>(first)
                .unwrap()
                .is_showing()
        );
    }
}

#[test]
fn window_close_click_uses_the_current_binding_and_can_close_multiple_windows_from_outside() {
    for touch in [false, true] {
        let (mut app, host, first, second, outside) = scene();
        // Detach the shared close control from both windows.
        let outside_id = app.world().get::<GObjectRef>(outside).unwrap().0;
        let (old_close, _) = close_child(&mut app, first);
        let first_id = object(&app, first);
        let second_id = object(&app, second);
        {
            let mut runtime = app.world_mut().non_send_mut::<GuiRuntime>();
            let root = runtime.root.as_ref().unwrap().owner();
            runtime.store_mut().set_parent(outside_id, Some(root));
            for id in [first_id, second_id] {
                let index = runtime.window_index(id).unwrap();
                assert!(runtime.set_window_close_button(index, Some(outside_id)));
            }
        }
        app.update();
        click(&mut app, host, old_close, touch);
        assert!(
            app.world()
                .get::<GuiWindowState>(first)
                .unwrap()
                .is_showing()
        );
        assert!(
            app.world()
                .get::<GuiWindowState>(second)
                .unwrap()
                .is_showing()
        );
        click(&mut app, host, outside, touch);
        for owner in [first, second] {
            assert!(
                !app.world()
                    .get::<GuiWindowState>(owner)
                    .unwrap()
                    .is_showing()
            );
            assert!(!app.world().get::<FairyGuiWindow>(owner).unwrap().visible);
        }
    }
}

#[test]
fn window_close_click_dispatch_hides_and_preserves_runtime_created_windows() {
    let (mut app, asset) = app(true);
    let package = app
        .world()
        .resource::<Assets<FuiAsset>>()
        .get(&asset)
        .unwrap()
        .package
        .clone();
    let (index, id, close) = {
        let mut runtime = app.world_mut().non_send_mut::<GuiRuntime>();
        let index = runtime
            .show_window(
                &package,
                "WindowA",
                false,
                fairygui_core::geom::Size::new(800., 600.),
            )
            .unwrap();
        let window = runtime.window(index).unwrap();
        (index, window.owner(), window.close_button().unwrap())
    };
    app.update();
    app.world_mut()
        .non_send_mut::<GuiRuntime>()
        .dispatch(fairygui_core::object::EventKind::Click, close);
    app.update();
    let mut runtime = app.world_mut().non_send_mut::<GuiRuntime>();
    assert!(!runtime.window(index).unwrap().is_showing());
    assert!(runtime.store().contains(id));
    assert!(runtime.show_existing_window(index));
    assert_eq!(runtime.window(index).unwrap().owner(), id);
}

use super::*;
use crate::GuiMut;

pub(super) fn part(app: &mut App, parent: Option<Entity>, kind: ObjectType) -> (Entity, Entity) {
    let mut source = FairyGuiRoot::from_type(kind).with_size(Vec2::new(90., 30.));
    source.parent = parent;
    let owner = app.world_mut().spawn((source, GuiOpaque(true))).id();
    app.update();
    (owner, app.world().get::<GuiRootView>(owner).unwrap().0)
}

#[test]
fn entity_window_parts_accept_owner_and_view_aliases_clear_and_keep_snapshots_stable() {
    let (mut app, _, window, _, _) = scene();
    let window_view = app.world().get::<GuiWindowState>(window).unwrap().view();
    let (owner, view) = part(&mut app, Some(window), ObjectType::Graph);
    let mut service = SystemState::<GuiMut>::new(app.world_mut());
    {
        let mut gui = service.get_mut(app.world_mut()).unwrap();
        assert!(gui.set_window_close_button(window, Some(owner)));
        assert!(gui.set_window_drag_area(window_view, Some(view)));
        assert!(gui.set_window_content_area(window, Some(owner)));
    }
    service.apply(app.world_mut());
    app.update();
    let state = app.world().get::<GuiWindowState>(window).unwrap();
    assert_eq!(state.close_button(), Some(view));
    assert_eq!(state.drag_area(), Some(view));
    assert_eq!(state.content_area(), Some(view));
    assert_eq!(app.world().get::<GuiWindowState>(window_view), Some(state));
    let id = app.world().get::<GObjectRef>(view).unwrap().0;
    assert!(
        matches!(app.world().non_send::<GuiRuntime>().store().object(id).unwrap().control(),
        fairygui_core::widget::ControlData::Graph(graph) if graph.graph_type == 1 && graph.fill_color.a == 0.)
    );
    let tick = app
        .world()
        .entity(window)
        .get_ref::<GuiWindowState>()
        .unwrap()
        .last_changed();
    app.update();
    assert_eq!(
        app.world()
            .entity(window)
            .get_ref::<GuiWindowState>()
            .unwrap()
            .last_changed(),
        tick
    );
    assert!(
        app.world_mut()
            .gui_set_window_close_button(window_view, None)
    );
    assert!(app.world_mut().gui_set_window_drag_area(window, None));
    assert!(
        app.world_mut()
            .gui_set_window_content_area(window_view, None)
    );
    app.update();
    let state = app.world().get::<GuiWindowState>(window).unwrap();
    assert_eq!(
        (
            state.close_button(),
            state.drag_area(),
            state.content_area()
        ),
        (None, None, None)
    );
    assert!(app.world().get::<GObjectRef>(view).is_some());
}

#[test]
fn entity_window_parts_reject_pending_stale_missing_and_nonwindow_targets_atomically() {
    let (mut app, asset) = app(false);
    let window = app
        .world_mut()
        .spawn(FairyGuiWindow::new(asset.clone(), "WindowA"))
        .id();
    let (part_owner, part_view) = part(&mut app, None, ObjectType::Component);
    assert!(
        !app.world_mut()
            .gui_set_window_close_button(window, Some(part_owner))
    );
    load(&mut app, &asset);
    app.update();
    let previous = app.world().get::<GuiWindowState>(window).unwrap().clone();
    let unavailable = app.world().resource::<Assets<FuiAsset>>().reserve_handle();
    let pending = app
        .world_mut()
        .spawn(FairyGuiRoot::new(unavailable, "Missing"))
        .id();
    let missing = app.world_mut().spawn_empty().id();
    app.world_mut().despawn(missing);
    for invalid in [pending, missing] {
        assert!(
            !app.world_mut()
                .gui_set_window_close_button(window, Some(invalid))
        );
        assert!(
            !app.world_mut()
                .gui_set_window_drag_area(window, Some(invalid))
        );
        assert!(
            !app.world_mut()
                .gui_set_window_content_area(window, Some(invalid))
        );
    }
    {
        let runtime = app.world().non_send::<GuiRuntime>();
        let native = runtime
            .window(runtime.window_index(object(&app, window)).unwrap())
            .unwrap();
        assert_eq!(
            native.close_button().and_then(|id| runtime.entity_of(id)),
            previous.close_button()
        );
        assert_eq!(
            native.drag_area().and_then(|id| runtime.entity_of(id)),
            previous.drag_area()
        );
        assert_eq!(
            native.content_area().and_then(|id| runtime.entity_of(id)),
            previous.content_area()
        );
    }
    assert!(
        !app.world_mut()
            .gui_set_window_close_button(part_owner, Some(window))
    );
    app.world_mut()
        .get_mut::<FairyGuiRoot>(part_owner)
        .unwrap()
        .object_type = Some(ObjectType::Button);
    assert!(
        !app.world_mut()
            .gui_set_window_close_button(window, Some(part_owner))
    );
    assert!(
        app.world_mut()
            .gui_set_window_close_button(window, Some(part_view))
    );
    assert!(
        app.world_mut()
            .gui_set_window_close_button(window, previous.close_button())
    );
    app.world_mut()
        .get_mut::<FairyGuiWindow>(window)
        .unwrap()
        .item_name = "WindowB".into();
    assert!(!app.world_mut().gui_set_window_drag_area(window, None));
}

#[test]
fn entity_window_close_binding_can_be_cleared_and_replaced_with_an_external_owner() {
    for touch in [false, true] {
        let (mut app, host, window, _, _) = scene();
        let old_close = app
            .world()
            .get::<GuiWindowState>(window)
            .unwrap()
            .close_button()
            .unwrap();
        let (external, view) = part(&mut app, None, ObjectType::Button);
        assert!(app.world_mut().gui_set_window_close_button(window, None));
        app.update();
        click(&mut app, host, old_close, touch);
        assert!(
            app.world()
                .get::<GuiWindowState>(window)
                .unwrap()
                .is_showing()
        );
        assert!(
            app.world_mut()
                .gui_set_window_close_button(window, Some(external))
        );
        app.update();
        click(&mut app, host, view, touch);
        assert!(
            !app.world()
                .get::<GuiWindowState>(window)
                .unwrap()
                .is_showing()
        );
        assert!(app.world().get::<GObjectRef>(view).is_some());
    }
}

#[test]
fn entity_window_content_area_applies_on_next_wait_request_and_none_restores_whole_window() {
    let (mut app, _, window, _, _) = scene();
    app.world_mut()
        .get_mut::<FairyGuiWindow>(window)
        .unwrap()
        .modal_wait = Some("PopupMenu".into());
    wait(&mut app, window, 1);
    app.update();
    let state = app.world().get::<GuiWindowState>(window).unwrap();
    let frame = state.frame().unwrap();
    let pane = state.modal_wait_pane().unwrap();
    let old_geometry = app.world().get::<GuiTransform>(pane).unwrap().clone();
    let (area, area_view) = part(&mut app, Some(frame), ObjectType::Graph);
    {
        let mut transform = app
            .world_mut()
            .get_mut::<crate::GuiTransform>(area_view)
            .unwrap();
        transform.position = Vec2::new(19., 23.);
        transform.size = Vec2::new(127., 83.);
    }
    app.update();
    assert!(
        app.world_mut()
            .gui_set_window_content_area(window, Some(area))
    );
    app.update();
    let geometry = app.world().get::<GuiTransform>(pane).unwrap();
    assert_eq!(geometry.position, old_geometry.position);
    assert_eq!(geometry.size, old_geometry.size);
    wait(&mut app, window, 2);
    app.update();
    assert_eq!(
        app.world().get::<GuiTransform>(pane).unwrap().size,
        Vec2::new(127., 83.)
    );
    let position = app.world().get::<GuiTransform>(pane).unwrap().position;
    assert!(app.world_mut().gui_set_window_content_area(window, None));
    wait(&mut app, window, 3);
    app.update();
    let state = app.world().get::<GuiWindowState>(window).unwrap();
    let geometry = app.world().get::<GuiTransform>(pane).unwrap();
    assert_eq!(
        geometry.size,
        app.world().get::<GuiTransform>(state.view()).unwrap().size
    );
    assert_eq!(geometry.position, position);
}

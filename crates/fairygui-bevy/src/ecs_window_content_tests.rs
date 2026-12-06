use super::*;
use crate::{GuiDisplay, GuiMut};
use fairygui_core::{geom::Size, object::RelationType, package::ObjectType};

fn pane(app: &mut App, size: Size) -> (GObjectId, [GObjectId; 4]) {
    let mut runtime = app.world_mut().non_send_mut::<GuiRuntime>();
    let store = runtime.store_mut();
    let content = store.create(ObjectType::Component);
    store.set_size(content, size.width, size.height);
    let frame = store.create(ObjectType::Component);
    store.set_name(frame, "frame");
    store.set_parent(frame, Some(content));
    let mut parts = [frame; 4];
    for (slot, name, kind) in [
        (1, "closeButton", ObjectType::Button),
        (2, "dragArea", ObjectType::Graph),
        (3, "contentArea", ObjectType::Graph),
    ] {
        let part = store.create(kind);
        store.set_name(part, name);
        store.set_size(part, 80., 25.);
        store.set_parent(part, Some(frame));
        parts[slot] = part;
    }
    (content, parts)
}
fn view(app: &App, object: GObjectId) -> Entity {
    app.world()
        .non_send::<GuiRuntime>()
        .entity_of(object)
        .unwrap()
}
fn assign(app: &mut App, window: Entity, content: Option<Entity>) -> bool {
    let mut state = SystemState::<GuiMut>::new(app.world_mut());
    let result = state
        .get_mut(app.world_mut())
        .unwrap()
        .set_window_content(window, content);
    state.apply(app.world_mut());
    result
}

#[test]
fn content_replacement_updates_entities_parts_and_relations_and_preserves_detached_views() {
    let (mut app, asset) = app(true);
    let owner = app
        .world_mut()
        .spawn(FairyGuiWindow::new(asset, "WindowA"))
        .id();
    app.update();
    let native = object(&app, owner);
    let window_view = app.world().get::<GuiWindowState>(owner).unwrap().view();
    let (first, first_parts) = pane(&mut app, Size::new(320., 240.));
    // Runtime assignment must materialize the entire newly created subtree.
    {
        let mut runtime = app.world_mut().non_send_mut::<GuiRuntime>();
        let index = runtime.window_index(native).unwrap();
        assert!(runtime.set_window_content(index, Some(first)));
    }
    app.update();
    let first_view = view(&app, first);
    for part in first_parts {
        assert!(app.world().get::<GObjectRef>(view(&app, part)).is_some());
    }
    assert_eq!(
        app.world().get::<ChildOf>(first_view).unwrap().parent(),
        window_view
    );
    let first_close = view(&app, first_parts[1]);
    assert_eq!(
        app.world()
            .get::<GuiWindowState>(owner)
            .unwrap()
            .close_button(),
        Some(first_close)
    );
    let (second, parts) = pane(&mut app, Size::new(460., 350.));
    app.world_mut()
        .non_send_mut::<GuiRuntime>()
        .queue_subtree(second);
    app.update();
    let second_view = view(&app, second);
    assert!(assign(&mut app, owner, Some(second_view)));
    app.update();
    let state = app.world().get::<GuiWindowState>(owner).unwrap();
    assert_eq!(state.content(), Some(second_view));
    assert_eq!(state.frame(), Some(view(&app, parts[0])));
    assert_eq!(state.close_button(), Some(view(&app, parts[1])));
    assert_eq!(state.drag_area(), Some(view(&app, parts[2])));
    assert_eq!(state.content_area(), Some(view(&app, parts[3])));
    assert_eq!(app.world().get::<GuiWindowState>(window_view), Some(state));
    assert!(app.world().get::<ChildOf>(first_view).is_none());
    assert_eq!(
        app.world().get::<Visibility>(first_view),
        Some(&Visibility::Hidden)
    );
    assert!(
        !app.world()
            .get::<GuiDisplay>(first_close)
            .unwrap()
            .on_stage()
    );
    assert_eq!(
        app.world().get::<ChildOf>(second_view).unwrap().parent(),
        window_view
    );
    assert_eq!(
        app.world().get::<GuiTransform>(window_view).unwrap().size,
        Vec2::new(460., 350.)
    );
    app.world_mut()
        .get_mut::<GuiTransform>(window_view)
        .unwrap()
        .size = Vec2::new(500., 400.);
    app.update();
    assert_eq!(
        app.world().get::<GuiTransform>(second_view).unwrap().size,
        Vec2::new(500., 400.)
    );
    assert_eq!(
        app.world().get::<GuiTransform>(first_view).unwrap().size,
        Vec2::new(500., 400.)
    );
    assert!(
        app.world_mut()
            .non_send_mut::<GuiRuntime>()
            .store_mut()
            .has_relation(first, native, RelationType::Size)
    );
    // View aliases and clearing use the same immediate operation.
    assert!(assign(&mut app, window_view, None));
    app.update();
    assert_eq!(
        app.world().get::<GuiWindowState>(owner).unwrap().content(),
        None
    );
    assert!(app.world().get::<ChildOf>(second_view).is_none());
    assert!(assign(&mut app, window_view, Some(first_view)));
    app.update();
    assert_eq!(
        app.world()
            .get::<GuiWindowState>(owner)
            .unwrap()
            .close_button(),
        Some(first_close)
    );
    // Detached content survives recursive Bevy destruction of its former window.
    app.world_mut().despawn(owner);
    app.update();
    assert!(app.world().get_entity(second_view).is_ok());
    assert!(app.world().get_entity(view(&app, parts[1])).is_ok());
}

#[test]
fn content_assignment_rejects_invalid_entities_without_changing_existing_content() {
    let (mut app, asset) = app(true);
    let owner = app
        .world_mut()
        .spawn(FairyGuiWindow::new(asset.clone(), "WindowA"))
        .id();
    let pending = app
        .world_mut()
        .spawn(FairyGuiWindow::new(asset, "MissingWindow"))
        .id();
    app.update();
    let (content, _) = pane(&mut app, Size::new(300., 200.));
    app.world_mut()
        .non_send_mut::<GuiRuntime>()
        .queue_subtree(content);
    app.update();
    let content_view = view(&app, content);
    assert!(assign(&mut app, owner, Some(content_view)));
    let unrelated = app.world_mut().spawn_empty().id();
    let text = {
        let mut runtime = app.world_mut().non_send_mut::<GuiRuntime>();
        let text = runtime.store_mut().create(ObjectType::Text);
        runtime.queue_subtree(text);
        text
    };
    app.update();
    for invalid in [owner, unrelated, pending, view(&app, text)] {
        assert!(!assign(&mut app, owner, Some(invalid)));
    }
    assert!(!assign(&mut app, pending, Some(content_view)));
    assert!(!assign(&mut app, unrelated, None));
    assert_eq!(
        app.world().get::<GuiWindowState>(owner).unwrap().content(),
        Some(content_view)
    );
}

#[test]
fn content_root_aliases_update_declarative_mounts_and_remain_reusable() {
    let (mut app, asset) = app(true);
    let owner = app
        .world_mut()
        .spawn(FairyGuiWindow::new(asset, "WindowA"))
        .id();
    let first = app
        .world_mut()
        .spawn(FairyGuiRoot::from_type(ObjectType::Component).with_size(Vec2::new(320., 240.)))
        .id();
    let second = app
        .world_mut()
        .spawn(FairyGuiRoot::from_type(ObjectType::Component).with_size(Vec2::new(450., 350.)))
        .id();
    app.update();
    let first_view = app.world().get::<GuiRootView>(first).unwrap().0;
    let second_view = app.world().get::<GuiRootView>(second).unwrap().0;
    assert!(assign(&mut app, owner, Some(first)));
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(
        app.world().get::<FairyGuiRoot>(first).unwrap().parent,
        Some(owner)
    );
    assert_eq!(
        app.world().get::<GuiWindowState>(owner).unwrap().content(),
        Some(first_view)
    );
    assert_eq!(
        app.world().get::<ChildOf>(first_view).unwrap().parent(),
        app.world().get::<GuiWindowState>(owner).unwrap().view()
    );
    assert!(assign(&mut app, owner, Some(second_view)));
    for _ in 0..3 {
        app.update();
    }
    assert!(!app.world().get::<FairyGuiRoot>(first).unwrap().active);
    assert_eq!(app.world().get::<FairyGuiRoot>(first).unwrap().parent, None);
    assert_eq!(
        app.world().get::<Visibility>(first_view),
        Some(&Visibility::Hidden)
    );
    assert!(app.world().get::<ChildOf>(first_view).is_none());
    assert!(assign(&mut app, owner, None));
    for _ in 0..3 {
        app.update();
    }
    assert!(!app.world().get::<FairyGuiRoot>(second).unwrap().active);
    assert!(app.world().get::<ChildOf>(second_view).is_none());
    assert!(assign(&mut app, owner, Some(first_view)));
    for _ in 0..3 {
        app.update();
    }
    assert!(app.world().get::<FairyGuiRoot>(first).unwrap().active);
    assert_eq!(
        app.world().get::<ChildOf>(first_view).unwrap().parent(),
        app.world().get::<GuiWindowState>(owner).unwrap().view()
    );
}

#[test]
fn content_mount_projection_preserves_newer_application_parent_and_active_edits() {
    let (mut app, _) = app(false);
    let owner = app.world_mut().spawn(FairyGuiWindow::empty()).id();
    let other = app
        .world_mut()
        .spawn(FairyGuiRoot::from_type(ObjectType::Component))
        .id();
    let content = app
        .world_mut()
        .spawn(FairyGuiRoot::from_type(ObjectType::Component))
        .id();
    app.update();
    let mut service = SystemState::<GuiMut>::new(app.world_mut());
    assert!(
        service
            .get_mut(app.world_mut())
            .unwrap()
            .set_window_content(owner, Some(content))
    );
    // A newer application write before deferred projection must win.
    {
        let mut source = app.world_mut().get_mut::<FairyGuiRoot>(content).unwrap();
        source.parent = Some(other);
        source.active = false;
    }
    service.apply(app.world_mut());
    let source = app.world().get::<FairyGuiRoot>(content).unwrap();
    assert_eq!(source.parent, Some(other));
    assert!(!source.active);
    app.update();
    assert_eq!(
        app.world().get::<FairyGuiRoot>(content).unwrap().parent,
        Some(other)
    );
}

#[test]
fn content_mount_projection_uses_the_latest_window_assignment_in_one_batch() {
    let (mut app, _) = app(false);
    let first = app.world_mut().spawn(FairyGuiWindow::empty()).id();
    let second = app.world_mut().spawn(FairyGuiWindow::empty()).id();
    let content = app
        .world_mut()
        .spawn(FairyGuiRoot::from_type(ObjectType::Component))
        .id();
    app.update();
    let mut service = SystemState::<GuiMut>::new(app.world_mut());
    {
        let mut gui = service.get_mut(app.world_mut()).unwrap();
        assert!(gui.set_window_content(first, Some(content)));
        assert!(gui.set_window_content(second, Some(content)));
        assert!(gui.set_window_content(first, None));
    }
    service.apply(app.world_mut());
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(
        app.world().get::<FairyGuiRoot>(content).unwrap().parent,
        Some(second)
    );
    let content_view = app.world().get::<GuiRootView>(content).unwrap().0;
    assert_eq!(
        app.world().get::<ChildOf>(content_view).unwrap().parent(),
        app.world().get::<GuiWindowState>(second).unwrap().view()
    );
}

#[test]
fn content_mount_projection_preserves_newer_detachment_visibility_edits() {
    let (mut app, _) = app(false);
    let owner = app.world_mut().spawn(FairyGuiWindow::empty()).id();
    let mut source = FairyGuiRoot::from_type(ObjectType::Component);
    source.active = false;
    let content = app.world_mut().spawn(source).id();
    app.update();
    assert!(app.world_mut().gui_set_window_content(owner, Some(content)));
    let mut service = SystemState::<GuiMut>::new(app.world_mut());
    assert!(
        service
            .get_mut(app.world_mut())
            .unwrap()
            .set_window_content(owner, None)
    );
    {
        let mut source = app.world_mut().get_mut::<FairyGuiRoot>(content).unwrap();
        source.parent = None;
        source.active = true;
    }
    service.apply(app.world_mut());
    app.update();
    let source = app.world().get::<FairyGuiRoot>(content).unwrap();
    assert!(source.active);
    assert_eq!(source.parent, None);
    let view = app.world().get::<GuiRootView>(content).unwrap().0;
    assert!(app.world().get::<GuiDisplay>(view).unwrap().on_stage());
    assert!(app.world().get::<ChildOf>(view).is_none());
}

#[test]
fn latest_content_assignment_after_an_application_edit_overrides_that_earlier_edit() {
    let (mut app, _) = app(false);
    let first = app.world_mut().spawn(FairyGuiWindow::empty()).id();
    let second = app.world_mut().spawn(FairyGuiWindow::empty()).id();
    let content = app
        .world_mut()
        .spawn(FairyGuiRoot::from_type(ObjectType::Component))
        .id();
    app.update();
    let mut service = SystemState::<GuiMut>::new(app.world_mut());
    assert!(
        service
            .get_mut(app.world_mut())
            .unwrap()
            .set_window_content(first, Some(content))
    );
    app.world_mut()
        .get_mut::<FairyGuiRoot>(content)
        .unwrap()
        .active = false;
    assert!(
        service
            .get_mut(app.world_mut())
            .unwrap()
            .set_window_content(second, Some(content))
    );
    service.apply(app.world_mut());
    app.update();
    let source = app.world().get::<FairyGuiRoot>(content).unwrap();
    assert!(source.active);
    assert_eq!(source.parent, Some(second));
}

#[test]
fn content_projection_cannot_retarget_a_replaced_root_source() {
    let (mut app, asset) = app(true);
    let owner = app.world_mut().spawn(FairyGuiWindow::empty()).id();
    let content = app
        .world_mut()
        .spawn(FairyGuiRoot::from_type(ObjectType::Component))
        .id();
    app.update();
    let mut service = SystemState::<GuiMut>::new(app.world_mut());
    assert!(
        service
            .get_mut(app.world_mut())
            .unwrap()
            .set_window_content(owner, Some(content))
    );
    *app.world_mut().get_mut::<FairyGuiRoot>(content).unwrap() =
        FairyGuiRoot::new(asset, "WindowB");
    service.apply(app.world_mut());
    app.update();
    assert_eq!(
        app.world().get::<FairyGuiRoot>(content).unwrap().parent,
        None
    );
    let view = app.world().get::<GuiRootView>(content).unwrap().0;
    assert!(app.world().get::<ChildOf>(view).is_none());
}

#[test]
fn exclusive_world_content_assignment_updates_mounts_before_returning() {
    let (mut app, _) = app(false);
    let owner = app.world_mut().spawn(FairyGuiWindow::empty()).id();
    let content = app
        .world_mut()
        .spawn(FairyGuiRoot::from_type(ObjectType::Component))
        .id();
    app.update();
    assert!(app.world_mut().gui_set_window_content(owner, Some(content)));
    assert_eq!(
        app.world().get::<FairyGuiRoot>(content).unwrap().parent,
        Some(owner)
    );
    app.update();
    assert!(app.world_mut().gui_set_window_content(owner, None));
    let source = app.world().get::<FairyGuiRoot>(content).unwrap();
    assert_eq!(source.parent, None);
    assert!(!source.active);
    let missing = app.world_mut().spawn_empty().id();
    assert!(
        !app.world_mut()
            .gui_set_window_content(missing, Some(content))
    );
    assert!(!app.world_mut().gui_set_window_content(owner, Some(missing)));
}

use super::*;
use bevy::ecs::system::RunSystemOnce;
use bevy::window::PrimaryWindow;

fn position(app: &App, owner: Entity) -> Vec2 {
    let runtime = app.world().non_send::<GuiRuntime>();
    let view = app
        .world()
        .get::<GuiRootView>(owner)
        .map_or(owner, |view| view.0);
    let id = app.world().get::<GObjectRef>(view).unwrap().0;
    let p = runtime.store().position_of(id).unwrap();
    Vec2::new(p.x, p.y)
}

#[test]
fn root_center_uses_viewport_and_retains_resize_relations_on_owner_and_view() {
    let (mut app, asset) = app();
    let window = app
        .world_mut()
        .spawn((
            Window {
                resolution: (801, 601).into(),
                ..default()
            },
            PrimaryWindow,
        ))
        .id();
    let owner = app
        .world_mut()
        .spawn(FairyGuiRoot::new(asset, "Button1").with_size(Vec2::new(100., 40.)))
        .id();
    app.update();
    assert!(
        app.world_mut()
            .run_system_once(move |mut gui: GuiMut| gui.get_mut(owner).unwrap().center(true))
            .unwrap()
    );
    app.update();
    assert_eq!(position(&app, owner), Vec2::new(350.5, 280.5));
    let view = app.world().get::<GuiRootView>(owner).unwrap().0;
    assert_eq!(
        app.world().get::<GuiTransform>(view).unwrap().position,
        position(&app, owner)
    );
    app.world_mut()
        .get_mut::<Window>(window)
        .unwrap()
        .resolution
        .set(821., 621.);
    app.update();
    assert_eq!(position(&app, owner), Vec2::new(360.5, 290.5));
    app.world_mut().get_mut::<GuiTransform>(view).unwrap().size = Vec2::new(120., 60.);
    app.update();
    // Top-level FairyGuiRoot has no logical parent. Native setSize only
    // applies self-resize relations to parented objects.
    assert_eq!(position(&app, owner), Vec2::new(360.5, 290.5));
    assert!(app.world_mut().gui_mut(view).unwrap().center(false));
    app.update();
    assert_eq!(position(&app, owner), Vec2::new(350.5, 280.5));
    app.world_mut()
        .get_mut::<Window>(window)
        .unwrap()
        .resolution
        .set(841., 641.);
    app.update();
    assert_eq!(position(&app, owner), Vec2::new(360.5, 290.5));
}

#[test]
fn child_center_uses_its_parent_and_self_resize_keeps_the_center() {
    let (mut app, asset) = app();
    let owner = app
        .world_mut()
        .spawn(FairyGuiRoot::new(asset, "Button1").with_size(Vec2::new(201., 101.)))
        .id();
    app.update();
    let mut query = SystemState::<GuiQuery>::new(app.world_mut());
    let child = query
        .get(app.world())
        .unwrap()
        .child_by_name(owner, "title")
        .unwrap();
    app.world_mut().gui_mut(child).unwrap().clear_relations();
    app.world_mut()
        .gui_mut(child)
        .unwrap()
        .set_size(Vec2::new(50., 20.));
    assert!(app.world_mut().gui_mut(child).unwrap().center(true));
    app.update();
    assert_eq!(position(&app, child), Vec2::new(75.5, 40.5));
    app.world_mut()
        .gui_mut(owner)
        .unwrap()
        .set_size(Vec2::new(221., 121.));
    app.update();
    assert_eq!(position(&app, child), Vec2::new(85.5, 50.5));
    app.world_mut()
        .gui_mut(child)
        .unwrap()
        .set_size(Vec2::new(70., 40.));
    app.update();
    assert_eq!(position(&app, child), Vec2::new(75.5, 40.5));
}

#[test]
fn window_center_rounds_then_retains_fractional_offset_through_resize_and_hide() {
    let (mut app, asset) = app();
    let host = app
        .world_mut()
        .spawn((
            Window {
                resolution: (801, 601).into(),
                ..default()
            },
            PrimaryWindow,
        ))
        .id();
    let mut source = FairyGuiWindow::new(asset, "WindowA");
    source.center_on_create = false;
    source.visible = false;
    let owner = app.world_mut().spawn(source).id();
    app.update();
    app.world_mut()
        .gui_mut(owner)
        .unwrap()
        .set_size(Vec2::new(100., 40.));
    assert!(app.world_mut().gui_mut(owner).unwrap().center_window(true));
    app.update();
    let view = app.world().get::<GuiWindowState>(owner).unwrap().view();
    assert_eq!(position(&app, owner), Vec2::new(351., 281.));
    app.world_mut()
        .get_mut::<Window>(host)
        .unwrap()
        .resolution
        .set(802., 602.);
    app.update();
    assert_eq!(position(&app, owner), Vec2::new(351.5, 281.5));
    assert!(app.world_mut().gui_mut(view).unwrap().show_window());
    app.update();
    assert_eq!(
        app.world().get::<GuiWindowState>(owner).unwrap().view(),
        view
    );
    app.world_mut()
        .gui_mut(view)
        .unwrap()
        .set_size(Vec2::new(120., 60.));
    app.update();
    assert_eq!(position(&app, owner), Vec2::new(341.5, 271.5));
    assert!(app.world_mut().gui_mut(owner).unwrap().center_window(false));
    app.update();
    assert_eq!(position(&app, owner), Vec2::new(341., 271.));
}

#[test]
fn pending_and_replaced_owner_aliases_cannot_center_old_views() {
    let (mut app, asset) = app();
    let missing = app.world().resource::<Assets<FuiAsset>>().reserve_handle();
    let pending = app
        .world_mut()
        .spawn(FairyGuiRoot::new(missing, "Button1"))
        .id();
    assert!(app.world_mut().gui_mut(pending).is_none());
    let owner = app
        .world_mut()
        .spawn(FairyGuiRoot::new(asset, "Button1"))
        .id();
    app.update();
    let view = app.world().get::<GuiRootView>(owner).unwrap().0;
    assert!(!app.world_mut().gui_mut(owner).unwrap().center_window(true));
    app.world_mut()
        .get_mut::<FairyGuiRoot>(owner)
        .unwrap()
        .item_name = "Button2".into();
    assert!(app.world_mut().gui_mut(owner).is_none());
    assert!(app.world_mut().gui_mut(view).unwrap().center(false));
}

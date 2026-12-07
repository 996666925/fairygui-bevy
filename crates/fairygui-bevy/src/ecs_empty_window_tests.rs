use super::*;
use crate::{GuiDisplay, GuiMut, GuiView, GuiWindowShown};
use bevy::window::PrimaryWindow;
use fairygui_core::{geom::Size, package::ObjectType};

fn view(app: &App, owner: Entity) -> Entity {
    app.world().get::<GuiWindowState>(owner).unwrap().view()
}

#[test]
fn empty_windows_materialize_without_assets_and_center_the_requested_size_before_shown() {
    #[derive(Resource, Default)]
    struct Shown(Vec<(Vec2, Vec2)>);
    let (mut app, _) = app(false);
    app.init_resource::<Shown>().add_observer(
        |event: On<GuiWindowShown>, gui: GuiQuery, mut shown: ResMut<Shown>| {
            if !event.event.bubbling {
                let transform = gui.transform(event.entity).unwrap();
                shown.0.push((transform.position(), transform.size()));
            }
        },
    );
    app.world_mut().spawn((
        Window {
            resolution: (801, 601).into(),
            ..default()
        },
        PrimaryWindow,
    ));
    let owner = app
        .world_mut()
        .spawn(FairyGuiWindow::empty().with_size(Vec2::new(300., 200.)))
        .id();
    let child = app
        .world_mut()
        .spawn(
            GuiView::from_type(ObjectType::Component)
                .with_parent(owner)
                .with_size(Vec2::splat(80.)),
        )
        .id();
    app.update();
    let state = app.world().get::<GuiWindowState>(owner).unwrap();
    assert!(state.is_showing());
    assert_eq!(state.content(), None);
    assert_eq!(state.frame(), None);
    let transform = app.world().get::<GuiTransform>(state.view()).unwrap();
    assert_eq!(transform.size, Vec2::new(300., 200.));
    assert_eq!(transform.position, Vec2::new(251., 201.));
    let child_view = app.world().get::<GuiReady>(child).unwrap().0;
    assert_eq!(
        app.world().get::<ChildOf>(child_view).unwrap().parent(),
        state.view()
    );
    assert!(
        app.world()
            .get::<GuiDisplay>(child_view)
            .unwrap()
            .on_stage()
    );
    let child_object = app.world().get::<GObjectRef>(child_view).unwrap().0;
    assert!(
        app.world()
            .non_send::<GuiRuntime>()
            .store()
            .object(object(&app, owner))
            .unwrap()
            .source_package_id()
            .is_none()
    );
    // Shown is published in the following event phase, after materialization.
    app.update();
    assert_eq!(
        app.world().resource::<Shown>().0,
        [(Vec2::new(251., 201.), Vec2::new(300., 200.))]
    );
    app.world_mut().despawn(owner);
    app.update();
    assert!(app.world().get_entity(child_view).is_ok());
    assert!(app.world().get::<GObjectRef>(child_view).is_none());
    assert!(
        !app.world()
            .non_send::<GuiRuntime>()
            .store()
            .contains(child_object)
    );
}

#[test]
fn window_geometry_applies_only_new_requests_and_hidden_windows_keep_identity() {
    let (mut app, _) = app(false);
    let mut source = FairyGuiWindow::empty()
        .with_size(Vec2::new(300., 200.))
        .with_position(Vec2::new(25., 35.));
    source.visible = false;
    let owner = app.world_mut().spawn(source).id();
    app.update();
    let retained = view(&app, owner);
    assert_eq!(
        app.world().get::<GuiTransform>(retained).unwrap().position,
        Vec2::new(25., 35.)
    );
    app.world_mut()
        .gui_mut(owner)
        .unwrap()
        .set_position(Vec2::new(80., 90.));
    app.world_mut()
        .get_mut::<FairyGuiWindow>(owner)
        .unwrap()
        .modal = true;
    app.update();
    assert_eq!(
        app.world().get::<GuiTransform>(retained).unwrap().position,
        Vec2::new(80., 90.)
    );
    {
        let mut source = app.world_mut().get_mut::<FairyGuiWindow>(owner).unwrap();
        source.position = Some(Vec2::new(40., 50.));
        source.size = Some(Vec2::new(400., 250.));
        source.visible = true;
    }
    app.update();
    assert_eq!(view(&app, owner), retained);
    let transform = app.world().get::<GuiTransform>(retained).unwrap();
    assert_eq!(transform.position, Vec2::new(40., 50.));
    assert_eq!(transform.size, Vec2::new(400., 250.));
    {
        let mut source = app.world_mut().get_mut::<FairyGuiWindow>(owner).unwrap();
        source.position = Some(Vec2::splat(f32::NAN));
        source.size = Some(Vec2::new(-10., f32::INFINITY));
    }
    app.update();
    let transform = app.world().get::<GuiTransform>(retained).unwrap();
    assert_eq!(transform.position, Vec2::new(40., 50.));
    assert_eq!(transform.size, Vec2::new(400., 250.));
}

#[test]
fn empty_and_asset_window_sources_replace_views_and_invalidate_old_aliases() {
    let (mut app, asset) = app(false);
    let owner = app.world_mut().spawn(FairyGuiWindow::default()).id();
    app.update();
    let empty = view(&app, owner);
    *app.world_mut().get_mut::<FairyGuiWindow>(owner).unwrap() =
        FairyGuiWindow::new(asset.clone(), "WindowA")
            .with_size(Vec2::new(460., 320.))
            .with_position(Vec2::new(20., 30.));
    assert!(app.world_mut().gui_mut(owner).is_none());
    app.update();
    assert!(app.world().get::<GuiWindowState>(owner).is_none());
    assert!(app.world().get_entity(empty).is_err());
    load(&mut app, &asset);
    app.update();
    let loaded = view(&app, owner);
    assert_ne!(loaded, empty);
    assert!(
        app.world()
            .get::<GuiWindowState>(owner)
            .unwrap()
            .frame()
            .is_some()
    );
    assert_eq!(
        app.world().get::<GuiTransform>(loaded).unwrap().size,
        Vec2::new(460., 320.)
    );
    assert_eq!(
        app.world().get::<GuiTransform>(loaded).unwrap().position,
        Vec2::new(20., 30.)
    );
    app.world_mut()
        .get_mut::<FairyGuiWindow>(owner)
        .unwrap()
        .asset = None;
    assert!(app.world_mut().gui_mut(owner).is_none());
    app.update();
    let replacement = view(&app, owner);
    assert!(app.world().get_entity(loaded).is_err());
    assert_ne!(replacement, loaded);
    assert!(
        app.world()
            .get::<GuiWindowState>(owner)
            .unwrap()
            .frame()
            .is_none()
    );
    app.world_mut()
        .get_mut::<FairyGuiWindow>(owner)
        .unwrap()
        .item_name = "IgnoredForEmptyWindows".into();
    app.update();
    assert_eq!(view(&app, owner), replacement);
    assert_eq!(app.world().non_send::<GuiRuntime>().window_count(), 1);
}

#[test]
fn empty_window_accepts_a_retained_content_root_and_tracks_its_size_relation() {
    let (mut app, asset) = app(true);
    let owner = app.world_mut().spawn(FairyGuiWindow::empty()).id();
    let content = app
        .world_mut()
        .spawn(GuiView::from_package(asset, "WindowA"))
        .id();
    app.update();
    let mut state = SystemState::<GuiMut>::new(app.world_mut());
    assert!(
        state
            .get_mut(app.world_mut())
            .unwrap()
            .set_window_content(owner, Some(content))
    );
    state.apply(app.world_mut());
    app.update();
    let content_view = app.world().get::<GuiReady>(content).unwrap().0;
    let native_content = app.world().get::<GObjectRef>(content_view).unwrap().0;
    let state = app.world().get::<GuiWindowState>(owner).unwrap();
    assert_eq!(state.content(), Some(content_view));
    assert!(state.close_button().is_some());
    assert!(state.drag_area().is_some());
    assert_eq!(
        app.world().get::<ChildOf>(content_view).unwrap().parent(),
        state.view()
    );
    app.world_mut()
        .get_mut::<FairyGuiWindow>(owner)
        .unwrap()
        .size = Some(Vec2::new(700., 450.));
    app.update();
    assert_eq!(
        app.world()
            .non_send::<GuiRuntime>()
            .store()
            .size_of(native_content),
        Some(Size::new(700., 450.))
    );
}

#[test]
fn empty_window_wait_resolves_registered_urls_and_recovers_after_late_registration() {
    let (mut app, asset) = app(true);
    let mut source = FairyGuiWindow::empty().with_size(Vec2::new(420., 300.));
    source.modal_wait = Some("ui://Basics/PopupMenu".into());
    source.modal_wait_request = Some(7);
    let owner = app.world_mut().spawn(source).id();
    app.update();
    assert!(
        app.world()
            .get::<GuiWindowState>(owner)
            .unwrap()
            .modal_wait_pane()
            .is_none()
    );
    let package = app
        .world()
        .resource::<Assets<FuiAsset>>()
        .get(&asset)
        .unwrap()
        .package
        .clone();
    app.world_mut()
        .non_send_mut::<GuiRuntime>()
        .register_package(asset, &package);
    app.update();
    let state = app.world().get::<GuiWindowState>(owner).unwrap();
    assert!(state.is_modal_waiting());
    assert!(state.modal_wait_error().is_none());
    let pane = state.modal_wait_pane().unwrap();
    assert_eq!(
        app.world().get::<GuiTransform>(pane).unwrap().size,
        Vec2::new(420., 300.)
    );
    app.world_mut()
        .get_mut::<FairyGuiWindow>(owner)
        .unwrap()
        .close_modal_wait(7);
    app.update();
    assert!(!app.world().get::<GuiDisplay>(pane).unwrap().on_stage());
    app.world_mut().despawn(owner);
    app.update();
    assert!(app.world().get_entity(pane).is_err());
}

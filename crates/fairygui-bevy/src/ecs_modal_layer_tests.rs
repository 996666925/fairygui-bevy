use super::*;
use crate::{GuiConfig, GuiGraph, GuiModalLayer, GuiPopupState, GuiSortingOrder};

fn layer(app: &mut App) -> Entity {
    app.world_mut()
        .query_filtered::<Entity, With<GuiModalLayer>>()
        .single(app.world())
        .unwrap()
}
fn native_layer(app: &App) -> GObjectId {
    app.world()
        .non_send::<GuiRuntime>()
        .root
        .as_ref()
        .unwrap()
        .modal_layer()
        .unwrap()
}
fn modal(app: &mut App, asset: Handle<FuiAsset>) -> Entity {
    let mut source = FairyGuiWindow::new(asset, "WindowA");
    source.modal = true;
    let owner = app.world_mut().spawn(source).id();
    app.update();
    owner
}

#[test]
fn modal_backdrop_exists_with_first_window_and_reuses_one_view_across_the_stack() {
    let (mut app, asset) = app(true);
    let first = modal(&mut app, asset.clone());
    let backdrop = layer(&mut app);
    let backdrop_object = native_layer(&app);
    let window_view = app.world().get::<GuiWindowState>(first).unwrap().view();
    assert_eq!(
        app.world().get::<Visibility>(backdrop),
        Some(&Visibility::Inherited)
    );
    assert_eq!(
        app.world().get::<GuiGraph>(backdrop).unwrap().fill_color,
        Color::srgba(33. / 255., 33. / 255., 33. / 255., 0.2)
    );
    assert_eq!(
        app.world().get::<GuiTransform>(backdrop).unwrap().size,
        Vec2::new(1280., 720.)
    );
    assert!(
        app.world().get::<ZIndex>(backdrop).unwrap().0
            < app.world().get::<ZIndex>(window_view).unwrap().0
    );
    assert!(app.world().resource::<GuiPopupState>().stack().is_empty());
    let second = modal(&mut app, asset);
    assert_eq!(layer(&mut app), backdrop);
    let second_object = object(&app, second);
    let first_object = object(&app, first);
    let runtime = app.world().non_send::<GuiRuntime>();
    let root = runtime.root_container().unwrap();
    assert_eq!(
        runtime.store().object(root).unwrap().children(),
        [first_object, backdrop_object, second_object]
    );
    visible(&mut app, second, false);
    app.update();
    assert_eq!(layer(&mut app), backdrop);
    let runtime = app.world().non_send::<GuiRuntime>();
    assert_eq!(
        runtime.store().object(root).unwrap().children(),
        [backdrop_object, first_object]
    );
    visible(&mut app, first, false);
    app.update();
    assert_eq!(
        app.world().get::<Visibility>(backdrop),
        Some(&Visibility::Hidden)
    );
    assert!(app.world().get::<ChildOf>(backdrop).is_none());
    visible(&mut app, first, true);
    app.update();
    assert_eq!(layer(&mut app), backdrop);
    assert_eq!(
        app.world().get::<Visibility>(backdrop),
        Some(&Visibility::Inherited)
    );
}

#[test]
fn modality_changes_attach_detach_and_resize_retained_backdrop() {
    let (mut app, asset) = app(true);
    let owner = app
        .world_mut()
        .spawn(FairyGuiWindow::new(asset, "WindowA"))
        .id();
    app.update();
    assert!(
        app.world()
            .non_send::<GuiRuntime>()
            .root
            .as_ref()
            .unwrap()
            .modal_layer()
            .is_none()
    );
    app.world_mut()
        .get_mut::<FairyGuiWindow>(owner)
        .unwrap()
        .modal = true;
    app.update();
    let backdrop = layer(&mut app);
    app.world_mut()
        .get_mut::<FairyGuiWindow>(owner)
        .unwrap()
        .modal = false;
    app.update();
    assert_eq!(
        app.world().get::<Visibility>(backdrop),
        Some(&Visibility::Hidden)
    );
    app.world_mut()
        .non_send_mut::<GuiRuntime>()
        .set_root_size(fairygui_core::Size::new(900., 400.));
    app.update();
    assert_eq!(
        app.world().get::<GuiTransform>(backdrop).unwrap().size,
        Vec2::new(900., 400.)
    );
    app.world_mut()
        .get_mut::<FairyGuiWindow>(owner)
        .unwrap()
        .modal = true;
    app.update();
    assert_eq!(layer(&mut app), backdrop);
    assert_eq!(
        app.world().get::<Visibility>(backdrop),
        Some(&Visibility::Inherited)
    );
    app.world_mut().despawn(owner);
    app.update();
    assert_eq!(
        app.world().get::<Visibility>(backdrop),
        Some(&Visibility::Hidden)
    );
}

#[test]
fn backdrop_captures_stage_defaults_and_accepts_live_graph_edits() {
    let (mut app, asset) = app(true);
    let initial = fairygui_core::color::Color::new(0.1, 0.2, 0.7, 0.4);
    app.world_mut()
        .resource_mut::<GuiConfig>()
        .root
        .modal_layer_color = initial;
    let ordinary = app
        .world_mut()
        .spawn(FairyGuiWindow::new(asset.clone(), "WindowA"))
        .id();
    app.update();
    app.world_mut()
        .resource_mut::<GuiConfig>()
        .root
        .modal_layer_color = fairygui_core::color::Color::WHITE;
    let owner = modal(&mut app, asset);
    let backdrop = layer(&mut app);
    assert_eq!(
        app.world().get::<GuiGraph>(backdrop).unwrap().fill_color,
        Color::srgba(0.1, 0.2, 0.7, 0.4)
    );
    let edited = Color::srgba(0.3, 0.4, 0.2, 0.5);
    app.world_mut()
        .get_mut::<GuiGraph>(backdrop)
        .unwrap()
        .fill_color = edited;
    app.update();
    visible(&mut app, owner, false);
    app.update();
    visible(&mut app, owner, true);
    app.update();
    assert_eq!(
        app.world().get::<GuiGraph>(backdrop).unwrap().fill_color,
        edited
    );
    assert!(
        app.world()
            .get::<GuiWindowState>(ordinary)
            .unwrap()
            .is_showing()
    );
}

#[test]
fn modal_input_boundary_tracks_actual_sorted_window_order() {
    let (mut app, asset) = app(true);
    let first = modal(&mut app, asset.clone());
    let second = modal(&mut app, asset);
    let first_view = app.world().get::<GuiWindowState>(first).unwrap().view();
    app.world_mut()
        .entity_mut(first_view)
        .insert(GuiSortingOrder(20));
    app.update();
    let runtime = app.world().non_send::<GuiRuntime>();
    assert_eq!(
        runtime.root.as_ref().unwrap().top_modal(),
        Some(object(&app, first))
    );
    assert!(runtime.is_in_top_modal(object(&app, first)));
    assert!(!runtime.is_in_top_modal(object(&app, second)));
}

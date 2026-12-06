use super::*;
use crate::GuiConfig;

fn default_template(app: &mut App, template: &str) {
    app.world_mut()
        .resource_mut::<GuiConfig>()
        .window_modal_wait = Some(template.into());
}
fn state(app: &App, owner: Entity) -> &GuiWindowState {
    app.world().get::<GuiWindowState>(owner).unwrap()
}

#[test]
fn global_wait_template_is_read_lazily_and_created_panes_are_retained() {
    let (mut app, asset) = app(true);
    default_template(&mut app, "MissingBeforeFirstWait");
    let first = app
        .world_mut()
        .spawn(FairyGuiWindow::new(asset.clone(), "WindowA"))
        .id();
    let second = app
        .world_mut()
        .spawn(FairyGuiWindow::new(asset, "WindowB"))
        .id();
    app.update();
    assert!(state(&app, first).modal_wait_pane().is_none());
    assert!(state(&app, first).modal_wait_error().is_none());
    default_template(&mut app, "PopupMenu");
    wait(&mut app, first, 1);
    app.update();
    let pane = state(&app, first).modal_wait_pane().unwrap();
    assert!(state(&app, first).is_modal_waiting());
    assert!(state(&app, first).modal_wait_error().is_none());
    close_wait(&mut app, first, 1);
    app.update();
    assert!(!state(&app, first).is_modal_waiting());

    default_template(&mut app, "MissingAfterCreation");
    wait(&mut app, first, 2);
    wait(&mut app, second, 3);
    app.update();
    assert_eq!(state(&app, first).modal_wait_pane(), Some(pane));
    assert!(state(&app, first).modal_wait_error().is_none());
    assert_eq!(
        state(&app, second).modal_wait_error(),
        Some("MissingAfterCreation")
    );
    assert!(state(&app, second).modal_wait_pane().is_none());
    default_template(&mut app, "PopupMenu");
    app.update();
    let second_pane = state(&app, second).modal_wait_pane().unwrap();
    assert_ne!(second_pane, pane);
    assert_eq!(state(&app, second).modal_wait_request(), 3);
    assert!(state(&app, second).modal_wait_error().is_none());
    app.world_mut().despawn(first);
    app.world_mut().despawn(second);
    app.update();
    assert!(app.world().get_entity(pane).is_err());
    assert!(app.world().get_entity(second_pane).is_err());
}

#[test]
fn local_override_takes_priority_and_reset_inherits_current_global_template() {
    let (mut app, asset) = app(true);
    default_template(&mut app, "PopupMenu");
    let mut source = FairyGuiWindow::new(asset, "WindowA");
    source.modal_wait = Some("MissingLocal".into());
    source.modal_wait_request = Some(7);
    let owner = app.world_mut().spawn(source).id();
    app.update();
    assert_eq!(state(&app, owner).modal_wait_error(), Some("MissingLocal"));
    default_template(&mut app, "PopupMenu");
    app.update();
    assert_eq!(state(&app, owner).modal_wait_error(), Some("MissingLocal"));
    app.world_mut()
        .get_mut::<FairyGuiWindow>(owner)
        .unwrap()
        .modal_wait = None;
    app.update();
    let inherited = state(&app, owner).modal_wait_pane().unwrap();
    assert!(state(&app, owner).modal_wait_error().is_none());
    default_template(&mut app, "MissingGlobal");
    app.world_mut()
        .get_mut::<FairyGuiWindow>(owner)
        .unwrap()
        .modal_wait = Some("PopupMenu".into());
    app.update();
    let local = state(&app, owner).modal_wait_pane().unwrap();
    assert_ne!(local, inherited);
    assert!(app.world().get_entity(inherited).is_err());
    app.world_mut()
        .get_mut::<FairyGuiWindow>(owner)
        .unwrap()
        .modal_wait = None;
    app.update();
    assert!(app.world().get_entity(local).is_err());
    assert_eq!(state(&app, owner).modal_wait_error(), Some("MissingGlobal"));
    assert_eq!(state(&app, owner).modal_wait_request(), 7);
}

#[test]
fn inherited_cross_package_template_retries_after_registration_without_rebuilding_window() {
    let (mut app, asset) = app(false);
    default_template(&mut app, "ui://ModalWaiting/WindowModalWaiting");
    let mut source = FairyGuiWindow::new(asset.clone(), "WindowA");
    source.modal_wait_request = Some(5);
    let owner = app.world_mut().spawn(source).id();
    app.update();
    assert!(app.world().get::<GuiWindowState>(owner).is_none());
    load(&mut app, &asset);
    app.update();
    let view = state(&app, owner).view();
    assert_eq!(
        state(&app, owner).modal_wait_error(),
        Some("ui://ModalWaiting/WindowModalWaiting")
    );
    let package = FuiPackage::parse(
        "ModalWaiting",
        include_bytes!("../../fairygui-demo/assets/ui/ModalWaiting.fui"),
    )
    .unwrap();
    let foreign = app
        .world_mut()
        .resource_mut::<Assets<FuiAsset>>()
        .add(FuiAsset {
            package: package.clone(),
            res_key: "ui/ModalWaiting".into(),
        });
    app.world_mut()
        .non_send_mut::<GuiRuntime>()
        .register_package(foreign, &package);
    wait(&mut app, owner, 5);
    app.update();
    let pane = state(&app, owner).modal_wait_pane().unwrap();
    let pane_object = app.world().get::<GObjectRef>(pane).unwrap().0;
    assert_eq!(state(&app, owner).view(), view);
    assert!(state(&app, owner).modal_wait_error().is_none());
    assert_eq!(
        app.world()
            .non_send::<GuiRuntime>()
            .store()
            .object(pane_object)
            .unwrap()
            .source_package_id(),
        Some(package.id())
    );
    assert!(
        !app.world_mut()
            .get_mut::<FairyGuiWindow>(owner)
            .unwrap()
            .close_modal_wait(4)
    );
    assert!(
        app.world_mut()
            .get_mut::<FairyGuiWindow>(owner)
            .unwrap()
            .close_modal_wait(5)
    );
    app.update();
    assert!(!state(&app, owner).is_modal_waiting());
    assert_eq!(state(&app, owner).modal_wait_pane(), Some(pane));
}

#[test]
fn adding_a_global_template_materializes_an_existing_unconfigured_request() {
    let (mut app, asset) = app(true);
    let mut source = FairyGuiWindow::new(asset, "WindowA");
    source.modal_wait_request = Some(9);
    let owner = app.world_mut().spawn(source).id();
    app.update();
    assert!(state(&app, owner).is_modal_waiting());
    assert!(state(&app, owner).modal_wait_pane().is_none());
    default_template(&mut app, "PopupMenu");
    app.update();
    assert!(state(&app, owner).modal_wait_pane().is_some());
    assert_eq!(state(&app, owner).modal_wait_request(), 9);
}

#[test]
fn removing_an_unresolved_global_template_clears_error_and_keeps_request() {
    let (mut app, asset) = app(true);
    default_template(&mut app, "MissingPane");
    let mut source = FairyGuiWindow::new(asset, "WindowA");
    source.modal_wait_request = Some(11);
    let owner = app.world_mut().spawn(source).id();
    app.update();
    assert_eq!(state(&app, owner).modal_wait_error(), Some("MissingPane"));
    app.world_mut()
        .resource_mut::<GuiConfig>()
        .window_modal_wait = None;
    app.update();
    assert!(state(&app, owner).modal_wait_error().is_none());
    assert!(state(&app, owner).modal_wait_pane().is_none());
    assert!(state(&app, owner).is_modal_waiting());
    assert_eq!(state(&app, owner).modal_wait_request(), 11);
}

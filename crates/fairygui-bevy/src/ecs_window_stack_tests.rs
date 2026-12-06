use super::*;
use crate::{GuiModalLayer, GuiPopup, GuiPopupState, GuiWindowHide};

#[derive(Resource, Default)]
struct Hidden(Vec<GObjectId>);
fn with_gui<T: 'static>(app: &mut App, call: impl FnOnce(&mut crate::GuiMut) -> T) -> T {
    let mut query = SystemState::<crate::GuiMut>::new(app.world_mut());
    call(&mut query.get_mut(app.world_mut()).unwrap())
}
fn top(app: &mut App) -> Option<Entity> {
    SystemState::<GuiQuery>::new(app.world_mut())
        .get(app.world())
        .unwrap()
        .top_window()
}
fn view(app: &App, owner: Entity) -> Entity {
    app.world().get::<GuiWindowState>(owner).unwrap().view()
}
fn spawn(app: &mut App, asset: Handle<FuiAsset>, modal: bool) -> Entity {
    let mut source = FairyGuiWindow::new(asset, "WindowA");
    source.modal = modal;
    source.modal_wait = Some("PopupMenu".into());
    source.modal_wait_request = Some(5);
    let owner = app.world_mut().spawn(source).id();
    app.update();
    owner
}

#[test]
fn top_window_skips_popups_and_follows_live_sorted_order() {
    let (mut app, asset) = app(true);
    assert_eq!(top(&mut app), None);
    assert_eq!(with_gui(&mut app, |gui| gui.top_window()), None);
    let first = spawn(&mut app, asset.clone(), false);
    let second = spawn(&mut app, asset, false);
    assert_eq!(top(&mut app), Some(view(&app, second)));
    let popup = {
        let mut runtime = app.world_mut().non_send_mut::<GuiRuntime>();
        let popup = runtime.store_mut().create(crate::ObjectType::Component);
        runtime.show_popup(popup, fairygui_core::Point::ZERO);
        popup
    };
    app.update();
    let state = app.world().get::<GuiWindowState>(second).unwrap();
    assert!(!state.is_top());
    assert!(state.is_top_window());
    assert_eq!(
        with_gui(&mut app, |gui| gui.top_window()),
        Some(view(&app, second))
    );
    app.world_mut()
        .gui_mut(first)
        .unwrap()
        .set_sorting_order(20);
    assert_eq!(
        with_gui(&mut app, |gui| gui.top_window()),
        Some(view(&app, first))
    );
    app.update();
    assert_eq!(top(&mut app), Some(view(&app, first)));
    assert!(
        !app.world()
            .get::<GuiWindowState>(second)
            .unwrap()
            .is_top_window()
    );
    assert!(app.world().non_send::<GuiRuntime>().store().contains(popup));
}

#[test]
fn bulk_hide_preserves_modals_popups_wait_panes_and_window_views() {
    let (mut app, asset) = app(true);
    app.init_resource::<Hidden>().add_observer(
        |event: On<GuiWindowHide>, mut log: ResMut<Hidden>| {
            if !event.event.bubbling {
                log.0.push(event.event.target);
            }
        },
    );
    let first = spawn(&mut app, asset.clone(), false);
    let modal = spawn(&mut app, asset.clone(), true);
    let second = spawn(&mut app, asset.clone(), false);
    let ids = [first, modal, second].map(|owner| object(&app, owner));
    let views = [first, modal, second].map(|owner| view(&app, owner));
    let panes = [first, modal, second].map(|owner| {
        app.world()
            .get::<GuiWindowState>(owner)
            .unwrap()
            .modal_wait_pane()
            .unwrap()
    });
    let popup = {
        let mut runtime = app.world_mut().non_send_mut::<GuiRuntime>();
        let popup = runtime.store_mut().create(crate::ObjectType::Component);
        runtime.show_popup(popup, fairygui_core::Point::ZERO);
        popup
    };
    assert_eq!(with_gui(&mut app, |gui| gui.hide_non_modal_windows()), 2);
    assert_eq!(with_gui(&mut app, |gui| gui.top_window()), Some(views[1]));
    assert_eq!(with_gui(&mut app, |gui| gui.hide_non_modal_windows()), 0);
    app.update();
    app.update();
    assert_eq!(app.world().resource::<Hidden>().0, [ids[0], ids[2]]);
    for (index, owner) in [first, modal, second].into_iter().enumerate() {
        let source = app.world().get::<FairyGuiWindow>(owner).unwrap();
        assert_eq!(source.visible, index == 1);
        assert_eq!(source.modal_wait_request, (index == 1).then_some(5));
        assert_eq!(view(&app, owner), views[index]);
        assert!(app.world().get_entity(panes[index]).is_ok());
    }
    assert_eq!(top(&mut app), Some(views[1]));
    assert_eq!(with_gui(&mut app, |gui| gui.hide_all_windows()), 1);
    assert_eq!(with_gui(&mut app, |gui| gui.hide_all_windows()), 0);
    assert_eq!(with_gui(&mut app, |gui| gui.top_window()), None);
    app.update();
    app.update();
    assert_eq!(top(&mut app), None);
    assert_eq!(app.world().resource::<Hidden>().0, [ids[0], ids[2], ids[1]]);
    let mut layers = app
        .world_mut()
        .query_filtered::<&Visibility, With<GuiModalLayer>>();
    assert_eq!(layers.single(app.world()).unwrap(), &Visibility::Hidden);
    assert_eq!(app.world().non_send::<GuiRuntime>().popup_stack(), [popup]);
    assert_eq!(app.world().resource::<GuiPopupState>().stack().len(), 1);
    for (index, owner) in [first, modal, second].into_iter().enumerate() {
        assert!(app.world_mut().gui_mut(owner).unwrap().show_window());
        app.update();
        assert_eq!(view(&app, owner), views[index]);
        assert_eq!(top(&mut app), Some(views[index]));
    }
    assert_eq!(with_gui(&mut app, |gui| gui.hide_all_windows()), 3);
}

#[test]
fn bulk_hide_only_affects_attached_windows_and_leaves_pending_requests_intact() {
    let (mut app, asset) = app(false);
    let mut source = FairyGuiWindow::new(asset.clone(), "WindowA");
    source.modal_wait_request = Some(3);
    let owner = app.world_mut().spawn(source).id();
    app.update();
    assert_eq!(with_gui(&mut app, |gui| gui.hide_all_windows()), 0);
    assert!(app.world().get::<FairyGuiWindow>(owner).unwrap().visible);
    assert_eq!(
        app.world()
            .get::<FairyGuiWindow>(owner)
            .unwrap()
            .modal_wait_request,
        Some(3)
    );
    load(&mut app, &asset);
    app.update();
    assert_eq!(top(&mut app), Some(view(&app, owner)));
    assert_eq!(with_gui(&mut app, |gui| gui.hide_all_windows()), 1);
    app.update();
    assert!(!app.world().get::<FairyGuiWindow>(owner).unwrap().visible);
    assert_eq!(
        app.world()
            .get::<FairyGuiWindow>(owner)
            .unwrap()
            .modal_wait_request,
        None
    );
    // Popup-only hide is independent of these window operations.
    app.world_mut()
        .run_system_once(|mut popups: GuiPopup| popups.hide_all())
        .unwrap();
}

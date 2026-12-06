use super::*;
use crate::{GuiWindowHide, GuiWindowShown};

#[derive(Resource, Default)]
struct Events(Vec<&'static str>);

fn scene() -> (App, Entity, Entity) {
    let (mut app, asset) = app(true);
    app.init_resource::<Events>()
        .add_observer(|event: On<GuiWindowShown>, mut log: ResMut<Events>| {
            if !event.event.bubbling {
                log.0.push("shown");
            }
        })
        .add_observer(|event: On<GuiWindowHide>, mut log: ResMut<Events>| {
            if !event.event.bubbling {
                log.0.push("hide");
            }
        });
    let first = app
        .world_mut()
        .spawn(FairyGuiWindow::new(asset.clone(), "WindowA"))
        .id();
    app.update();
    let second = app
        .world_mut()
        .spawn(FairyGuiWindow::new(asset, "WindowB"))
        .id();
    app.update();
    app.update();
    app.world_mut().resource_mut::<Events>().0.clear();
    (app, first, second)
}
fn top(app: &App, entity: Entity) -> bool {
    app.world().get::<GuiWindowState>(entity).unwrap().is_top()
}
fn order(app: &App) -> Vec<GObjectId> {
    app.world()
        .non_send::<GuiRuntime>()
        .root
        .as_ref()
        .unwrap()
        .popups()
        .collect()
}

#[test]
fn show_and_toggle_use_topmost_state_preserve_views_and_emit_only_lifecycle_changes() {
    let (mut app, first, second) = scene();
    let view = app.world().get::<GuiWindowState>(first).unwrap().view();
    assert!(!top(&app, first) && top(&app, second));
    assert!(app.world_mut().gui_mut(first).unwrap().show_window());
    app.update();
    assert!(top(&app, first) && !top(&app, second));
    assert_eq!(
        app.world().get::<GuiWindowState>(view).unwrap().is_top(),
        true
    );
    assert_eq!(order(&app), [object(&app, second), object(&app, first)]);
    assert!(app.world().resource::<Events>().0.is_empty());
    assert!(app.world_mut().gui_mut(first).unwrap().show_window());
    app.update();
    assert_eq!(order(&app).len(), 2);
    assert!(app.world().resource::<Events>().0.is_empty());

    assert!(app.world_mut().gui_mut(view).unwrap().toggle_window());
    app.update();
    app.update();
    assert!(!app.world().get::<FairyGuiWindow>(first).unwrap().visible);
    assert!(!top(&app, first));
    assert_eq!(app.world().resource::<Events>().0, ["hide"]);
    assert!(app.world_mut().gui_mut(first).unwrap().toggle_window());
    app.update();
    app.update();
    assert!(app.world().get::<FairyGuiWindow>(first).unwrap().visible);
    assert!(top(&app, first));
    assert_eq!(app.world().resource::<Events>().0, ["hide", "shown"]);
    assert_eq!(
        app.world().get::<GuiWindowState>(first).unwrap().view(),
        view
    );

    assert!(app.world_mut().gui_mut(second).unwrap().toggle_window());
    app.update();
    assert!(top(&app, second));
    assert_eq!(app.world().resource::<Events>().0, ["hide", "shown"]);
    let unrelated = app.world_mut().spawn_empty().id();
    assert!(app.world_mut().gui_mut(unrelated).is_none());
}

#[test]
fn showing_corrects_offscreen_positions_and_keeps_partly_visible_positions() {
    let (mut app, first, _) = scene();
    let view = app.world().get::<GuiWindowState>(first).unwrap().view();
    let size = app.world().get::<GuiTransform>(view).unwrap().size;
    // Direct edits run after initial creation; a later show applies correction
    // to that requested position using the current stage size (1280 x 720).
    app.world_mut()
        .gui_mut(first)
        .unwrap()
        .set_position(Vec2::new(1400., -size.y - 1.));
    app.world_mut().gui_mut(first).unwrap().show_window();
    app.update();
    assert_eq!(
        app.world().get::<GuiTransform>(view).unwrap().position,
        Vec2::new(1280. - size.x, 0.)
    );
    let partial = Vec2::new(-size.x + 1., 719.);
    app.world_mut()
        .gui_mut(first)
        .unwrap()
        .set_position(partial);
    app.world_mut().gui_mut(first).unwrap().show_window();
    app.update();
    assert_eq!(
        app.world().get::<GuiTransform>(view).unwrap().position,
        partial
    );
    assert!(app.world().resource::<Events>().0.is_empty());
    // The visible component path uses the same show behavior when reopening.
    visible(&mut app, first, false);
    app.update();
    app.update();
    app.world_mut()
        .gui_mut(first)
        .unwrap()
        .set_position(Vec2::splat(2000.));
    visible(&mut app, first, true);
    app.update();
    app.update();
    assert_eq!(
        app.world().get::<GuiTransform>(view).unwrap().position,
        Vec2::new(1280. - size.x, 720. - size.y)
    );
    assert_eq!(app.world().resource::<Events>().0, ["hide", "shown"]);
}

#[test]
fn explicit_show_and_toggle_raise_above_popups_without_destroying_them() {
    let (mut app, first, second) = scene();
    let popup = {
        let mut runtime = app.world_mut().non_send_mut::<GuiRuntime>();
        let popup = runtime
            .store_mut()
            .create(fairygui_core::package::ObjectType::Component);
        runtime.show_popup(popup, fairygui_core::Point::ZERO);
        popup
    };
    app.update();
    assert!(!top(&app, first) && !top(&app, second));
    app.world_mut().gui_mut(first).unwrap().show_window();
    app.update();
    assert_eq!(
        order(&app),
        [object(&app, second), popup, object(&app, first)]
    );
    assert!(top(&app, first));
    app.world_mut().gui_mut(second).unwrap().toggle_window();
    app.update();
    assert_eq!(
        order(&app),
        [popup, object(&app, first), object(&app, second)]
    );
    assert!(top(&app, second));
    assert!(app.world().resource::<Events>().0.is_empty());
    assert!(app.world().non_send::<GuiRuntime>().store().contains(popup));
}

//! Asset-free window hosting a retained package pane, using actual UI picking.
use super::*;
#[derive(Resource, Default)]
struct State {
    step: u8,
    frame: u32,
    since: u32,
    owner: Option<Entity>,
    pane: Option<Entity>,
    view: Option<Entity>,
    pane_view: Option<Entity>,
    cursor: Option<Vec2>,
    initial: Vec2,
}
pub(super) fn install(app: &mut App) {
    app.init_resource::<State>().add_systems(
        PreUpdate,
        drive
            .after(InputSystems)
            .before(UiSystems::Focus)
            .before(PickingSystems::ProcessInput),
    );
}
fn point(
    entity: Entity,
    nodes: &Query<(&ComputedNode, &UiGlobalTransform)>,
    factor: f32,
    title: bool,
) -> Vec2 {
    let (node, transform) = nodes.get(entity).unwrap();
    let local = if title {
        node.content_box().min + Vec2::new(40., 16.) / node.inverse_scale_factor()
    } else {
        Vec2::ZERO
    };
    transform.transform_point2(local) / factor
}
#[allow(clippy::too_many_arguments)]
fn drive(
    mut state: ResMut<State>,
    demo: Res<Demo>,
    gui: GuiQuery,
    states: Query<&GuiWindowState>,
    existing: Query<()>,
    nodes: Query<(&ComputedNode, &UiGlobalTransform)>,
    assets: Res<AssetServer>,
    mut windows: Query<(Entity, &mut Window)>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut pointers: MessageWriter<PointerInput>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    time: Res<Time<bevy::time::Real>>,
    mut edit: ParamSet<(Query<&mut FairyGuiWindow>, GuiMut)>,
) {
    state.frame += 1;
    assert!(
        time.elapsed_secs_f64() < 60.,
        "empty window smoke timeout at {}",
        state.step
    );
    let Ok((host, mut window)) = windows.single_mut() else {
        return;
    };
    window.focused = true;
    let factor = window.scale_factor();
    let elapsed = state.frame - state.since;
    let mut next = false;
    match state.step {
        0 => {
            let Some(menu) = demo.menu_owner.filter(|&owner| gui.view(owner).is_some()) else {
                return;
            };
            edit.p1().get_mut(menu).unwrap().set_visible(false);
            let mut source = FairyGuiWindow::empty()
                .with_size(Vec2::new(320., 240.))
                .with_position(Vec2::new(160., 100.));
            source.visible = false;
            source.modal = true;
            state.owner = Some(commands.spawn(source).id());
            let mut pane = GuiView::from_package(assets.load("ui/Basics.fui"), "WindowA");
            pane.active = false;
            state.pane = Some(commands.spawn(pane).id());
            next = true;
        }
        1 if elapsed >= 20 && state.pane.and_then(|pane| gui.view(pane)).is_some() => {
            let owner = state.owner.unwrap();
            let window = states.get(owner).unwrap();
            assert!(edit.p0().get(owner).unwrap().asset.is_none());
            assert!(window.frame().is_none());
            assert_eq!(
                gui.transform(owner).unwrap().position(),
                Vec2::new(160., 100.)
            );
            state.view = Some(window.view());
            state.pane_view = gui.view(state.pane.unwrap());
            assert!(edit.p1().set_window_content(owner, state.pane));
            edit.p0().get_mut(owner).unwrap().visible = true;
            assert!(edit.p1().get_mut(owner).unwrap().center_window(false));
            next = true;
        }
        2 if elapsed >= 15 => {
            let owner = state.owner.unwrap();
            let window = states.get(owner).unwrap();
            assert!(window.is_showing() && window.is_modal());
            assert_eq!(window.view(), state.view.unwrap());
            assert_eq!(window.content(), state.pane_view);
            let close = window.close_button().unwrap();
            let title = window.drag_area().unwrap();
            let area = window.content_area();
            // Exercise the entity APIs on a live retained window before the
            // physical drag/close sequence below.
            assert!(edit.p1().set_window_close_button(owner, None));
            assert!(edit.p1().set_window_close_button(owner, Some(close)));
            assert!(edit.p1().set_window_drag_area(owner, None));
            assert!(edit.p1().set_window_drag_area(owner, Some(title)));
            assert!(edit.p1().set_window_content_area(owner, None));
            assert!(edit.p1().set_window_content_area(owner, area));
            state.initial = gui.transform(owner).unwrap().position();
            state.cursor = Some(point(window.drag_area().unwrap(), &nodes, factor, true));
            next = true;
        }
        3 if elapsed >= 4 => {
            mouse.press(MouseButton::Left);
            next = true;
        }
        4 if elapsed >= 4 => {
            *state.cursor.as_mut().unwrap() += Vec2::new(60., 30.);
            next = true;
        }
        5 if elapsed >= 4 => {
            assert!(states.get(state.owner.unwrap()).unwrap().is_dragging());
            assert_eq!(
                gui.transform(state.owner.unwrap()).unwrap().position(),
                state.initial
            );
            *state.cursor.as_mut().unwrap() += Vec2::new(70., 35.);
            next = true;
        }
        6 if elapsed >= 8 => {
            assert!(
                (gui.transform(state.owner.unwrap()).unwrap().position() - state.initial).length()
                    > 40.
            );
            mouse.release(MouseButton::Left);
            let owner = state.owner.unwrap();
            edit.p0().get_mut(owner).unwrap().size = Some(Vec2::new(600., 400.));
            next = true;
        }
        7 if elapsed >= 8 => {
            let owner = state.owner.unwrap();
            assert_eq!(gui.transform(owner).unwrap().size(), Vec2::new(600., 400.));
            assert_eq!(
                gui.transform(state.pane.unwrap()).unwrap().size(),
                Vec2::new(600., 400.)
            );
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk("target/fairygui-demo-empty-window.png"));
            state.cursor = Some(point(
                states.get(owner).unwrap().close_button().unwrap(),
                &nodes,
                window.scale_factor(),
                false,
            ));
            next = true;
        }
        8 if elapsed >= 4 => {
            mouse.press(MouseButton::Left);
            next = true;
        }
        9 if elapsed >= 4 => {
            mouse.release(MouseButton::Left);
            next = true;
        }
        10 if elapsed >= 8 => {
            let owner = state.owner.unwrap();
            assert!(!states.get(owner).unwrap().is_showing());
            assert!(!edit.p0().get(owner).unwrap().visible);
            assert!(edit.p1().set_window_content(owner, None));
            next = true;
        }
        11 if elapsed >= 4 => {
            let owner = state.owner.unwrap();
            assert!(states.get(owner).unwrap().content().is_none());
            assert!(!gui.display(state.pane.unwrap()).unwrap().on_stage());
            assert!(edit.p1().set_window_content(owner, state.pane));
            edit.p0().get_mut(owner).unwrap().visible = true;
            next = true;
        }
        12 if elapsed >= 8 => {
            let owner = state.owner.unwrap();
            assert!(states.get(owner).unwrap().is_showing());
            assert_eq!(states.get(owner).unwrap().view(), state.view.unwrap());
            assert_eq!(states.get(owner).unwrap().content(), state.pane_view);
            commands.entity(owner).despawn();
            next = true;
        }
        13 if elapsed >= 8 => {
            assert!(!existing.contains(state.view.unwrap()));
            assert!(!existing.contains(state.pane_view.unwrap()));
            commands.entity(state.pane.unwrap()).despawn();
            println!(
                "demo smoke PASSED: empty ECS window, package content adoption, entity part clearing and rebinding, actual title drag and close, resize relations, retained content reuse and disposal"
            );
            exit.write(AppExit::Success);
            next = true;
        }
        _ => {}
    }
    if next {
        state.step += 1;
        state.since = state.frame;
    }
    window.set_cursor_position(state.cursor);
    move_pointer(host, state.cursor, &mut pointers);
}

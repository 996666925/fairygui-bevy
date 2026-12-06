//! Programmatic object movement through real Bevy layout and input routing.
use super::*;

#[derive(Resource, Default)]
struct Seen {
    starts: usize,
    moves: usize,
    ends: usize,
}
#[derive(Resource, Default)]
struct State {
    frame: u32,
    since: u32,
    step: u8,
    owner: Option<Entity>,
    control: Option<Entity>,
    cursor: Option<Vec2>,
    button: Option<bool>,
    origin: Vec2,
    rendered_origin: Vec2,
}
pub(super) fn install(app: &mut App) {
    app.init_resource::<State>()
        .init_resource::<Seen>()
        .add_systems(PreUpdate, inject.after(InputSystems))
        .add_systems(Update, drive.after(GuiSystems::Sync));
}
fn inject(
    mut state: ResMut<State>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut windows: Query<&mut Window>,
) {
    if let Ok(mut window) = windows.single_mut() {
        window.focused = true;
        if let Some(cursor) = state.cursor {
            window.set_cursor_position(Some(cursor));
        }
    }
    if let Some(down) = state.button.take() {
        if down {
            mouse.press(MouseButton::Left);
        } else {
            mouse.release(MouseButton::Left);
        }
    }
}
#[allow(clippy::too_many_arguments)]
fn drive(
    mut state: ResMut<State>,
    seen: Res<Seen>,
    demo: Res<Demo>,
    server: Res<AssetServer>,
    gui: GuiQuery,
    mut access: ParamSet<(GuiMut, GuiObjectDrag, Query<(Entity, &mut Window)>)>,
    nodes: Query<(&ComputedNode, &UiGlobalTransform)>,
    drags: Query<&GuiObjectDragState>,
    input: Res<GuiInputState>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    time: Res<Time<bevy::time::Real>>,
) {
    state.frame += 1;
    assert!(
        time.elapsed_secs_f64() < 90.,
        "object drag smoke timed out at {}",
        state.step
    );
    {
        let mut windows = access.p2();
        let Ok((_, mut window)) = windows.single_mut() else {
            return;
        };
        window.focused = true;
        if let Some(cursor) = state.cursor {
            window.set_cursor_position(Some(cursor));
        }
    }
    let elapsed = state.frame - state.since;
    let mut next = false;
    match state.step {
        0 if state.frame > 20 => {
            let Some(menu) = demo.menu_owner.filter(|&owner| gui.view(owner).is_some()) else {
                return;
            };
            access.p0().get_mut(menu).unwrap().set_visible(false);
            state.owner = Some(
                commands
                    .spawn(
                        FairyGuiRoot::new(server.load("ui/Basics.fui"), "Demo_Drag&Drop")
                            .with_position(Vec2::new(40., 40.)),
                    )
                    .id(),
            );
            next = true;
        }
        1 if elapsed > 15 => {
            let Some(control) = gui.child_by_name(state.owner.unwrap(), "a") else {
                return;
            };
            if nodes
                .get(control)
                .map_or(true, |(node, _)| node.size().min_element() <= 0.)
            {
                return;
            }
            state.control = Some(control);
            commands
                .entity(control)
                .remove::<GuiDraggable>()
                .observe(|_: On<GuiDragStart>, mut seen: ResMut<Seen>| {
                    seen.starts += 1;
                })
                .observe(|_: On<GuiDragMove>, mut seen: ResMut<Seen>| {
                    seen.moves += 1;
                })
                .observe(|_: On<GuiDragEnd>, mut seen: ResMut<Seen>| {
                    seen.ends += 1;
                });
            next = true;
        }
        2 if elapsed > 4 => {
            let control = state.control.unwrap();
            state.origin = gui.transform(control).unwrap().position;
            state.rendered_origin = nodes.get(control).unwrap().1.transform_point2(Vec2::ZERO);
            state.cursor = Some(Vec2::splat(100.));
            access
                .p2()
                .single_mut()
                .unwrap()
                .1
                .set_cursor_position(state.cursor);
            assert!(access.p1().start(control, None));
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk("target/fairygui-object-drag-before.png"));
            next = true;
        }
        3 if elapsed > 5 => {
            state.cursor = Some(Vec2::new(164., 132.));
            next = true;
        }
        4 if elapsed > 6 => {
            let control = state.control.unwrap();
            assert_eq!(
                gui.transform(control).unwrap().position,
                state.origin + Vec2::new(64., 32.)
            );
            let scale = access.p2().single().unwrap().1.scale_factor();
            let rendered = nodes.get(control).unwrap().1.transform_point2(Vec2::ZERO);
            assert!((rendered - state.rendered_origin - Vec2::new(64., 32.) * scale).length() < 1.);
            assert!(drags.get(control).unwrap().is_dragging());
            assert!(input.wants_pointer_input());
            assert_eq!(seen.starts, 0);
            assert_eq!(seen.ends, 0);
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk("target/fairygui-object-drag-after.png"));
            assert!(access.p1().stop(control));
            state.cursor = Some(Vec2::new(264., 132.));
            next = true;
        }
        5 if elapsed > 6 => {
            let control = state.control.unwrap();
            assert_eq!(
                gui.transform(control).unwrap().position,
                state.origin + Vec2::new(64., 32.)
            );
            assert_eq!(seen.ends, 0);
            assert!(access.p1().start(control, None));
            state.button = Some(true);
            next = true;
        }
        6 if elapsed > 3 => {
            state.cursor = Some(Vec2::new(284., 142.));
            next = true;
        }
        7 if elapsed > 6 => {
            assert_eq!(
                gui.transform(state.control.unwrap()).unwrap().position,
                state.origin + Vec2::new(84., 42.)
            );
            state.button = Some(false);
            next = true;
        }
        8 if elapsed > 6 => {
            assert_eq!(seen.starts, 0);
            assert!(seen.moves >= 2);
            assert_eq!(seen.ends, 1);
            assert!(!access.p1().is_dragging(state.control.unwrap()));
            let control = state.control.unwrap();
            state.origin = gui.transform(control).unwrap().position;
            state.rendered_origin = nodes.get(control).unwrap().1.transform_point2(Vec2::ZERO);
            assert!(access.p1().start(control, None));
            next = true;
        }
        9 if elapsed > 4 => {
            let edited = state.origin + Vec2::new(40., 20.);
            access
                .p0()
                .get_mut(state.control.unwrap())
                .unwrap()
                .set_position(edited);
            next = true;
        }
        10 if elapsed > 4 => {
            assert_eq!(
                gui.transform(state.control.unwrap()).unwrap().position,
                state.origin + Vec2::new(40., 20.)
            );
            *state.cursor.as_mut().unwrap() += Vec2::splat(10.);
            next = true;
        }
        11 if elapsed > 6 => {
            let control = state.control.unwrap();
            assert_eq!(
                gui.transform(control).unwrap().position,
                state.origin + Vec2::new(50., 30.)
            );
            let scale = access.p2().single().unwrap().1.scale_factor();
            let rendered = nodes.get(control).unwrap().1.transform_point2(Vec2::ZERO);
            assert!((rendered - state.rendered_origin - Vec2::new(50., 30.) * scale).length() < 1.);
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk("target/fairygui-object-drag-edited.png"));
            assert!(access.p1().stop(control));
            next = true;
        }
        12 if elapsed > 4 => {
            assert_eq!(seen.starts, 0);
            assert_eq!(seen.ends, 1);
            commands.entity(state.owner.unwrap()).despawn();
            next = true;
        }
        13 if elapsed > 4 => {
            assert!(gui.view(state.owner.unwrap()).is_none());
            println!(
                "demo smoke PASSED: explicit object drag without GuiDraggable, Bevy layout movement, live position edits, input ownership, silent stop, mouse release and cleanup"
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
}

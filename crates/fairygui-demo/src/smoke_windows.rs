//! Actual window close picking, retained reopen, drag, modality and disposal.
use super::*;
use crate::ui::basics::{WindowA, WindowB};

#[derive(Resource, Default)]
struct State {
    step: u8,
    frame: u32,
    since: u32,
    owners: Vec<Entity>,
    views: Vec<Entity>,
    cursor: Option<Vec2>,
    initial: Vec2,
    backdrop: Option<Entity>,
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
    header: bool,
) -> Vec2 {
    let (node, transform) = nodes.get(entity).unwrap();
    let at = if header {
        node.content_box().min + Vec2::new(40., 16.) / node.inverse_scale_factor()
    } else {
        Vec2::ZERO
    };
    transform.transform_point2(at) / factor
}
#[allow(clippy::too_many_arguments)]
fn drive(
    mut state: ResMut<State>,
    demo: Res<Demo>,
    gui: GuiQuery,
    states: Query<&GuiWindowState>,
    existing: Query<()>,
    backdrops: Query<(Entity, &Visibility), With<GuiModalLayer>>,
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
        time.elapsed_secs_f64() < 45.,
        "ECS window smoke timeout at step {}",
        state.step
    );
    let Ok((window_entity, mut window)) = windows.single_mut() else {
        return;
    };
    window.focused = true;
    let elapsed = state.frame - state.since;
    let factor = window.scale_factor();
    let first = state.owners.first().copied();
    let second = state.owners.get(1).copied();
    let mut next = false;
    match state.step {
        0 => {
            let Some(menu) = demo.menu_owner.filter(|&owner| gui.view(owner).is_some()) else {
                return;
            };
            edit.p1()
                .edit(menu, |object: &mut GuiObjectMut| object.set_visible(false));
            let asset = assets.load("ui/Basics.fui");
            for (item, modal) in [("WindowA", false), ("WindowB", true)] {
                let mut config = FairyGuiWindow::new(asset.clone(), item);
                config.visible = false;
                config.modal = modal;
                state.owners.push(commands.spawn(config).id());
            }
            next = true;
        }
        1 if elapsed >= 20
            && first.and_then(|owner| states.get(owner).ok()).is_some()
            && second.and_then(|owner| states.get(owner).ok()).is_some() =>
        {
            state.views = state
                .owners
                .iter()
                .map(|&owner| states.get(owner).unwrap().view())
                .collect();
            assert!(
                state
                    .owners
                    .iter()
                    .all(|&owner| !states.get(owner).unwrap().is_showing())
            );
            let first = first.unwrap();
            let typed = WindowA::bind(&gui, first).unwrap();
            let frame = typed.frame.bind(&gui).unwrap();
            assert_eq!(
                Some(frame.close_button.entity()),
                states.get(first).unwrap().close_button()
            );
            assert_eq!(
                Some(frame.drag_area.entity()),
                states.get(first).unwrap().drag_area()
            );
            assert_eq!(
                WindowB::bind(&gui, second.unwrap()).unwrap().root.entity(),
                state.views[1]
            );
            edit.p0().get_mut(first).unwrap().visible = true;
            edit.p1().edit(first, |object: &mut GuiObjectMut| {
                object.set_position(Vec2::new(200., 130.))
            });
            next = true;
        }
        2 if elapsed >= 15 => {
            let first = first.unwrap();
            let state1 = states.get(first).unwrap();
            assert!(state1.is_showing());
            assert_eq!(state1.view(), state.views[0]);
            let frame = WindowA::bind(&gui, first)
                .unwrap()
                .frame
                .bind(&gui)
                .unwrap();
            state.cursor = Some(point(frame.close_button.entity(), &nodes, factor, false));
            next = true;
        }
        3 if elapsed >= 4 => {
            mouse.press(MouseButton::Left);
            next = true;
        }
        4 if elapsed >= 4 => {
            mouse.release(MouseButton::Left);
            next = true;
        }
        5 if elapsed >= 8 => {
            let first = first.unwrap();
            assert!(!states.get(first).unwrap().is_showing());
            assert!(!edit.p0().get(first).unwrap().visible);
            assert_eq!(states.get(first).unwrap().view(), state.views[0]);
            assert!(existing.contains(state.views[0]));
            edit.p0().get_mut(first).unwrap().visible = true;
            next = true;
        }
        6 if elapsed >= 12 => {
            let first = first.unwrap();
            let state1 = states.get(first).unwrap();
            assert!(state1.is_showing());
            assert_eq!(state1.view(), state.views[0]);
            state.initial = gui.transform(first).unwrap().position();
            state.cursor = Some(point(state1.drag_area().unwrap(), &nodes, factor, true));
            next = true;
        }
        7 if elapsed >= 4 => {
            mouse.press(MouseButton::Left);
            next = true;
        }
        8 if elapsed >= 4 => {
            *state.cursor.as_mut().unwrap() += Vec2::new(110., 50.);
            next = true;
        }
        9 if elapsed == 4 => {
            // The first displacement only crosses the native drag threshold.
            // Subsequent movement is applied relative to that captured point.
            *state.cursor.as_mut().unwrap() += Vec2::new(110., 50.);
        }
        9 if elapsed >= 8 => {
            let at = gui.transform(first.unwrap()).unwrap().position();
            assert!(
                (at - state.initial).length() > 60.,
                "window did not drag: {at:?}"
            );
            assert!(states.get(first.unwrap()).unwrap().is_dragging());
            mouse.release(MouseButton::Left);
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk("target/fairygui-demo-ecs-window-drag.png"));
            next = true;
        }
        10 if elapsed >= 8 => {
            assert!(!states.get(first.unwrap()).unwrap().is_dragging());
            edit.p0().get_mut(second.unwrap()).unwrap().visible = true;
            next = true;
        }
        11 if elapsed >= 12 => {
            let state2 = states.get(second.unwrap()).unwrap();
            assert!(state2.is_showing() && state2.is_modal());
            let (backdrop, visibility) = backdrops.single().unwrap();
            assert_eq!(*visibility, Visibility::Inherited);
            assert_eq!(
                gui.transform(backdrop).unwrap().size(),
                Vec2::new(window.width(), window.height())
            );
            state.backdrop = Some(backdrop);
            window.resolution.set(1101., 651.);
            next = true;
        }
        12 if elapsed >= 8 => {
            edit.p1()
                .get_mut(second.unwrap())
                .unwrap()
                .center_window(true);
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk("target/fairygui-demo-modal-layer.png"));
            next = true;
        }
        13 if elapsed >= 8 => {
            let transform = gui.transform(second.unwrap()).unwrap();
            assert!(
                (transform.position()
                    - ((Vec2::new(window.width(), window.height()) - transform.size()) / 2.
                        + Vec2::splat(0.5))
                    .floor())
                .length()
                    < 0.01
            );
            let (backdrop, visibility) = backdrops.single().unwrap();
            assert_eq!(Some(backdrop), state.backdrop);
            assert_eq!(*visibility, Visibility::Inherited);
            assert_eq!(
                gui.transform(backdrop).unwrap().size(),
                Vec2::new(window.width(), window.height())
            );
            window.resolution.set(1121., 671.);
            edit.p0().get_mut(second.unwrap()).unwrap().visible = false;
            next = true;
        }
        14 if elapsed >= 8 => {
            let centered = gui.transform(second.unwrap()).unwrap();
            let expected = ((Vec2::new(window.width(), window.height()) - centered.size()) / 2.
                + Vec2::splat(0.5))
            .floor();
            assert_eq!(centered.position(), expected);
            assert!(!states.get(second.unwrap()).unwrap().is_showing());
            assert!(states.get(first.unwrap()).unwrap().is_showing());
            assert_eq!(
                *backdrops.get(state.backdrop.unwrap()).unwrap().1,
                Visibility::Hidden
            );
            let size = gui.transform(first.unwrap()).unwrap().size();
            let mut access = edit.p1();
            let mut first = access.get_mut(first.unwrap()).unwrap();
            first.set_position(Vec2::new(window.width() + 50., -size.y - 1.));
            assert!(first.show_window());
            next = true;
        }
        15 if elapsed >= 8 => {
            let transform = gui.transform(first.unwrap()).unwrap();
            assert_eq!(
                transform.position(),
                Vec2::new(window.width() - transform.size().x, 0.)
            );
            assert!(edit.p1().get_mut(second.unwrap()).unwrap().show_window());
            next = true;
        }
        16 if elapsed >= 8 => {
            assert!(states.get(second.unwrap()).unwrap().is_showing());
            assert!(states.get(second.unwrap()).unwrap().is_top());
            assert_eq!(
                *backdrops.get(state.backdrop.unwrap()).unwrap().1,
                Visibility::Inherited
            );
            assert!(!states.get(first.unwrap()).unwrap().is_top());
            assert!(edit.p1().get_mut(first.unwrap()).unwrap().toggle_window());
            next = true;
        }
        17 if elapsed >= 8 => {
            assert!(states.get(first.unwrap()).unwrap().is_top());
            assert!(!states.get(second.unwrap()).unwrap().is_top());
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk("target/fairygui-demo-window-show.png"));
            assert!(edit.p1().get_mut(first.unwrap()).unwrap().toggle_window());
            next = true;
        }
        18 if elapsed >= 8 => {
            assert!(!states.get(first.unwrap()).unwrap().is_showing());
            assert!(edit.p1().get_mut(state.views[0]).unwrap().toggle_window());
            next = true;
        }
        19 if elapsed >= 8 => {
            assert!(states.get(first.unwrap()).unwrap().is_showing());
            assert!(states.get(first.unwrap()).unwrap().is_top());
            assert_eq!(states.get(first.unwrap()).unwrap().view(), state.views[0]);
            assert_eq!(gui.top_window(), Some(state.views[0]));
            let mut gui = edit.p1();
            assert_eq!(gui.top_window(), Some(state.views[0]));
            assert_eq!(gui.hide_non_modal_windows(), 1);
            assert_eq!(gui.hide_non_modal_windows(), 0);
            assert_eq!(gui.top_window(), Some(state.views[1]));
            next = true;
        }
        20 if elapsed >= 8 => {
            assert!(!states.get(first.unwrap()).unwrap().is_showing());
            assert!(!edit.p0().get(first.unwrap()).unwrap().visible);
            assert!(states.get(second.unwrap()).unwrap().is_top_window());
            assert_eq!(gui.top_window(), Some(state.views[1]));
            assert_eq!(
                *backdrops.get(state.backdrop.unwrap()).unwrap().1,
                Visibility::Inherited
            );
            let mut gui = edit.p1();
            assert_eq!(gui.hide_all_windows(), 1);
            assert_eq!(gui.hide_all_windows(), 0);
            assert_eq!(gui.top_window(), None);
            next = true;
        }
        21 if elapsed >= 8 => {
            assert_eq!(gui.top_window(), None);
            assert_eq!(
                *backdrops.get(state.backdrop.unwrap()).unwrap().1,
                Visibility::Hidden
            );
            for (index, &owner) in state.owners.iter().enumerate() {
                let window = states.get(owner).unwrap();
                assert!(!window.is_showing());
                assert!(!edit.p0().get(owner).unwrap().visible);
                assert_eq!(window.view(), state.views[index]);
                assert!(existing.contains(window.view()));
                assert!(edit.p1().get_mut(window.view()).unwrap().show_window());
            }
            assert_eq!(edit.p1().top_window(), Some(state.views[1]));
            next = true;
        }
        22 if elapsed >= 8 => {
            assert_eq!(gui.top_window(), Some(state.views[1]));
            for (index, &owner) in state.owners.iter().enumerate() {
                assert!(states.get(owner).unwrap().is_showing());
                assert_eq!(states.get(owner).unwrap().view(), state.views[index]);
                commands.entity(owner).despawn();
            }
            next = true;
        }
        23 if elapsed >= 8 => {
            assert_eq!(gui.top_window(), None);
            assert!(state.views.iter().all(|&view| !existing.contains(view)));
            println!(
                "demo smoke PASSED: ECS window ownership, actual close button, retained reopen, actual drag, retained modal backdrop, modality, recenter after resize, offscreen correction, show/toggle/top window queries, bulk hiding and disposal"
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
    move_pointer(window_entity, state.cursor, &mut pointers);
}

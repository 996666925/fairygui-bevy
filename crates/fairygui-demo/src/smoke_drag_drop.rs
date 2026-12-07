//! Actual pointer threshold, Loader proxy, entity observer response and cleanup.
use super::*;

#[derive(Resource, Default)]
struct State {
    step: u8,
    frame: u32,
    since: u32,
    page: Option<Entity>,
    source: Option<Entity>,
    receiver: Option<Entity>,
    agent: Option<Entity>,
    icon: String,
    cursor: Option<Vec2>,
    free: Option<Entity>,
    bounded: Option<Entity>,
    bounds: Option<Entity>,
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

fn receive_on_owner(event: On<GuiDrop>, mut objects: GuiMut) {
    objects
        .get_mut(event.entity)
        .unwrap()
        .set_icon(event.data.clone().unwrap_or_default());
}

#[allow(clippy::too_many_arguments)]
fn drive(
    mut state: ResMut<State>,
    demo: Res<Demo>,
    gui: GuiQuery,
    drag: Res<GuiDragState>,
    sources: Query<&GuiDragSource>,
    motions: Query<&GuiObjectDragState>,
    existing: Query<()>,
    nodes: Query<(&ComputedNode, &UiGlobalTransform)>,
    assets: Res<AssetServer>,
    mut windows: Query<(Entity, &mut Window)>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut pointers: MessageWriter<PointerInput>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    time: Res<Time<bevy::time::Real>>,
    mut gui_edit: GuiMut,
) {
    state.frame += 1;
    assert!(
        time.elapsed_secs_f64() < 120.,
        "ECS drag smoke timeout at step {}",
        state.step
    );
    let Ok((window_entity, mut window)) = windows.single_mut() else {
        return;
    };
    window.focused = true;
    let elapsed = state.frame - state.since;
    let center = |entity| {
        nodes
            .get(gui.view(entity).unwrap())
            .unwrap()
            .1
            .transform_point2(Vec2::ZERO)
            / window.scale_factor()
    };
    let mut next = false;
    match state.step {
        0 => {
            window.resolution.set(1600., 1000.);
            let Some(menu) = demo.menu_owner.filter(|&owner| gui.view(owner).is_some()) else {
                return;
            };
            gui_edit.edit(menu, |object: &mut GuiObjectMut| object.set_visible(false));
            let page = commands
                .spawn(
                    GuiView::from_package(assets.load("ui/Basics.fui"), "Demo_Drag&Drop")
                        .with_position(Vec2::new(120., 90.)),
                )
                .id();

            state.page = Some(page);
            next = true;
        }
        1 if elapsed >= 16 => {
            let Some(source) = gui.child_by_name(state.page.unwrap(), "b") else {
                return;
            };
            let Some(receiver) = gui.child_by_name(state.page.unwrap(), "c") else {
                return;
            };
            if sources.get(source).is_err() {
                return;
            }
            state.icon = gui.icon(source).unwrap().to_owned();
            assert!(!state.icon.is_empty());
            assert_eq!(gui.icon(receiver), Some(""));
            for original in [source, receiver] {
                let mut display = *gui.display(original).unwrap();
                display.visible = false;
                commands.entity(original).insert(display);
            }
            let source_geometry = gui.transform(source).unwrap();
            let receiver_geometry = gui.transform(receiver).unwrap();
            let page = state.page.unwrap();
            state.source = Some(
                commands
                    .spawn((
                        GuiView::from_package(assets.load("ui/Basics.fui"), "BagGridSub2")
                            .with_parent(page)
                            .with_position(source_geometry.position())
                            .with_size(source_geometry.size()),
                        ChildOf(page),
                        GuiText::new("B"),
                        GuiIcon::new(state.icon.clone()),
                        GuiDraggable::default(),
                        GuiDragSource {
                            icon: Some(state.icon.clone()),
                            data: Some(state.icon.clone()),
                        },
                    ))
                    .id(),
            );
            state.receiver = Some(
                commands
                    .spawn((
                        GuiView::from_package(assets.load("ui/Basics.fui"), "BagGridSub2")
                            .with_parent(page)
                            .with_position(receiver_geometry.position())
                            .with_size(receiver_geometry.size()),
                        ChildOf(page),
                        GuiText::new("C"),
                        GuiDropTarget,
                    ))
                    .observe(receive_on_owner)
                    .id(),
            );
            state.free = gui.child_by_name(state.page.unwrap(), "a");
            let free = state.free.unwrap();
            let geometry = gui.transform(free).unwrap();
            let mut display = *gui.display(free).unwrap();
            display.visible = false;
            commands.entity(free).insert(display);
            state.free = Some(
                commands
                    .spawn((
                        GuiView::from_package(assets.load("ui/Basics.fui"), "Button1")
                            .with_parent(state.page.unwrap())
                            .with_position(geometry.position())
                            .with_size(geometry.size()),
                        GuiDraggable::default(),
                        GuiText::new("Owner drag"),
                    ))
                    .id(),
            );
            state.bounded = gui.child_by_name(state.page.unwrap(), "d");
            state.bounds = gui.child_by_name(state.page.unwrap(), "bounds");
            // Exercise owner aliases using the same rectangle as the exported
            // visible bounds control, while retaining its parent coordinate space.
            let bounds = gui.transform(state.bounds.unwrap()).unwrap();
            let bounds_owner = commands
                .spawn((
                    GuiView::from_package(assets.load("ui/Basics.fui"), "Button1")
                        .with_parent(state.page.unwrap())
                        .with_position(bounds.position())
                        .with_size(bounds.size()),
                    GuiDisplay::hidden(),
                ))
                .id();
            commands
                .entity(state.bounded.unwrap())
                .insert(GuiDraggable {
                    bounds: Some(GuiDragBounds::Control(bounds_owner)),
                });
            state.bounds = Some(bounds_owner);
            state.cursor = Some(center(source));
            next = true;
        }
        2 if elapsed >= 12
            && gui.view(state.source.unwrap()).is_some()
            && gui.view(state.receiver.unwrap()).is_some() =>
        {
            mouse.press(MouseButton::Left);
            next = true;
        }
        3 if elapsed >= 4 => {
            assert!(!drag.is_dragging());
            *state.cursor.as_mut().unwrap() += Vec2::splat(2.);
            next = true;
        }
        4 if elapsed >= 4 => {
            assert!(!drag.is_dragging(), "drag started below threshold");
            *state.cursor.as_mut().unwrap() += Vec2::new(30., 16.);
            next = true;
        }
        5 if elapsed >= 8 => {
            assert_eq!(drag.source(), gui.view(state.source.unwrap()));
            assert!(!motions.get(state.source.unwrap()).unwrap().is_dragging());
            let agent = drag.agent().unwrap();
            state.agent = Some(agent);
            let transform = gui.transform(agent).unwrap();
            assert_eq!(transform.size(), Vec2::splat(100.));
            assert_eq!(transform.pivot(), Vec2::splat(0.5));
            assert!(!gui.display(agent).unwrap().touchable());
            assert_eq!(gui.icon(agent), Some(state.icon.as_str()));
            state.cursor = Some(center(state.receiver.unwrap()));
            next = true;
        }
        6 if elapsed >= 8 => {
            assert_eq!(drag.target(), state.receiver);
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk("target/fairygui-demo-ecs-drag-proxy.png"));
            next = true;
        }
        7 if elapsed >= 8 => {
            assert!(drag.is_dragging());
            mouse.release(MouseButton::Left);
            next = true;
        }
        8 if elapsed >= 8 => {
            assert!(!drag.is_dragging());
            assert!(!existing.contains(state.agent.unwrap()));
            assert_eq!(gui.icon(state.receiver.unwrap()), Some(state.icon.as_str()));
            let free = state.free.unwrap();
            state.initial = gui.transform(free).unwrap().position();
            state.cursor = Some(center(free));
            next = true;
        }
        9 if elapsed >= 4 => {
            mouse.press(MouseButton::Left);
            next = true;
        }
        10 if elapsed >= 4 => {
            *state.cursor.as_mut().unwrap() += Vec2::new(40., 15.);
            next = true;
        }
        11 if elapsed >= 8 => {
            let free = state.free.unwrap();
            assert!(motions.get(free).unwrap().is_dragging());
            assert_eq!(gui.transform(free).unwrap().position(), state.initial);
            *state.cursor.as_mut().unwrap() += Vec2::new(80., 50.);
            next = true;
        }
        12 if elapsed >= 8 => {
            let moved = gui.transform(state.free.unwrap()).unwrap().position();
            assert!((moved - state.initial).abs_diff_eq(Vec2::new(80., 50.), 1.));
            mouse.release(MouseButton::Left);
            next = true;
        }
        13 if elapsed >= 8 => {
            assert!(!motions.get(state.free.unwrap()).unwrap().is_dragging());
            state.cursor = Some(center(state.bounded.unwrap()));
            next = true;
        }
        14 if elapsed >= 4 => {
            mouse.press(MouseButton::Left);
            next = true;
        }
        15 if elapsed >= 4 => {
            *state.cursor.as_mut().unwrap() += Vec2::new(20., 20.);
            next = true;
        }
        16 if elapsed >= 8 => {
            assert!(motions.get(state.bounded.unwrap()).unwrap().is_dragging());
            state.cursor = Some(Vec2::new(20., 20.));
            next = true;
        }
        17 if elapsed >= 8 => {
            let bounds = gui.transform(state.bounds.unwrap()).unwrap();
            let moved = gui.transform(state.bounded.unwrap()).unwrap();
            assert!(moved.position().abs_diff_eq(bounds.position(), 1.));
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk("target/fairygui-demo-ecs-bounded-drag.png"));
            next = true;
        }
        18 if elapsed >= 8 => {
            mouse.release(MouseButton::Left);
            next = true;
        }
        19 if elapsed >= 8 => {
            assert!(!motions.get(state.bounded.unwrap()).unwrap().is_dragging());
            state.cursor = Some(center(state.source.unwrap()));
            next = true;
        }
        20 if elapsed >= 4 => {
            mouse.press(MouseButton::Left);
            next = true;
        }
        21 if elapsed >= 4 => {
            *state.cursor.as_mut().unwrap() += Vec2::new(40., 15.);
            next = true;
        }
        22 if elapsed >= 8 => {
            assert!(drag.is_dragging());
            state.agent = drag.agent();
            commands.entity(state.page.unwrap()).despawn();
            next = true;
        }
        23 if elapsed >= 8 => {
            assert!(!drag.is_dragging());
            assert!(!existing.contains(state.agent.unwrap()));
            assert!(!existing.contains(state.source.unwrap()));
            mouse.release(MouseButton::Left);
            println!(
                "demo smoke PASSED: ECS owner drag source and drop observer, view source identity, proxy precedence, free and bounded control movement, pointer release, proxy cleanup and source disposal"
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

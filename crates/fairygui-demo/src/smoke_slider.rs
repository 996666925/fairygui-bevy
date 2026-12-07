//! Exported sliders through writable ECS properties and real Bevy picking/layout.
use super::*;

#[derive(Resource, Default)]
struct State {
    step: u8,
    frame: u32,
    since: u32,
    owners: Vec<Entity>,
    cursor: Option<Vec2>,
    press_local: Vec2,
}
#[derive(Resource, Default)]
struct Events(Vec<(Entity, f64)>);
fn changed(event: On<GuiStateChanged>, gui: GuiQuery, mut events: ResMut<Events>) {
    if !event.event.bubbling {
        events
            .0
            .push((event.entity, gui.slider(event.entity).unwrap().value()));
    }
}
pub(super) fn install(app: &mut App) {
    app.init_resource::<State>()
        .init_resource::<Events>()
        .add_systems(
            PreUpdate,
            drive
                .after(InputSystems)
                .before(UiSystems::Focus)
                .before(PickingSystems::ProcessInput),
        );
}
fn near(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 0.001, "{actual} != {expected}");
}
fn verify(gui: &GuiQuery, owner: Entity, vertical: bool, value: f64, length: f32) {
    near(gui.slider(owner).unwrap().value(), value);
    let bar = gui
        .child_by_name(owner, if vertical { "bar_v" } else { "bar" })
        .unwrap();
    let geometry = gui.transform(bar).unwrap();
    near(
        f64::from(if vertical {
            geometry.size().y
        } else {
            geometry.size().x
        }),
        f64::from(length),
    );
    near(
        f64::from(if vertical {
            geometry.position().y
        } else {
            geometry.position().x
        }),
        if vertical { 7. } else { 5. },
    );
}

#[allow(clippy::too_many_arguments)]
fn drive(
    mut state: ResMut<State>,
    demo: Res<Demo>,
    gui: GuiQuery,
    events: Res<Events>,
    assets: Res<AssetServer>,
    nodes: Query<(&ComputedNode, &UiGlobalTransform)>,
    existing: Query<()>,
    mut windows: Query<(Entity, &mut Window), With<bevy::window::PrimaryWindow>>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut pointers: MessageWriter<PointerInput>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    mut gui_edit: GuiMut,
) {
    state.frame += 1;
    assert!(
        state.frame < 1800,
        "slider smoke timed out at step {}",
        state.step
    );
    let Ok((window_entity, mut window)) = windows.single_mut() else {
        return;
    };
    window.focused = true;
    let center =
        |entity| nodes.get(entity).unwrap().1.transform_point2(Vec2::ZERO) / window.scale_factor();
    let grip_center = |owner| center(gui.child_by_name(owner, "grip").unwrap());
    let elapsed = state.frame - state.since;
    let mut next = false;
    match state.step {
        0 if state.frame >= 30 => {
            let Some(menu) = demo.menu_owner.filter(|&owner| gui.view(owner).is_some()) else {
                return;
            };
            gui_edit.edit(menu, |object: &mut GuiObjectMut| object.set_visible(false));
            for (name, position, size, scale) in [
                (
                    "Slider_HZ",
                    Vec2::new(100., 100.),
                    Vec2::new(300., 30.),
                    1.5,
                ),
                (
                    "Slider_VT",
                    Vec2::new(650., 100.),
                    Vec2::new(30., 300.),
                    1.25,
                ),
            ] {
                let owner = commands
                    .spawn(
                        GuiView::from_package(assets.load("ui/Basics.fui"), name)
                            .with_position(position)
                            .with_size(size),
                    )
                    .id();

                commands.entity(owner).insert((
                    GuiSliderState::new(0., 1., 0.25),
                    GuiTransform {
                        position,
                        size,
                        scale: Vec2::splat(scale),
                        ..default()
                    },
                ));
                state.owners.push(owner);
            }
            next = true;
        }
        1 if elapsed >= 16
            && state
                .owners
                .iter()
                .all(|&owner| gui.slider(owner).is_some()) =>
        {
            for &owner in &state.owners {
                commands.entity(gui.view(owner).unwrap()).observe(changed);
            }
            verify(&gui, state.owners[0], false, 0.25, 72.);
            verify(&gui, state.owners[1], true, 0.25, 72.);
            state.cursor = Some(grip_center(state.owners[0]));
            next = true;
        }
        2 | 7 | 16 if elapsed >= 3 => {
            mouse.press(MouseButton::Left);
            next = true;
        }
        3 if elapsed >= 3 => {
            verify(&gui, state.owners[0], false, 0.25, 72.);
            assert!(events.0.is_empty(), "grip-down must not jump");
            state.cursor.as_mut().unwrap().x += 54.;
            next = true;
        }
        4 if elapsed >= 4 => {
            verify(&gui, state.owners[0], false, 0.375, 108.);
            assert_eq!(events.0.len(), 1);
            near(events.0[0].1, 0.375);
            mouse.release(MouseButton::Left);

            gui_edit.edit(state.owners[0], |object: &mut GuiObjectMut| {
                object.set_slider_range(0., 10.)
            });

            gui_edit.edit(state.owners[0], |object: &mut GuiObjectMut| {
                object.set_slider_whole_numbers(true)
            });

            gui_edit.edit(state.owners[0], |object: &mut GuiObjectMut| {
                object.set_slider_value(2.5)
            });

            next = true;
        }
        5 if elapsed >= 4 => {
            verify(&gui, state.owners[0], false, 2.5, 72.);
            assert_eq!(events.0.len(), 1, "setters must not emit input changes");
            state.cursor = Some(grip_center(state.owners[0]));
            next = true;
        }
        6 if elapsed >= 3 => {
            next = true;
        }
        8 if elapsed >= 3 => {
            verify(&gui, state.owners[0], false, 2.5, 72.);
            state.cursor.as_mut().unwrap().x += 54.;
            next = true;
        }
        9 if elapsed >= 4 => {
            verify(&gui, state.owners[0], false, 4., 115.);
            assert_eq!(events.0.len(), 2);
            gui_edit.edit(state.owners[0], |object: &mut GuiObjectMut| {
                object.set_slider_can_drag(false)
            });
            next = true;
        }
        10 if elapsed >= 4 => {
            assert!(!gui.slider(state.owners[0]).unwrap().can_drag());
            state.cursor.as_mut().unwrap().x += 54.;
            next = true;
        }
        11 if elapsed >= 4 => {
            verify(&gui, state.owners[0], false, 4., 115.);
            assert_eq!(events.0.len(), 2);
            mouse.release(MouseButton::Left);
            gui_edit.edit(state.owners[0], |object: &mut GuiObjectMut| {
                object.set_slider_change_on_click(false)
            });
            next = true;
        }
        12 if elapsed >= 4 => {
            state.cursor = gui.local_to_global(state.owners[0], Vec2::new(250., 12.));
            next = true;
        }
        13 if elapsed >= 3 => {
            mouse.press(MouseButton::Left);
            next = true;
        }
        14 if elapsed >= 4 => {
            verify(&gui, state.owners[0], false, 4., 115.);
            assert_eq!(events.0.len(), 2);
            mouse.release(MouseButton::Left);
            state.cursor = Some(grip_center(state.owners[1]));
            next = true;
        }
        15 if elapsed >= 3 => {
            next = true;
        }
        17 if elapsed >= 3 => {
            verify(&gui, state.owners[1], true, 0.25, 72.);
            state.cursor.as_mut().unwrap().y += 45.;
            next = true;
        }
        18 if elapsed >= 4 => {
            verify(&gui, state.owners[1], true, 0.375, 108.);
            assert_eq!(events.0.len(), 3);
            near(events.0[2].1, 0.375);
            mouse.release(MouseButton::Left);
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk("target/fairygui-demo-slider-ecs.png"));
            next = true;
        }
        19 if elapsed >= 8 => {
            let first = state.owners[0];
            let second = state.owners[1];
            let mut horizontal = *gui.slider(first).unwrap();
            horizontal.min = 2.;
            let mut vertical = *gui.slider(second).unwrap();
            vertical.max = 1.5;
            // Direct/native edits happen after the published snapshot. Each ECS
            // edit must retain the untouched opposite bound at Sync.
            gui_edit.get_mut(first).unwrap().set_slider_range(0., 20.);
            gui_edit.get_mut(second).unwrap().set_slider_range(-0.5, 1.);
            commands.entity(gui.view(first).unwrap()).insert(horizontal);
            commands.entity(gui.view(second).unwrap()).insert(vertical);
            next = true;
        }
        20 if elapsed >= 8 => {
            let first = gui.slider(state.owners[0]).unwrap();
            let second = gui.slider(state.owners[1]).unwrap();
            assert_eq!((first.min, first.max), (2., 20.));
            assert_eq!((second.min, second.max), (-0.5, 1.5));
            verify(&gui, state.owners[0], false, 4., 32.);
            verify(&gui, state.owners[1], true, 0.375, 126.);
            assert_eq!(events.0.len(), 3, "range edits do not emit input changes");
            let mut slider = gui_edit.get_mut(state.owners[0]).unwrap();
            slider.set_slider_range(0., 1.);
            slider.set_slider_whole_numbers(false);
            slider.set_slider_value(0.25);
            next = true;
        }
        21 if elapsed >= 8 => {
            let owner = state.owners[0];
            state.cursor = Some(grip_center(owner));
            let (node, transform) = nodes.get(gui.view(owner).unwrap()).unwrap();
            state.press_local = (transform
                .try_inverse()
                .unwrap()
                .transform_point2(state.cursor.unwrap() * window.scale_factor())
                - node.border_box().min)
                * node.inverse_scale_factor();
            next = true;
        }
        22 if elapsed >= 3 => {
            mouse.press(MouseButton::Left);
            next = true;
        }
        23 if elapsed >= 4 => {
            let owner = state.owners[0];
            verify(&gui, owner, false, 0.25, 72.);
            let mut transform = *gui.transform(owner).unwrap();
            transform.position += Vec2::new(80., 60.);
            transform.scale = Vec2::new(2., 0.8);
            transform.rotation = 25.;
            commands.entity(gui.view(owner).unwrap()).insert(transform);
            next = true;
        }
        24 if elapsed >= 8 => {
            let owner = state.owners[0];
            verify(&gui, owner, false, 0.25, 72.);
            assert_eq!(
                events.0.len(),
                3,
                "idle transform changes must not emit input"
            );
            let (node, transform) = nodes.get(gui.view(owner).unwrap()).unwrap();
            let local = state.press_local + Vec2::new(72., 0.);
            state.cursor = Some(
                transform
                    .transform_point2(local / node.inverse_scale_factor() + node.border_box().min)
                    / window.scale_factor(),
            );
            next = true;
        }
        25 if elapsed >= 5 => {
            verify(&gui, state.owners[0], false, 0.5, 144.);
            assert_eq!(events.0.len(), 4);
            near(events.0[3].1, 0.5);
            mouse.release(MouseButton::Left);
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(
                    "target/fairygui-demo-slider-live-transform.png",
                ));
            next = true;
        }
        26 if elapsed >= 5 => {
            for &owner in &state.owners {
                commands.entity(owner).despawn();
            }
            next = true;
        }
        27 if elapsed >= 5 => {
            assert!(state.owners.iter().all(|&owner| !existing.contains(owner)));
            println!(
                "demo smoke PASSED: slider drag follows live position/scale/rotation, idle transforms preserve value, ECS ranges, horizontal/vertical grips, fractional setters, rounding, switches, observer snapshots and disposal"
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

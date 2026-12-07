//! Native curves and color interpolation through entity properties in a real window.
use super::*;
use fairygui_bevy::core::{
    Point,
    transition::{GPath, PathPoint},
};
#[derive(Resource, Default)]
struct State {
    frame: u32,
    since: u32,
    step: u8,
    panel: Option<Entity>,
    actors: Vec<Entity>,
    views: Vec<Entity>,
    shake_samples: Vec<Vec2>,
    snapping_owner: Option<Entity>,
}
#[derive(Resource, Default)]
struct Done(Vec<(Entity, GuiTweenProperty, bool)>);
fn completed(event: On<GuiTweenComplete>, gui: GuiQuery, mut done: ResMut<Done>) {
    assert!(gui.tween(event.entity, event.property).is_none());
    done.0
        .push((event.entity, event.property, event.all_completed));
}
pub(super) fn install(app: &mut App) {
    app.init_resource::<State>()
        .init_resource::<Done>()
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_millis(100),
        ))
        .add_systems(PreUpdate, drive);
}
fn drive(
    mut state: ResMut<State>,
    demo: Res<Demo>,
    gui: GuiQuery,
    mut edit: GuiMut,
    done: Res<Done>,
    nodes: Query<&Node>,
    existing: Query<()>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    state.frame += 1;
    assert!(
        state.frame < 500,
        "visual tween smoke timed out at {}",
        state.step
    );
    let elapsed = state.frame - state.since;
    let mut next = false;
    match state.step {
        0 if state.frame >= 30 => {
            let Some(menu) = demo.menu_owner.filter(|&entity| gui.view(entity).is_some()) else {
                return;
            };
            edit.get_mut(menu).unwrap().set_visible(false);
            let panel = commands
                .spawn(FairyGuiRoot::from_type(ObjectType::Component).with_window_size())
                .id();
            let graph = commands
                .spawn((
                    FairyGuiRoot::from_type(ObjectType::Graph)
                        .with_parent(panel)
                        .with_size(Vec2::splat(64.)),
                    GuiGraph {
                        kind: GraphType::Rect,
                        fill_color: Color::srgb(1., 0., 0.),
                        corner_radius: Some([12.; 4]),
                        ..default()
                    },
                ))
                .id();
            let icon = commands
                .spawn((
                    FairyGuiRoot::from_type(ObjectType::Loader)
                        .with_parent(panel)
                        .with_size(Vec2::splat(80.)),
                    GuiIcon::new("images/cooldown-k0.png"),
                ))
                .id();
            let label = commands
                .spawn((
                    FairyGuiRoot::from_type(ObjectType::Text)
                        .with_parent(panel)
                        .with_position(Vec2::new(180., 460.))
                        .with_size(Vec2::new(650., 60.)),
                    GuiText::new("Native path and color tweens"),
                    GuiTextFormat {
                        font_size: 28,
                        color: Color::WHITE,
                        ..default()
                    },
                ))
                .id();
            state.panel = Some(panel);
            state.actors = vec![graph, icon, label];
            next = true;
        }
        1 if elapsed >= 12
            && state
                .actors
                .iter()
                .all(|&entity| gui.view(entity).is_some()) =>
        {
            let options = GuiTweenOptions {
                duration: 4.,
                ease: 0,
                ..default()
            };
            let graph = state.actors[0];
            let icon = state.actors[1];
            let label = state.actors[2];
            edit.get_mut(graph).unwrap().tween_with_options(
                GuiTweenTarget::Path(GPath::new(&[
                    PathPoint::bezier(180., 200., Point::new(400., 40.)),
                    PathPoint::straight(620., 200.),
                ])),
                options,
            );
            edit.get_mut(icon).unwrap().tween_with_options(
                GuiTweenTarget::Path(GPath::new(&[
                    PathPoint::cubic_bezier(
                        180.,
                        340.,
                        Point::new(300., 120.),
                        Point::new(500., 560.),
                    ),
                    PathPoint::straight(620., 340.),
                ])),
                options,
            );
            for (entity, color) in [
                (graph, Color::srgb(0., 0., 1.)),
                (icon, Color::srgb(1., 0., 0.)),
                (label, Color::srgb(0., 1., 1.)),
            ] {
                edit.get_mut(entity)
                    .unwrap()
                    .tween_with_options(GuiTweenTarget::Color(color), options);
                edit.tween_mut(entity, GuiTweenProperty::Color)
                    .unwrap()
                    .set_paused(true);
                edit.tween_mut(entity, GuiTweenProperty::Color)
                    .unwrap()
                    .seek(2.);
                let view = gui.view(entity).unwrap();
                commands.entity(view).observe(completed);
                state.views.push(view);
            }
            for entity in [graph, icon] {
                edit.tween_mut(entity, GuiTweenProperty::Xy)
                    .unwrap()
                    .set_paused(true);
                edit.tween_mut(entity, GuiTweenProperty::Xy)
                    .unwrap()
                    .seek(2.);
            }
            next = true;
        }
        2 if elapsed >= 10 => {
            for (entity, pos) in [
                (state.actors[0], Vec2::new(400., 120.)),
                (state.actors[1], Vec2::new(400., 340.)),
            ] {
                assert!((gui.transform(entity).unwrap().position() - pos).length() < 0.001);
                let node = nodes.get(gui.view(entity).unwrap()).unwrap();
                assert!(matches!(node.left, Val::Px(x) if (x - pos.x).abs() < 0.001));
                assert!(matches!(node.top, Val::Px(y) if (y - pos.y).abs() < 0.001));
            }
            let graph = gui.color(state.actors[0]).unwrap().to_srgba();
            assert_eq!(
                graph,
                bevy::color::Srgba::new(127. / 255., 0., 127. / 255., 1.)
            );
            let label = gui.color(state.actors[2]).unwrap().to_srgba();
            assert_eq!(label, bevy::color::Srgba::new(127. / 255., 1., 1., 1.));
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk("target/fairygui-demo-tween-visual.png"));
            next = true;
        }
        3 if elapsed >= 8 => {
            for &entity in &state.actors {
                assert!(
                    edit.tween_mut(entity, GuiTweenProperty::Color)
                        .unwrap()
                        .finish()
                );
            }
            for &entity in &state.actors[..2] {
                assert!(
                    edit.tween_mut(entity, GuiTweenProperty::Xy)
                        .unwrap()
                        .finish()
                );
            }
            next = true;
        }
        4 if elapsed >= 8 => {
            assert_eq!(done.0.len(), 5);
            for &entity in &state.actors {
                assert!(gui.tweens(entity).is_none());
            }
            assert_eq!(
                gui.transform(state.actors[0]).unwrap().position(),
                Vec2::new(620., 200.)
            );
            let graph = state.actors[0];
            let mut object = edit.get_mut(graph).unwrap();
            object.set_position(Vec2::new(400., 200.));
            assert!(object.tween_with_options(
                GuiTweenTarget::Shake { amplitude: 40. },
                GuiTweenOptions {
                    duration: 4.,
                    repeat: 1,
                    yoyo: true,
                    ..default()
                },
            ));
            next = true;
        }
        5 => {
            let graph = state.actors[0];
            let position = gui.transform(graph).unwrap().position();
            assert!((position - Vec2::new(400., 200.)).abs().max_element() <= 40.001);
            state.shake_samples.push(position);
            if elapsed >= 8 {
                assert!(
                    state
                        .shake_samples
                        .windows(2)
                        .any(|pair| pair[0] != pair[1])
                );
                let mut tween = edit.tween_mut(graph, GuiTweenProperty::Xy).unwrap();
                tween.set_paused(true);
                tween.seek(1.5);
                next = true;
            }
        }
        6 if elapsed >= 8 => {
            let graph = state.actors[0];
            let position = gui.transform(graph).unwrap().position();
            let offset = (position - Vec2::new(400., 200.)).abs();
            assert!((offset - Vec2::splat(15.625)).length() < 0.001);
            let node = nodes.get(gui.view(graph).unwrap()).unwrap();
            assert!(matches!(node.left, Val::Px(x) if (x - position.x).abs() < 0.001));
            assert!(matches!(node.top, Val::Px(y) if (y - position.y).abs() < 0.001));
            assert_eq!(done.0.len(), 5);
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk("target/fairygui-demo-tween-shake.png"));
            next = true;
        }
        7 if elapsed >= 8 => {
            edit.tween_mut(state.actors[0], GuiTweenProperty::Xy)
                .unwrap()
                .finish();
            next = true;
        }
        8 if elapsed >= 8 => {
            let graph = state.actors[0];
            assert_eq!(
                gui.transform(graph).unwrap().position(),
                Vec2::new(400., 200.)
            );
            assert!(gui.tweens(graph).is_none());
            assert_eq!(done.0.len(), 6);
            let mut object = edit.get_mut(graph).unwrap();
            object.set_position(Vec2::new(180., 200.));
            assert!(object.tween_with_options(
                GuiTweenTarget::Position(Vec2::new(620., 200.)),
                GuiTweenOptions {
                    duration: 2.5,
                    ease: 23,
                    ease_overshoot_or_amplitude: 2.,
                    ease_period: 0.7,
                    ..default()
                },
            ));
            let mut tween = object.tween_mut(GuiTweenProperty::Xy).unwrap();
            tween.set_paused(true);
            tween.seek(0.3125);
            next = true;
        }
        9 if elapsed >= 8 => {
            let graph = state.actors[0];
            // Official ElasticOut sample at 1/8 duration with amplitude 2, period 0.7s.
            let position = gui.transform(graph).unwrap().position();
            assert!((position.x - 900.4453).abs() < 0.01);
            assert_eq!(position.y, 200.);
            let tween = gui.tween(graph, GuiTweenProperty::Xy).unwrap();
            assert_eq!(tween.ease_type(), 23);
            assert_eq!(tween.ease_period(), 0.7);
            assert_eq!(tween.ease_overshoot_or_amplitude(), 2.);
            let node = nodes.get(gui.view(graph).unwrap()).unwrap();
            assert!(matches!(node.left, Val::Px(x) if (x - position.x).abs() < 0.001));
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk("target/fairygui-demo-tween-ease.png"));
            assert_eq!(done.0.len(), 6);
            next = true;
        }
        10 if elapsed >= 8 => {
            edit.tween_mut(state.actors[0], GuiTweenProperty::Xy)
                .unwrap()
                .finish();
            next = true;
        }
        11 if elapsed >= 8 => {
            let graph = state.actors[0];
            assert_eq!(
                gui.transform(graph).unwrap().position(),
                Vec2::new(620., 200.)
            );
            assert!(gui.tweens(graph).is_none());
            assert_eq!(done.0.len(), 7);
            assert!(done.0.iter().all(|entry| entry.2));
            let mut object = edit.get_mut(graph).unwrap();
            object.set_position(Vec2::new(180., 200.));
            assert!(object.tween_with_options(
                GuiTweenTarget::Position(Vec2::new(620., 200.)),
                GuiTweenOptions {
                    duration: 2.,
                    ease: 0,
                    repeat: 1,
                    yoyo: true,
                    breakpoint: Some(2.5),
                    ..default()
                },
            ));
            let mut tween = object.tween_mut(GuiTweenProperty::Xy).unwrap();
            tween.set_paused(true);
            tween.seek(3.);
            next = true;
        }
        12 if elapsed >= 8 => {
            let graph = state.actors[0];
            assert_eq!(
                gui.transform(graph).unwrap().position(),
                Vec2::new(510., 200.)
            );
            let tween = gui.tween(graph, GuiTweenProperty::Xy).unwrap();
            assert_eq!(tween.breakpoint(), Some(2.5));
            assert!(tween.is_completed());
            assert!(!tween.all_completed());
            assert_eq!(done.0.len(), 7);
            let node = nodes.get(gui.view(graph).unwrap()).unwrap();
            assert!(matches!(node.left, Val::Px(x) if x == 510.));
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk("target/fairygui-demo-tween-breakpoint.png"));
            next = true;
        }
        13 if elapsed >= 8 => {
            edit.tween_mut(state.actors[0], GuiTweenProperty::Xy)
                .unwrap()
                .set_paused(false);
            next = true;
        }
        14 if elapsed >= 8 => {
            let graph = state.actors[0];
            assert_eq!(
                gui.transform(graph).unwrap().position(),
                Vec2::new(510., 200.)
            );
            assert!(gui.tweens(graph).is_none());
            assert_eq!(done.0.len(), 8);
            assert!(!done.0.last().unwrap().2);
            assert!(edit.get_mut(graph).unwrap().tween_with_options(
                GuiTweenTarget::Path(GPath::new(&[
                    PathPoint::straight(180., 200.),
                    PathPoint::spline(280., 200.),
                    PathPoint::straight(480., 400.),
                    PathPoint::straight(580., 400.),
                ])),
                GuiTweenOptions {
                    duration: 2.,
                    ease: 0,
                    repeat: 1,
                    yoyo: true,
                    ..default()
                },
            ));
            let mut tween = edit.tween_mut(graph, GuiTweenProperty::Xy).unwrap();
            tween.set_paused(true);
            tween.seek(1.);
            next = true;
        }
        15 if elapsed >= 8 => {
            let graph = state.actors[0];
            let position = gui.transform(graph).unwrap().position();
            assert!((position - Vec2::new(380., 300.)).length() < 0.001);
            let node = nodes.get(gui.view(graph).unwrap()).unwrap();
            assert!(matches!(node.left, Val::Px(x) if (x - 380.).abs() < 0.001));
            assert!(matches!(node.top, Val::Px(y) if (y - 300.).abs() < 0.001));
            assert_eq!(done.0.len(), 8);
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk("target/fairygui-demo-mixed-path.png"));
            next = true;
        }
        16 if elapsed >= 8 => {
            edit.tween_mut(state.actors[0], GuiTweenProperty::Xy)
                .unwrap()
                .finish();
            next = true;
        }
        17 if elapsed >= 8 => {
            let graph = state.actors[0];
            assert_eq!(
                gui.transform(graph).unwrap().position(),
                Vec2::new(180., 200.)
            );
            assert!(gui.tweens(graph).is_none());
            assert_eq!(done.0.len(), 9);
            assert!(done.0.last().unwrap().2);
            // Reconfigure an existing paused path without resetting its elapsed time.
            edit.get_mut(graph).unwrap().tween_with_options(
                GuiTweenTarget::Path(GPath::new(&[
                    PathPoint::straight(180., 200.),
                    PathPoint::straight(580., 400.),
                ])),
                GuiTweenOptions {
                    duration: 4.,
                    ease: 0,
                    ..default()
                },
            );
            let mut tween = edit.tween_mut(graph, GuiTweenProperty::Xy).unwrap();
            tween.set_paused(true);
            tween.seek(1.);
            assert_eq!(
                tween.state().unwrap().value().position(),
                Point::new(280., 250.)
            );
            assert!(tween.set_duration(2.));
            assert!(tween.set_delay(0.5));
            assert!(tween.set_ease(5));
            assert!(tween.set_ease_overshoot_or_amplitude(2.));
            assert!(tween.set_ease_period(0.4));
            assert!(tween.set_repeat(1, true));
            assert!(tween.set_snapping(true));
            assert_eq!(tween.state().unwrap().elapsed(), 1.);
            assert_eq!(
                tween.state().unwrap().value().position(),
                Point::new(280., 250.)
            );
            next = true;
        }
        18 if elapsed >= 8 => {
            let graph = state.actors[0];
            assert_eq!(
                gui.transform(graph).unwrap().position(),
                Vec2::new(280., 250.)
            );
            let tween = gui.tween(graph, GuiTweenProperty::Xy).unwrap();
            assert!(tween.is_paused() && tween.snapping() && tween.yoyo());
            assert_eq!(tween.duration(), 2.);
            assert_eq!(tween.delay(), 0.5);
            assert_eq!(done.0.len(), 9);
            edit.tween_mut(graph, GuiTweenProperty::Xy)
                .unwrap()
                .seek(1.);
            next = true;
        }
        19 if elapsed >= 8 => {
            let graph = state.actors[0];
            assert_eq!(
                gui.transform(graph).unwrap().position(),
                Vec2::new(355., 288.)
            );
            let node = nodes.get(gui.view(graph).unwrap()).unwrap();
            assert!(matches!(node.left, Val::Px(x) if (x - 355.).abs() < 0.001));
            assert!(matches!(node.top, Val::Px(y) if (y - 288.).abs() < 0.001));
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk("target/fairygui-demo-live-tween-config.png"));
            next = true;
        }
        20 if elapsed >= 8 => {
            edit.tween_mut(state.actors[0], GuiTweenProperty::Xy)
                .unwrap()
                .finish();
            next = true;
        }
        21 if elapsed >= 8 => {
            let graph = state.actors[0];
            assert_eq!(
                gui.transform(graph).unwrap().position(),
                Vec2::new(180., 200.)
            );
            assert!(gui.tweens(graph).is_none());
            assert_eq!(done.0.len(), 10);
            assert!(done.0.last().unwrap().2);
            let host = commands
                .spawn(
                    FairyGuiRoot::from_type(ObjectType::Component)
                        .with_parent(state.panel.unwrap())
                        .with_position(Vec2::new(700., 320.))
                        .with_size(Vec2::splat(200.)),
                )
                .id();
            state.snapping_owner = Some(
                commands
                    .spawn((
                        FairyGuiRoot::from_type(ObjectType::Graph)
                            .with_parent(host)
                            .with_position(Vec2::new(-11., -21.))
                            .with_size(Vec2::splat(64.)),
                        GuiGraph {
                            kind: GraphType::Rect,
                            fill_color: Color::srgb(0., 1., 0.),
                            ..default()
                        },
                    ))
                    .id(),
            );
            next = true;
        }
        22 if elapsed >= 8 => {
            let owner = state.snapping_owner.unwrap();
            let view = gui.view(owner).unwrap();
            state.views.push(view);
            commands.entity(view).observe(completed);
            assert!(edit.get_mut(owner).unwrap().tween_with_options(
                GuiTweenTarget::Path(GPath::new(&[
                    PathPoint::bezier(-11., -21., Point::new(-10.5, -20.5)),
                    PathPoint::straight(-10., -20.),
                ])),
                GuiTweenOptions {
                    duration: 1.,
                    ease: 0,
                    repeat: 1,
                    yoyo: true,
                    snapping: true,
                    ..default()
                },
            ));
            let mut tween = edit.tween_mut(owner, GuiTweenProperty::Xy).unwrap();
            tween.set_paused(true);
            tween.seek(0.5);
            next = true;
        }
        23 if elapsed >= 8 => {
            let owner = state.snapping_owner.unwrap();
            assert_eq!(
                gui.transform(owner).unwrap().position(),
                Vec2::new(-10., -20.)
            );
            let node = nodes.get(gui.view(owner).unwrap()).unwrap();
            assert_eq!(node.left, Val::Px(-10.));
            assert_eq!(node.top, Val::Px(-20.));
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk("target/fairygui-demo-negative-snapping.png"));
            edit.tween_mut(owner, GuiTweenProperty::Xy)
                .unwrap()
                .seek(1.5);
            next = true;
        }
        24 if elapsed >= 8 => {
            let owner = state.snapping_owner.unwrap();
            assert_eq!(
                gui.transform(owner).unwrap().position(),
                Vec2::new(-10., -20.)
            );
            assert_eq!(done.0.len(), 10);
            edit.tween_mut(owner, GuiTweenProperty::Xy)
                .unwrap()
                .finish();
            next = true;
        }
        25 if elapsed >= 8 => {
            let owner = state.snapping_owner.unwrap();
            assert_eq!(
                gui.transform(owner).unwrap().position(),
                Vec2::new(-11., -21.)
            );
            assert_eq!(done.0.len(), 11);
            assert!(done.0.last().unwrap().2);
            let graph = state.actors[0];
            // Active shake is disposed with its hierarchy without another completion.
            edit.get_mut(graph).unwrap().tween_with_options(
                GuiTweenTarget::Shake { amplitude: 40. },
                GuiTweenOptions {
                    duration: 4.,
                    repeat: -1,
                    ..default()
                },
            );
            commands.entity(state.panel.unwrap()).despawn();
            next = true;
        }
        26 if elapsed >= 8 => {
            assert!(
                state
                    .views
                    .iter()
                    .all(|&entity| existing.get(entity).is_err())
            );
            assert_eq!(done.0.len(), 11);
            println!(
                "demo smoke PASSED: native quadratic/cubic path samples, image/graph/text color tweens, rendered positions, paused seek, final values, native shake motion/paused seek/return/disposal, custom elastic overshoot, paused yoyo breakpoint, isolated spline connections, live tween configuration, native negative-coordinate snapping and typed completion status"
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

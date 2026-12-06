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
}
#[derive(Resource, Default)]
struct Done(Vec<(Entity, GuiTweenProperty)>);
fn completed(event: On<GuiTweenComplete>, gui: GuiQuery, mut done: ResMut<Done>) {
    assert!(gui.tween(event.entity, event.property).is_none());
    done.0.push((event.entity, event.property));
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
            commands.entity(state.panel.unwrap()).despawn();
            next = true;
        }
        5 if elapsed >= 8 => {
            assert!(
                state
                    .views
                    .iter()
                    .all(|&entity| existing.get(entity).is_err())
            );
            println!(
                "demo smoke PASSED: native quadratic/cubic path samples, image/graph/text color tweens, rendered positions, paused seek, final values and one-shot completions"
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

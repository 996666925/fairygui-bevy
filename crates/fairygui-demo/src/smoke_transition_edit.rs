//! Named transition edits through ECS entities with real rendered text.
use super::*;
use crate::ui::transition::{PowerUp, PowerUpT0Label as Label};
use fairygui_bevy::{TransitionEditValue as Edit, TransitionPlayOptions};

#[derive(Resource, Default)]
struct State {
    frame: u32,
    since: u32,
    step: u8,
    owner: Option<Entity>,
    value: Option<Entity>,
    binding: Option<PowerUp>,
    generation: u64,
}
pub(super) fn install(app: &mut App) {
    app.init_resource::<State>().add_systems(PreUpdate, drive);
}
#[allow(clippy::too_many_arguments)]
fn drive(
    mut state: ResMut<State>,
    demo: Res<Demo>,
    assets: Res<AssetServer>,
    gui: GuiQuery,
    mut edit: GuiMut,
    nodes: Query<&Node>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    state.frame += 1;
    assert!(
        state.frame < 700,
        "transition edit smoke timeout at {}",
        state.step
    );
    let elapsed = state.frame - state.since;
    let mut next = false;
    match state.step {
        0 if state.frame >= 30 => {
            let Some(menu) = demo.menu_owner.filter(|&owner| gui.view(owner).is_some()) else {
                return;
            };
            edit.get_mut(menu).unwrap().set_visible(false);
            state.owner = Some(
                commands
                    .spawn(
                        GuiView::from_package(assets.load("ui/Transition.fui"), PowerUp::ITEM_NAME)
                            .with_position(Vec2::new(420., 400.)),
                    )
                    .id(),
            );
            next = true;
        }
        1 if elapsed >= 12 && state.owner.and_then(|owner| gui.view(owner)).is_some() => {
            let owner = state.owner.unwrap();
            let binding = PowerUp::bind(&gui, owner).unwrap();
            let value = binding.value.entity();
            state.binding = Some(binding.clone());
            state.value = Some(value);
            edit.get_mut(value).unwrap().set_text("ECS 10000");
            let mut transition = state
                .binding
                .as_ref()
                .unwrap()
                .t_t0
                .edit(&mut edit)
                .unwrap();
            assert_eq!(
                transition.set_value(Label::PlayNumNow, Edit::Pair { x: 10., y: 20. }),
                Ok(2)
            );
            transition
                .set_value(Label::End, Edit::Pair { x: 60., y: -100. })
                .unwrap();
            transition.set_duration(Label::PlayNumNow, 0.5).unwrap();
            transition
                .set_target(Label::PlayNumNow, Some(value))
                .unwrap();
            transition.set_hook(Label::PlayNumNow, Some(77)).unwrap();
            let start = transition.label_time(Label::PlayNumNow).unwrap() + 0.25;
            assert!(transition.play(TransitionPlayOptions {
                start_time: start,
                ..default()
            }));
            assert!(transition.set_paused(true));
            next = true;
        }
        2 if elapsed >= 12 => {
            let owner = state.owner.unwrap();
            let value = state.value.unwrap();
            let node = nodes.get(value).unwrap();
            assert!(matches!(node.left, Val::Px(x) if (x - 38.).abs() < 0.001));
            assert_eq!(node.top, Val::Px(20.));
            let snapshot = gui.transition(owner, "t0").unwrap();
            assert!(snapshot.is_paused() && snapshot.is_playing());
            state.generation = snapshot.play_generation();
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk("target/fairygui-demo-transition-ecs-edit.png"));
            next = true;
        }
        3 if elapsed >= 4 => {
            let owner = state.owner.unwrap();
            assert!(gui.transition(owner, "t0").unwrap().is_paused());
            let mut transition = edit.transition_mut(owner, "t0").unwrap();
            transition.clear_hooks().unwrap();
            assert!(transition.set_time_scale(2.));
            assert!(transition.set_paused(false));
            next = true;
        }
        4 if elapsed >= 4 => {
            let snapshot = gui.transition(state.owner.unwrap(), "t0").unwrap();
            assert_eq!(snapshot.play_generation(), state.generation);
            assert_eq!(snapshot.time_scale(), 2.);
            let mut transition = state
                .binding
                .as_ref()
                .unwrap()
                .t_t0
                .edit(&mut edit)
                .unwrap();
            assert!(transition.stop(false, false));
            assert_eq!(
                transition.set_auto_play_with_options(true, 1, 0.2),
                Ok(true)
            );
            next = true;
        }
        5 if elapsed >= 8 => {
            let owner = state.owner.unwrap();
            let snapshot = gui.transition(owner, "t0").unwrap();
            assert!(snapshot.auto_play());
            assert_eq!(snapshot.auto_play_times(), 1);
            assert_eq!(snapshot.auto_play_delay(), 0.2);
            let mut transition = edit.transition_mut(owner, "t0").unwrap();
            assert_eq!(transition.set_auto_play(false), Ok(true));
            assert!(transition.stop(false, false));
            println!(
                "demo smoke PASSED: generated typed transition label edits, rendered values and duration, entity target, pause and resume without replay, autoplay configuration snapshots"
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

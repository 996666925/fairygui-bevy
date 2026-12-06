//! Entity-owned behavior for the six exported transition examples.
use crate::{demos::DemoController, ui::transition::*};
use bevy::prelude::*;
use fairygui_bevy::prelude::*;

#[derive(Component)]
struct Playback<L: GuiTransitionLabel> {
    owner: Entity,
    group: Option<Entity>,
    transition: GuiTransition<L>,
    first_update: bool,
    completed_generation: Option<u64>,
}

#[derive(Component)]
struct NumberTween {
    binding: PowerUp,
    elapsed: Option<f32>,
}

pub(super) fn install(app: &mut App) {
    app.add_systems(
        Update,
        (
            advance::<BossT0Label>,
            advance::<BossSkillT0Label>,
            advance::<TrapT0Label>,
            advance::<GoodHitT0Label>,
            advance::<PowerUpT0Label>,
            advance::<PathDemoT0Label>,
            advance_number,
        )
            .chain()
            .in_set(GuiSystems::Respond)
            .after(crate::advance_demo_behaviors),
    );
}

pub(super) fn initialize(
    commands: &mut Commands,
    objects: &mut GuiMut,
    gui: &GuiQuery,
    owner: Entity,
    group: Option<Entity>,
    index: usize,
) -> bool {
    // Newly materialized views receive transition snapshots later in Sync.
    if gui.transitions(owner).is_none() {
        return false;
    }
    macro_rules! bind {
        ($kind:ty) => {
            match <$kind>::bind(gui, owner) {
                Ok(binding) => start(
                    commands,
                    objects,
                    owner,
                    group,
                    binding.t_t0,
                    if index == 3 { 3 } else { 1 },
                ),
                Err(error) => {
                    warn!(?error, "transition demo binding failed");
                    false
                }
            }
        };
    }
    match index {
        0 => bind!(Boss),
        1 => bind!(BossSkill),
        2 => bind!(Trap),
        3 => bind!(GoodHit),
        4 => {
            let Ok(binding) = PowerUp::bind(gui, owner) else {
                return false;
            };
            let Some(mut value) = objects.get_mut(binding.value.entity()) else {
                return false;
            };
            value.set_text("10000");
            objects
                .get_mut(binding.add_value.entity())
                .unwrap()
                .set_text("+2000");
            if !start(commands, objects, owner, group, binding.t_t0, 1) {
                return false;
            }
            commands
                .entity(binding.root.entity())
                .insert(NumberTween {
                    binding,
                    elapsed: None,
                })
                .observe(start_number);
            true
        }
        5 => bind!(PathDemo),
        _ => false,
    }
}

fn start<L: GuiTransitionLabel>(
    commands: &mut Commands,
    objects: &mut GuiMut,
    owner: Entity,
    group: Option<Entity>,
    transition: GuiTransition<L>,
    times: i32,
) -> bool {
    if !transition.play(objects, times) {
        return false;
    }
    commands
        .entity(transition.entity())
        .insert(Playback {
            owner,
            group,
            transition,
            first_update: true,
            completed_generation: None,
        })
        .observe(on_complete::<L>);
    true
}

fn on_complete<L: GuiTransitionLabel>(
    event: On<GuiTransitionComplete>,
    gui: GuiQuery,
    mut samples: Query<&mut Playback<L>>,
) {
    let Ok(mut sample) = samples.get_mut(event.entity) else {
        return;
    };
    if event.transition == sample.transition.name()
        && sample.transition.state(&gui).is_some_and(|state| {
            !state.is_playing() && state.play_generation() == event.play_generation
        })
    {
        sample.completed_generation = Some(event.play_generation);
    }
}

fn start_number(event: On<GuiTransitionHook>, mut numbers: Query<&mut NumberTween>) {
    let Ok(mut number) = numbers.get_mut(event.entity) else {
        return;
    };
    if number.binding.t_t0.label(&event) == Some(PowerUpT0Label::PlayNumNow) && !event.hook.at_end {
        number.elapsed = Some(0.);
    }
}

fn advance<L: GuiTransitionLabel>(
    mut commands: Commands,
    gui: GuiQuery,
    mut objects: GuiMut,
    keys: Res<ButtonInput<KeyCode>>,
    mut controller: ResMut<DemoController>,
    mut samples: Query<&mut Playback<L>>,
) {
    for mut sample in &mut samples {
        let Some(snapshot) = sample.transition.state(&gui) else {
            continue;
        };
        let stopped =
            !sample.first_update && snapshot.play_generation() > 0 && !snapshot.is_playing();
        if sample.completed_generation == Some(snapshot.play_generation()) || stopped {
            commands.entity(sample.owner).despawn();
            // Only the active example owns this menu's visibility. A delayed
            // completion from an older view must never close a replacement.
            if controller.transition_sample_owner == Some(sample.owner) {
                controller.transition_sample = None;
                controller.transition_sample_owner = None;
                if let Some(group) = sample.group.and_then(|group| objects.get_mut(group)) {
                    let mut group = group;
                    group.set_visible(true);
                }
            }
            continue;
        }
        if sample.first_update {
            sample.first_update = false;
            continue;
        }
        if controller.transition_sample_owner != Some(sample.owner) {
            continue;
        }
        let Some(mut transition) = sample.transition.edit(&mut objects) else {
            continue;
        };
        if keys.just_pressed(KeyCode::Space) {
            transition.set_paused(!snapshot.is_paused());
        }
        if keys.just_pressed(KeyCode::ArrowUp) || keys.just_pressed(KeyCode::ArrowDown) {
            let factor = if keys.just_pressed(KeyCode::ArrowUp) {
                2.
            } else {
                0.5
            };
            transition.set_time_scale((snapshot.time_scale() * factor).clamp(0.25, 4.));
        }
        if keys.just_pressed(KeyCode::KeyR) {
            transition.play(TransitionPlayOptions {
                reversed: true,
                ..default()
            });
        }
    }
}

fn advance_number(time: Res<Time>, mut numbers: Query<&mut NumberTween>, mut objects: GuiMut) {
    for mut number in &mut numbers {
        let Some(elapsed) = &mut number.elapsed else {
            continue;
        };
        // The original example starts an independent linear GTween at its
        // label. Pausing or changing the main transition must not rescale it.
        *elapsed = (*elapsed + time.delta_secs()).min(0.3);
        let value = (10000. + 2000. * *elapsed / 0.3).floor() as i32;
        let done = *elapsed >= 0.3;
        if let Some(mut text) = objects.get_mut(number.binding.value.entity()) {
            text.set_text(value.to_string());
        }
        if done {
            number.elapsed = None;
        }
    }
}

#[cfg(test)]
#[path = "transition_demo_tests.rs"]
mod tests;

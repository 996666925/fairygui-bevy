//! Cooldown playback belongs to native tweens owned by its ECS view entities.
use crate::ui::cooldown::Main;
use bevy::prelude::*;
use fairygui_bevy::prelude::*;

#[derive(Component)]
pub(crate) struct Cooldown;

pub fn bind(
    mut commands: Commands,
    pages: Query<(Entity, &FairyGuiRoot), Without<Cooldown>>,
    gui: GuiQuery,
    mut edit: GuiMut,
) {
    for (owner, root) in &pages {
        if root.item_name != Main::ITEM_NAME
            || !root
                .asset
                .path()
                .is_some_and(|path| path.path().ends_with("Cooldown.fui"))
        {
            continue;
        }
        let Ok(binding) = Main::bind(&gui, owner) else {
            continue;
        };
        // GTween.to uses QuadOut by default; each bar has its own cycle.
        for (entity, start, end, duration) in [
            (binding.b0.entity(), 0., 100., 5.),
            (binding.b1.entity(), 10., 0., 10.),
        ] {
            let Some(mut object) = edit.get_mut(entity) else {
                continue;
            };
            object.set_progress(start);
            object.tween_with_options(
                GuiTweenTarget::Progress(end),
                GuiTweenOptions {
                    duration,
                    repeat: -1,
                    ..default()
                },
            );
        }
        for (entity, path) in [
            (binding.b0.entity(), "images/cooldown-k0.png"),
            (binding.b1.entity(), "images/cooldown-k1.png"),
        ] {
            if let Some(icon) = gui.child_by_name(entity, "icon") {
                if let Some(mut object) = edit.get_mut(icon) {
                    object.set_icon(path);
                }
            }
        }
        commands.entity(owner).insert(Cooldown);
    }
}

#[cfg(test)]
#[path = "cooldown_demo_tests.rs"]
mod tests;

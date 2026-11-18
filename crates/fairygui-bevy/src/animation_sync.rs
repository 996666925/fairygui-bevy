//! Native movie phase synchronization through ready ECS controls.
use crate::{
    FairyGuiRoot, FairyGuiWindow, GuiAnimationState, GuiIcon, GuiRuntime,
    core::{object::GObjectId, widget::ControlData},
    movie::MovieClipPlayer,
    properties::{InitialNativeValues, NativeValue},
    runtime::{MovieSource, edit::GuiObjectResolver},
};
use bevy::{ecs::system::SystemParam, prelude::*};

/// Direct movie operations for systems and observers. `sync_status` copies
/// native playback phase immediately; ECS snapshots and textures refresh in
/// Sync. Use a ParamSet with GuiMut or mutable root/window/playback/icon queries.
#[derive(SystemParam)]
pub struct GuiAnimations<'w, 's> {
    runtime: NonSendMut<'w, GuiRuntime>,
    resolver: GuiObjectResolver<'w, 's>,
    roots: Query<'w, 's, (Entity, &'static FairyGuiRoot)>,
    windows: Query<'w, 's, (Entity, &'static FairyGuiWindow)>,
    players: Query<'w, 's, (&'static mut MovieClipPlayer, Option<&'static MovieSource>)>,
    icons: Query<'w, 's, (&'static GuiIcon, Option<&'static NativeValue<GuiIcon>>)>,
    properties: Query<
        'w,
        's,
        (
            &'static GuiAnimationState,
            Option<&'static mut NativeValue<GuiAnimationState>>,
        ),
    >,
    initial: ResMut<'w, InitialNativeValues<GuiAnimationState>>,
}

impl std::fmt::Debug for GuiAnimations<'_, '_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GuiAnimations").finish_non_exhaustive()
    }
}

impl GuiAnimations<'_, '_> {
    /// Copy frame, fractional frame time, swing direction and repeat-delay
    /// phase, preserving the target's Playing, speed, range and completion state.
    /// Frame indices are clamped to the target's timeline. Movie-backed Loaders
    /// are accepted too. Both arguments accept a ready view or current owner.
    /// Pending, stale, non-movie and copied GObjectRef entities return false,
    /// without changing either control or queuing a retry. Pending playback
    /// component writes and direct playback operations are consumed first.
    pub fn sync_status(&mut self, target: Entity, source: Entity) -> bool {
        let Some((target_object, target_view)) = self.ready(target) else {
            return false;
        };
        let Some((source_object, source_view)) = self.ready(source) else {
            return false;
        };
        self.consume(source_object, source_view);
        if target_object != source_object {
            self.consume(target_object, target_view);
        }
        if target_view == source_view {
            let Ok((mut player, _)) = self.players.get_mut(source_view) else {
                return false;
            };
            crate::movie::apply_controls(self.runtime.store_mut(), source_object, &mut player);
            self.runtime
                .store_mut()
                .report_animation_frame(source_object, player.frame() as i32);
        } else {
            let Ok([(mut source, _), (mut target, _)]) =
                self.players.get_many_mut([source_view, target_view])
            else {
                return false;
            };
            crate::movie::apply_controls(self.runtime.store_mut(), source_object, &mut source);
            crate::movie::apply_controls(self.runtime.store_mut(), target_object, &mut target);
            target.sync_status(&source);
            self.runtime
                .store_mut()
                .report_animation_frame(source_object, source.frame() as i32);
            self.runtime
                .store_mut()
                .report_animation_frame(target_object, target.frame() as i32);
        }
        true
    }

    fn ready(&self, entity: Entity) -> Option<(GObjectId, Entity)> {
        let (object, view) = self.resolver.view(&self.runtime, entity)?;
        let (_, source) = self.players.get(view).ok()?;
        let item = self.runtime.store().object(object)?;
        self.runtime.store().animation_state(object)?;
        if let ControlData::Loader(data) = item.control() {
            if !source.is_some_and(|source| {
                source.url == data.url.as_deref().unwrap_or_default()
                    && source.context == *item.resource_context()
            }) {
                return None;
            }
            let native = GuiIcon::new(data.url.as_deref().unwrap_or_default());
            if self.pending_icon(view, object, true, &native)
                || self
                    .owners(object)
                    .into_iter()
                    .any(|owner| self.pending_icon(owner, object, false, &native))
            {
                return None;
            }
        }
        Some((object, view))
    }

    fn pending_icon(
        &self,
        entity: Entity,
        object: GObjectId,
        is_view: bool,
        native: &GuiIcon,
    ) -> bool {
        self.icons.get(entity).is_ok_and(|(value, baseline)| {
            baseline.map_or(value != native, |baseline| {
                baseline.has_pending(value, object, is_view, native)
            })
        })
    }

    fn owners(&self, object: GObjectId) -> Vec<Entity> {
        self.roots
            .iter()
            .filter_map(|(owner, source)| {
                (self.runtime.ecs_root_source_matches(owner, source)
                    && self.runtime.ecs_root_object(owner) == Some(object))
                .then_some(owner)
            })
            .chain(self.windows.iter().filter_map(|(owner, source)| {
                (self.runtime.ecs_window_source_matches(owner, source)
                    && self.runtime.ecs_window_object(owner) == Some(object))
                .then_some(owner)
            }))
            .collect()
    }

    fn consume(&mut self, object: GObjectId, view: Entity) {
        for owner in self.owners(object) {
            self.consume_property(owner, object, false);
        }
        self.consume_property(view, object, true);
    }

    fn consume_property(&mut self, entity: Entity, object: GObjectId, is_view: bool) {
        if let Ok((value, baseline)) = self.properties.get_mut(entity) {
            if let Some(mut baseline) = baseline {
                baseline.apply_pending(value, object, is_view, &mut self.runtime);
            } else {
                self.initial
                    .apply_pending(entity, value, object, is_view, &mut self.runtime);
            }
        }
    }
}

pub(crate) fn sync_world(world: &mut World, target: Entity, source: Entity) -> bool {
    use bevy::ecs::system::RunSystemOnce;
    if world.get_non_send::<GuiRuntime>().is_none() {
        return false;
    }
    world.init_resource::<InitialNativeValues<GuiAnimationState>>();
    world
        .run_system_once_with(
            |In((target, source)): In<(Entity, Entity)>, mut animations: GuiAnimations| {
                animations.sync_status(target, source)
            },
            (target, source),
        )
        .unwrap_or(false)
}

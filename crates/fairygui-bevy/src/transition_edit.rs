//! Immediate named transition editing using ECS owner and target identities.
use crate::runtime::{GuiRuntime, edit::GuiObjectResolver};
use bevy::prelude::*;
use fairygui_core::object::GObjectId;
pub use fairygui_core::transition::{
    TransitionEditError, TransitionEditValue, TransitionListenerId, TransitionPlayOptions,
};

#[cfg(test)]
#[path = "ecs_transition_edit_tests.rs"]
mod tests;

/// Borrowed editor for one ready named transition. Changes apply immediately;
/// GuiTransitions and rendered properties are refreshed by synchronization.
/// Owner and target arguments accept current root/window owners or their views.
/// This editor never queues retries for pending or replaced entities.
pub struct GuiTransitionMut<'a, 'w, 's> {
    pub(crate) runtime: &'a mut GuiRuntime,
    pub(crate) resolver: &'a GuiObjectResolver<'w, 's>,
    pub(crate) owner: GObjectId,
    pub(crate) name: String,
}
impl std::fmt::Debug for GuiTransitionMut<'_, '_, '_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GuiTransitionMut")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}
impl GuiTransitionMut<'_, '_, '_> {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn matches_label_names(&self, expected: &[&str]) -> bool {
        self.runtime
            .store()
            .transition_matches_label_names(self.owner, &self.name, expected)
            == Some(true)
    }

    /// Change every matching start/end value. Existing tween samples remain
    /// intact until the next repetition; pending discrete cues read live values.
    pub fn set_value(
        &mut self,
        label: &str,
        value: TransitionEditValue,
    ) -> Result<usize, TransitionEditError> {
        self.runtime
            .store_mut()
            .set_transition_value(self.owner, &self.name, label, value)
    }

    /// Change matching start-label tween durations, preserving nominal total duration.
    pub fn set_duration(
        &mut self,
        label: &str,
        seconds: f32,
    ) -> Result<usize, TransitionEditError> {
        self.runtime
            .store_mut()
            .set_transition_duration(self.owner, &self.name, label, seconds)
    }

    /// Redirect matching start-label items to a ready entity, including while
    /// playing. Only the owning component or its direct children are valid
    /// targets. None targets the owning component. Invalid entities
    /// return InvalidTarget without changing existing bindings.
    pub fn set_target(
        &mut self,
        label: &str,
        target: Option<Entity>,
    ) -> Result<usize, TransitionEditError> {
        let target = match target {
            Some(entity) => Some(
                self.resolver
                    .object(self.runtime, entity)
                    .ok_or(TransitionEditError::InvalidTarget)?,
            ),
            None => None,
        };
        if let Some(target) = target
            && target != self.owner
            && self
                .runtime
                .store()
                .object(target)
                .is_none_or(|object| object.parent() != Some(self.owner))
        {
            return Err(TransitionEditError::InvalidTarget);
        }
        self.runtime
            .store_mut()
            .set_transition_target(self.owner, &self.name, label, target)
    }

    /// Bind a listener ID to the first matching start/end label. Observe
    /// GuiTransitionCallback on the owner view; ordinary label events remain active.
    pub fn set_hook(
        &mut self,
        label: &str,
        listener: Option<TransitionListenerId>,
    ) -> Result<(), TransitionEditError> {
        self.runtime
            .store_mut()
            .set_transition_hook(self.owner, &self.name, label, listener)
    }

    pub fn clear_hooks(&mut self) -> Result<(), TransitionEditError> {
        self.runtime
            .store_mut()
            .clear_transition_hooks(self.owner, &self.name)
    }

    pub fn label_time(&self, label: &str) -> Option<f32> {
        self.runtime
            .store()
            .transition_label_time(self.owner, &self.name, label)
    }

    /// Enable stage-triggered playback, with native defaults: infinite repetitions
    /// and no delay. An unchanged enabled flag preserves the previous options.
    pub fn set_auto_play(&mut self, enabled: bool) -> Result<bool, TransitionEditError> {
        self.runtime
            .store_mut()
            .set_transition_auto_play(self.owner, &self.name, enabled)
    }

    pub fn set_auto_play_with_options(
        &mut self,
        enabled: bool,
        times: i32,
        delay: f32,
    ) -> Result<bool, TransitionEditError> {
        self.runtime
            .store_mut()
            .set_transition_auto_play_with_options(self.owner, &self.name, enabled, times, delay)
    }

    pub fn play(&mut self, options: TransitionPlayOptions) -> bool {
        self.runtime
            .store_mut()
            .play_transition_with_options(self.owner, &self.name, options)
    }

    /// Stop this playback, optionally applying final values and processing its
    /// completion callback. Neither option removes the exported transition.
    pub fn stop(&mut self, complete: bool, process_callback: bool) -> bool {
        self.runtime.store_mut().stop_transition_with_options(
            self.owner,
            &self.name,
            complete,
            process_callback,
        )
    }

    pub fn set_paused(&mut self, paused: bool) -> bool {
        self.runtime
            .store_mut()
            .set_transition_paused(self.owner, &self.name, paused)
    }

    pub fn set_time_scale(&mut self, scale: f32) -> bool {
        self.runtime
            .store_mut()
            .set_transition_time_scale(self.owner, &self.name, scale)
    }

    /// Change the remaining native repetition count without restarting playback.
    pub fn change_play_times(&mut self, times: i32) -> bool {
        self.runtime
            .store_mut()
            .change_transition_play_times(self.owner, &self.name, times)
    }
}

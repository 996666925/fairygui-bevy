//! Type-safe editing for labels emitted by fairygui-build.
use crate::{
    GuiTransitionLabel, GuiTransitionMut, TransitionEditError, TransitionEditValue,
    TransitionListenerId, TransitionPlayOptions,
};
use bevy::prelude::Entity;
use std::marker::PhantomData;

/// A borrowed transition whose label arguments belong to its generated enum.
/// Non-label playback controls use the same native behavior as GuiTransitionMut.
///
/// ```compile_fail
/// use fairygui_bevy::{GuiTypedTransitionMut, GuiTransitionLabel, TransitionEditValue};
/// #[derive(Debug, Clone, Copy)]
/// enum First { Move }
/// #[derive(Debug, Clone, Copy)]
/// enum Second { Move }
/// impl GuiTransitionLabel for First {
///     const LABELS: &'static [&'static str] = &["move"];
///     fn name(self) -> &'static str { "move" }
///     fn from_name(_: &str) -> Option<Self> { Some(Self::Move) }
/// }
/// fn wrong(editor: &mut GuiTypedTransitionMut<'_, '_, '_, First>) {
///     editor.set_value(Second::Move, TransitionEditValue::Scalar(1.0));
/// }
/// ```
pub struct GuiTypedTransitionMut<'a, 'w, 's, L: GuiTransitionLabel> {
    inner: GuiTransitionMut<'a, 'w, 's>,
    marker: PhantomData<fn() -> L>,
}
impl<L: GuiTransitionLabel> std::fmt::Debug for GuiTypedTransitionMut<'_, '_, '_, L> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.inner.fmt(f)
    }
}
impl<'a, 'w, 's, L: GuiTransitionLabel> GuiTypedTransitionMut<'a, 'w, 's, L> {
    pub(crate) fn new(inner: GuiTransitionMut<'a, 'w, 's>) -> Self {
        Self {
            inner,
            marker: PhantomData,
        }
    }
    pub fn name(&self) -> &str {
        self.inner.name()
    }
    pub fn set_value(
        &mut self,
        label: L,
        value: TransitionEditValue,
    ) -> Result<usize, TransitionEditError> {
        self.inner.set_value(label.name(), value)
    }
    pub fn set_duration(&mut self, label: L, seconds: f32) -> Result<usize, TransitionEditError> {
        self.inner.set_duration(label.name(), seconds)
    }
    pub fn set_target(
        &mut self,
        label: L,
        target: Option<Entity>,
    ) -> Result<usize, TransitionEditError> {
        self.inner.set_target(label.name(), target)
    }
    pub fn set_hook(
        &mut self,
        label: L,
        listener: Option<TransitionListenerId>,
    ) -> Result<(), TransitionEditError> {
        self.inner.set_hook(label.name(), listener)
    }
    pub fn label_time(&self, label: L) -> Option<f32> {
        self.inner.label_time(label.name())
    }
    pub fn clear_hooks(&mut self) -> Result<(), TransitionEditError> {
        self.inner.clear_hooks()
    }
    pub fn play(&mut self, options: TransitionPlayOptions) -> bool {
        self.inner.play(options)
    }
    pub fn stop(&mut self, complete: bool, process_callback: bool) -> bool {
        self.inner.stop(complete, process_callback)
    }
    pub fn set_paused(&mut self, paused: bool) -> bool {
        self.inner.set_paused(paused)
    }
    pub fn set_time_scale(&mut self, scale: f32) -> bool {
        self.inner.set_time_scale(scale)
    }
    pub fn change_play_times(&mut self, times: i32) -> bool {
        self.inner.change_play_times(times)
    }
    pub fn set_auto_play(&mut self, enabled: bool) -> Result<bool, TransitionEditError> {
        self.inner.set_auto_play(enabled)
    }
    pub fn set_auto_play_with_options(
        &mut self,
        enabled: bool,
        times: i32,
        delay: f32,
    ) -> Result<bool, TransitionEditError> {
        self.inner.set_auto_play_with_options(enabled, times, delay)
    }
}

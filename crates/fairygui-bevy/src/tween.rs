//! Typed property endpoints for entity-addressed native tweens.
pub use crate::core::transition::{TweenProperty as GuiTweenProperty, TweenState as GuiTweenState};

/// Active property tweens projected onto the control view. Refreshed before
/// input dispatch and during Sync; use GuiMut::tween_mut for immediate edits.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct GuiTweens(Vec<GuiTweenState>);
impl GuiTweens {
    pub fn get(&self, property: GuiTweenProperty) -> Option<&GuiTweenState> {
        self.0.iter().find(|state| state.property() == property)
    }
    pub fn iter(&self) -> impl Iterator<Item = &GuiTweenState> {
        self.0.iter()
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

pub(crate) fn sync_states(
    mut commands: Commands,
    runtime: NonSend<crate::GuiRuntime>,
    objects: Query<(Entity, &crate::runtime::GObjectRef, Option<&GuiTweens>)>,
) {
    for (entity, reference, current) in &objects {
        if runtime.entity_of(reference.0) != Some(entity) {
            continue;
        }
        let next = GuiTweens(runtime.store().tween_states(reference.0));
        if next.is_empty() {
            if current.is_some() {
                commands.entity(entity).remove::<GuiTweens>();
            }
        } else if current != Some(&next) {
            commands.entity(entity).insert(next);
        }
    }
}

/// Immediate access to one live property tween. Dropping this borrow does not
/// stop playback. It does not retain an old tween after replacement.
pub struct GuiTweenMut<'a> {
    pub(crate) runtime: &'a mut crate::GuiRuntime,
    pub(crate) object: crate::core::GObjectId,
    pub(crate) property: GuiTweenProperty,
}
impl std::fmt::Debug for GuiTweenMut<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GuiTweenMut")
            .field("property", &self.property)
            .finish_non_exhaustive()
    }
}
impl GuiTweenMut<'_> {
    pub fn state(&self) -> Option<GuiTweenState> {
        self.runtime.store().tween_state(self.object, self.property)
    }
    /// Change cycle duration without resetting elapsed time.
    /// Takes effect on the next seek or advance, preserving elapsed time and the current sample.
    pub fn set_duration(&mut self, value: f32) -> bool {
        self.runtime
            .store_mut()
            .set_tween_duration(self.object, self.property, value)
    }

    /// Change initial delay without resetting elapsed time.
    /// Takes effect on the next seek or advance, preserving elapsed time and the current sample.
    pub fn set_delay(&mut self, value: f32) -> bool {
        self.runtime
            .store_mut()
            .set_tween_delay(self.object, self.property, value)
    }

    /// Change easing without applying a new sample immediately.
    /// Takes effect on the next seek or advance, preserving elapsed time and the current sample.
    pub fn set_ease(&mut self, value: i32) -> bool {
        self.runtime
            .store_mut()
            .set_tween_ease(self.object, self.property, value)
    }

    /// Change Back overshoot or Elastic amplitude.
    /// Takes effect on the next seek or advance, preserving elapsed time and the current sample.
    pub fn set_ease_overshoot_or_amplitude(&mut self, value: f32) -> bool {
        self.runtime
            .store_mut()
            .set_tween_ease_overshoot_or_amplitude(self.object, self.property, value)
    }

    /// Change Elastic period; zero selects the native default.
    /// Takes effect on the next seek or advance, preserving elapsed time and the current sample.
    pub fn set_ease_period(&mut self, value: f32) -> bool {
        self.runtime
            .store_mut()
            .set_tween_ease_period(self.object, self.property, value)
    }

    /// Change additional cycles and yoyo; negative counts loop forever.
    /// Takes effect on the next seek or advance, preserving elapsed time and the current sample.
    pub fn set_repeat(&mut self, value: i32, yoyo: bool) -> bool {
        self.runtime
            .store_mut()
            .set_tween_repeat(self.object, self.property, value, yoyo)
    }

    /// Change rounding for subsequent samples; shake ignores this option.
    /// Takes effect on the next seek or advance, preserving elapsed time and the current sample.
    pub fn set_snapping(&mut self, value: bool) -> bool {
        self.runtime
            .store_mut()
            .set_tween_snapping(self.object, self.property, value)
    }

    pub fn set_paused(&mut self, paused: bool) -> bool {
        self.runtime
            .store_mut()
            .set_tween_paused(self.object, self.property, paused)
    }
    /// Change truncation without resampling; applied at the next seek or advance.
    /// None disables it. An already-completed seek remains completed until reseeked.
    pub fn set_breakpoint(&mut self, seconds: Option<f32>) -> bool {
        self.runtime
            .store_mut()
            .set_tween_breakpoint(self.object, self.property, seconds)
    }
    pub fn set_time_scale(&mut self, scale: f32) -> bool {
        self.runtime
            .store_mut()
            .set_tween_time_scale(self.object, self.property, scale)
    }
    /// Seek from the start including delay. Invalid times leave playback intact.
    /// Completion is published on the next nonpaused, nonzero advance.
    pub fn seek(&mut self, seconds: f32) -> bool {
        self.runtime
            .store_mut()
            .seek_tween(self.object, self.property, seconds)
    }
    /// Apply the native final sample and publish one GuiTweenComplete in Sync.
    pub fn finish(&mut self) -> bool {
        self.runtime
            .store_mut()
            .finish_tween(self.object, self.property)
    }
    /// Keep the current value and suppress pending completion.
    pub fn stop(&mut self) {
        self.runtime
            .store_mut()
            .kill_tween_property(self.object, self.property);
    }
}
#[cfg(test)]
#[path = "ecs_tween_breakpoint_tests.rs"]
mod breakpoint_tests;
#[cfg(test)]
#[path = "ecs_tween_config_tests.rs"]
mod config_tests;
#[cfg(test)]
#[path = "ecs_tween_control_tests.rs"]
mod control_tests;
#[cfg(test)]
#[path = "ecs_tween_ease_tests.rs"]
mod ease_tests;
#[cfg(test)]
#[path = "ecs_tween_options_tests.rs"]
mod options_tests;
#[cfg(test)]
#[path = "ecs_tween_shake_tests.rs"]
mod shake_tests;
#[cfg(test)]
#[path = "ecs_tween_tests.rs"]
mod tests;
#[cfg(test)]
#[path = "ecs_tween_visual_tests.rs"]
mod visual_tests;
use crate::core::transition::{Tween, TweenValue};
use bevy::prelude::*;

/// Natural completion on the control view entity, after Sync has published the
/// final geometry. Observe the view, including when the command used its root
/// owner. Stop, replacement and disposal suppress unconsumed completions.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuiTweenComplete {
    pub entity: Entity,
    pub property: GuiTweenProperty,
    /// All configured cycles reached their natural end. False on truncation or
    /// a forced finish of infinite playback.
    pub all_completed: bool,
}

pub(crate) fn emit_completions(mut runtime: NonSendMut<crate::GuiRuntime>, mut commands: Commands) {
    for completion in runtime.store_mut().take_tween_completions() {
        if let Some(entity) = runtime.entity_of(completion.owner) {
            commands.trigger(GuiTweenComplete {
                entity,
                property: completion.property,
                all_completed: completion.all_completed,
            });
        }
    }
}

/// Playback settings for a native property tween. Each repeat is an additional
/// cycle; negative counts loop forever. The default easing is native QuadOut.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GuiTweenOptions {
    pub duration: f32,
    pub delay: f32,
    /// Truncate at this playback time, excluding delay; None plays all cycles.
    pub breakpoint: Option<f32>,
    pub ease: i32,
    /// Elastic amplitude or back overshoot; native default is 1.70158.
    pub ease_overshoot_or_amplitude: f32,
    /// Elastic period in seconds; zero selects the native duration ratio.
    pub ease_period: f32,
    pub repeat: i32,
    pub yoyo: bool,
    pub snapping: bool,
    pub time_scale: f32,
}
impl Default for GuiTweenOptions {
    fn default() -> Self {
        Self {
            duration: 0.,
            delay: 0.,
            breakpoint: None,
            ease: 5,
            ease_overshoot_or_amplitude: 1.70158,
            ease_period: 0.,
            repeat: 0,
            yoyo: false,
            snapping: false,
            time_scale: 1.,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum GuiTweenTarget {
    Position(Vec2),
    Size(Vec2),
    Scale(Vec2),
    Alpha(f32),
    Rotation(f32),
    /// Raw progress value; visual clamping remains the progress control's job.
    Progress(f32),
    /// Native byte-channel color interpolation through the control color setter.
    Color(Color),
    /// Absolute local positions sampled from a native FairyGUI path.
    /// Shares the XY property with Position, so either replaces the other.
    Path(crate::core::transition::GPath),
    /// Shake around the current local position, sharing XY with Position/Path.
    /// Finite completion restores this starting position.
    Shake {
        amplitude: f32,
    },
}
impl GuiTweenTarget {
    pub(crate) fn apply(
        self,
        store: &mut crate::core::object::ObjectStore,
        object: crate::core::GObjectId,
        options: GuiTweenOptions,
    ) -> bool {
        if options
            .breakpoint
            .is_some_and(|time| !time.is_finite() || time < 0.)
            || !options.ease_overshoot_or_amplitude.is_finite()
            || !options.ease_period.is_finite()
            || !options.duration.is_finite()
            || options.duration < 0.
            || !options.delay.is_finite()
            || options.delay < 0.
            || !options.time_scale.is_finite()
            || options.time_scale < 0.
        {
            return false;
        }
        let Some(source) = store.object(object) else {
            return false;
        };
        let value = |x, y| TweenValue { x, y, ..default() };
        let mut path = None;
        let mut shake = None;
        let (property, start, end) = match self {
            Self::Position(end) if end.is_finite() => (
                GuiTweenProperty::Xy,
                value(source.x(), source.y()),
                value(end.x, end.y),
            ),
            Self::Size(end) if end.is_finite() && end.min_element() >= 0. => (
                GuiTweenProperty::Size,
                value(source.width(), source.height()),
                value(end.x, end.y),
            ),
            Self::Scale(end) if end.is_finite() => (
                GuiTweenProperty::Scale,
                value(source.scale_x(), source.scale_y()),
                value(end.x, end.y),
            ),
            Self::Alpha(end) if end.is_finite() => (
                GuiTweenProperty::Alpha,
                value(source.alpha(), 0.),
                value(end.clamp(0., 1.), 0.),
            ),
            Self::Rotation(end) if end.is_finite() => (
                GuiTweenProperty::Rotation,
                value(source.rotation(), 0.),
                value(end, 0.),
            ),
            Self::Progress(end) if end.is_finite() => {
                let Some(start) = store.progress_value(object) else {
                    return false;
                };
                let start = start as f32;
                if !start.is_finite() {
                    return false;
                }
                (GuiTweenProperty::Progress, value(start, 0.), value(end, 0.))
            }
            Self::Color(end) => {
                let Some(end) = crate::text_format::native_color(end) else {
                    return false;
                };
                let Some(start) = store.object_color(object) else {
                    return false;
                };
                let mut start_value = TweenValue::default();
                let mut end_value = TweenValue::default();
                start_value.set_color(start.to_argb());
                end_value.set_color(end.to_argb());
                (GuiTweenProperty::Color, start_value, end_value)
            }
            Self::Shake { amplitude } if amplitude.is_finite() => {
                let start = value(source.x(), source.y());
                shake = Some(amplitude);
                (GuiTweenProperty::Xy, start, start)
            }
            Self::Path(curve) if curve.is_finite() => {
                let start = value(source.x(), source.y());
                path = Some(curve);
                (GuiTweenProperty::Xy, start, start)
            }
            _ => return false,
        };
        store.kill_tween_property(object, property);
        let mut tween = Tween::new(object, property)
            .from_to(start, end)
            .with_duration(options.duration)
            .with_delay(options.delay)
            .with_breakpoint(options.breakpoint)
            .with_ease(options.ease)
            .with_ease_overshoot_or_amplitude(options.ease_overshoot_or_amplitude)
            .with_ease_period(options.ease_period)
            .with_repeat(options.repeat, options.yoyo)
            .with_snapping(options.snapping)
            .with_time_scale(options.time_scale);
        if let Some(path) = path {
            tween = tween.along_path(path);
        }
        if let Some(amplitude) = shake {
            tween = tween.with_shake(amplitude);
        }
        if options.duration == 0. && options.delay == 0. && options.time_scale > 0. {
            tween.advance(store, f32::EPSILON);
        }
        store.add_tween(tween);
        true
    }
}

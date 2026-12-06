//! Typed property endpoints for entity-addressed native tweens.
pub use crate::core::transition::TweenProperty as GuiTweenProperty;
#[cfg(test)]
#[path = "ecs_tween_options_tests.rs"]
mod options_tests;
#[cfg(test)]
#[path = "ecs_tween_tests.rs"]
mod tests;
use crate::core::transition::{Tween, TweenValue};
use bevy::prelude::*;

/// Natural completion on the control view entity, after Sync has published the
/// final geometry. Observe the view, including when the command used its root
/// owner. Stop, replacement and disposal suppress unconsumed completions.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuiTweenComplete {
    pub entity: Entity,
    pub property: GuiTweenProperty,
}

pub(crate) fn emit_completions(mut runtime: NonSendMut<crate::GuiRuntime>, mut commands: Commands) {
    for (object, property) in runtime.store_mut().take_tween_completions() {
        if let Some(entity) = runtime.entity_of(object) {
            commands.trigger(GuiTweenComplete { entity, property });
        }
    }
}

/// Playback settings for a native property tween. Each repeat is an additional
/// cycle; negative counts loop forever. The default easing is native QuadOut.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GuiTweenOptions {
    pub duration: f32,
    pub delay: f32,
    pub ease: i32,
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
            ease: 5,
            repeat: 0,
            yoyo: false,
            snapping: false,
            time_scale: 1.,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GuiTweenTarget {
    Position(Vec2),
    Size(Vec2),
    Scale(Vec2),
    Alpha(f32),
    Rotation(f32),
    /// Raw progress value; visual clamping remains the progress control's job.
    Progress(f32),
}
impl GuiTweenTarget {
    pub(crate) fn apply(
        self,
        store: &mut crate::core::object::ObjectStore,
        object: crate::core::GObjectId,
        options: GuiTweenOptions,
    ) -> bool {
        if !options.duration.is_finite()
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
            _ => return false,
        };
        store.kill_tween_property(object, property);
        let mut tween = Tween::new(object, property)
            .from_to(start, end)
            .with_duration(options.duration)
            .with_delay(options.delay)
            .with_ease(options.ease)
            .with_repeat(options.repeat, options.yoyo)
            .with_snapping(options.snapping)
            .with_time_scale(options.time_scale);
        if options.duration == 0. && options.delay == 0. && options.time_scale > 0. {
            tween.advance(store, f32::EPSILON);
        }
        store.add_tween(tween);
        true
    }
}

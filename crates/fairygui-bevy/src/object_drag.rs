//! ECS configuration for moving a retained control itself.
use super::*;
use crate::GuiDragSource;

#[cfg(test)]
#[path = "ecs_object_drag_tests.rs"]
mod tests;

/// Enable pointer movement of a control view or root/window owner's view.
/// Owner configuration waits for materialization and follows template replacement;
/// a view's configuration takes precedence. Bounds are logical stage pixels,
/// matching native GObject.dragBounds. Removing the component cancels the gesture.
/// A GuiDragSource on the same control takes precedence and moves its proxy.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq)]
pub struct GuiDraggable {
    pub bounds: Option<GuiDragBounds>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GuiDragBounds {
    Stage(fairygui_core::geom::Rect),
    /// A control view or current root/window owner's rectangle, converted to
    /// stage coordinates each frame. Missing/unresolvable bounds disable
    /// movement until ready; invalidation ends an active gesture.
    Control(Entity),
}

/// Read-only motion state on configured or actively dragged owners and their views.
/// Unconfigured objects expose this component only while actively dragged. Refreshed before Publish and
/// after Sync; false while the pointer is still below its movement threshold.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct GuiObjectDragState {
    dragging: bool,
    touch_id: Option<u64>,
}
impl GuiObjectDragState {
    pub fn is_dragging(&self) -> bool {
        self.dragging
    }
    pub fn touch_id(&self) -> Option<u64> {
        self.touch_id
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Binding {
    entity: Entity,
    pub bounds: Option<fairygui_core::geom::Rect>,
}
#[derive(Debug, Clone, Copy)]
pub(crate) struct Active {
    pub touch_id: Option<u64>,
    pub position: Vec2,
    pub kind: Kind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Configured,
    Window,
    Programmatic,
}

pub(crate) fn prepare_object_drags(
    sources: Query<Entity, With<GuiDragSource>>,
    configurations: Query<(Entity, &GuiDraggable, Has<GObjectRef>)>,
    resolver: edit::GuiObjectResolver,
    mut runtime: NonSendMut<GuiRuntime>,
) {
    runtime.object_drag_bindings.clear();
    runtime.drag_source_bindings.clear();
    for entity in &sources {
        if let Some((object, _)) = resolver.view(&runtime, entity) {
            runtime.drag_source_bindings.insert(object);
        }
    }
    let mut effective = HashMap::new();
    for (entity, draggable, view) in &configurations {
        let Some(object) = resolver.object(&runtime, entity) else {
            continue;
        };
        let Some(target) = runtime.entity_of(object) else {
            continue;
        };
        if view && entity != target {
            continue;
        }
        let entry = effective.entry(object).or_insert((view, target, draggable));
        if view {
            *entry = (true, target, draggable);
        }
    }
    for (object, (_, entity, draggable)) in effective {
        if let Some(bounds) = resolve_bounds(&runtime, &resolver, draggable.bounds) {
            runtime
                .object_drag_bindings
                .insert(object, Binding { entity, bounds });
        }
    }

    let invalid: Vec<_> = runtime
        .active_object_drags
        .keys()
        .copied()
        .filter(|&owner| match runtime.active_object_drags[&owner].kind {
            Kind::Configured => !runtime.object_drag_eligible(owner),
            Kind::Window => !runtime.window_drag_eligible(owner),
            Kind::Programmatic => false,
        })
        .collect();
    for owner in invalid {
        runtime.end_object_drag(owner);
    }
}

/// Resolve both automatic and explicit movement limits with identical validation.
pub(crate) fn resolve_bounds(
    runtime: &GuiRuntime,
    resolver: &edit::GuiObjectResolver,
    bounds: Option<GuiDragBounds>,
) -> Option<Option<fairygui_core::geom::Rect>> {
    let rect = match bounds {
        None => return Some(None),
        Some(GuiDragBounds::Stage(rect)) => rect,
        Some(GuiDragBounds::Control(entity)) => {
            let target = resolver.object(runtime, entity)?;
            let object = runtime.store().object(target)?;
            let rect = runtime.store().local_to_global_rect(
                target,
                fairygui_core::geom::Rect::new(0., 0., object.width(), object.height()),
            )?;
            if let Some(stage) = runtime.root_container() {
                runtime.store().global_to_local_rect(stage, rect)?
            } else {
                rect
            }
        }
    };
    ([rect.x, rect.y, rect.width, rect.height]
        .iter()
        .all(|v| v.is_finite())
        && rect.width >= 0.
        && rect.height >= 0.)
        .then_some(Some(rect))
}

impl GuiRuntime {
    pub(crate) fn object_drag_eligible(&self, owner: GObjectId) -> bool {
        if self
            .active_object_drags
            .values()
            .any(|drag| drag.kind == Kind::Programmatic)
        {
            return false;
        }
        self.object_drag_bindings
            .get(&owner)
            .is_some_and(|binding| {
                self.entity_of(owner) == Some(binding.entity)
                    && !self.drag_source_bindings.contains(&owner)
                    && crate::input::eligible(self, owner)
            })
    }

    pub(crate) fn window_drag_eligible(&self, owner: GObjectId) -> bool {
        self.window_index(owner)
            .and_then(|index| self.window(index))
            .is_some_and(|window| window.is_showing() && window.is_draggable())
            && crate::input::eligible(self, owner)
    }

    pub(crate) fn update_object_drag(&mut self, owner: GObjectId, active: Active) {
        self.active_object_drags.insert(owner, active);
        if let Some(index) = self.window_index(owner) {
            self.windows[index].set_dragging(true);
        }
    }

    pub(crate) fn clear_object_drag(&mut self, owner: GObjectId) -> Option<Active> {
        let active = self.active_object_drags.remove(&owner);
        if active.is_some()
            && let Some(index) = self.window_index(owner)
        {
            self.windows[index].end_drag();
        }
        active
    }

    pub(crate) fn object_drag_event(
        &mut self,
        owner: GObjectId,
        kind: fairygui_core::object::EventKind,
        active: Active,
    ) {
        if !self.store.contains(owner) {
            return;
        }
        let mut event = fairygui_core::object::UiEvent::new(kind, owner).with_pointer(
            fairygui_core::Point::new(active.position.x, active.position.y),
        );
        event.touch_id = active.touch_id;
        self.dispatch_event(event);
    }

    pub(crate) fn end_object_drag(&mut self, owner: GObjectId) {
        if let Some(active) = self.clear_object_drag(owner) {
            self.object_drag_event(owner, fairygui_core::object::EventKind::DragEnd, active);
        }
    }
}

type DragStateViews<'w, 's> = Query<
    'w,
    's,
    (Entity, Option<&'static GuiObjectDragState>),
    Or<(
        With<GuiDraggable>,
        With<GObjectRef>,
        With<GuiObjectDragState>,
        With<FairyGuiRoot>,
        With<windows::FairyGuiWindow>,
    )>,
>;

pub(crate) fn sync_object_drag_state(
    mut commands: Commands,
    runtime: NonSend<GuiRuntime>,
    configurations: Query<Entity, With<GuiDraggable>>,
    controls: DragStateViews,
    resolver: edit::GuiObjectResolver,
) {
    let configured: std::collections::HashSet<_> = configurations
        .iter()
        .filter_map(|entity| resolver.object(&runtime, entity))
        .collect();
    for (entity, current) in &controls {
        let object = resolver.object(&runtime, entity);
        if object.is_none_or(|object| {
            !configured.contains(&object) && !runtime.active_object_drags.contains_key(&object)
        }) {
            if current.is_some() {
                commands.entity(entity).remove::<GuiObjectDragState>();
            }
            continue;
        }
        let active = runtime.active_object_drags.get(&object.unwrap());
        let next = GuiObjectDragState {
            dragging: active.is_some(),
            touch_id: active.and_then(|active| active.touch_id),
        };
        if current != Some(&next) {
            commands.entity(entity).insert(next);
        }
    }
}

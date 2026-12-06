//! Explicit GObject movement using the live mouse or a known active finger.
use super::*;
use crate::GuiDraggable;
use crate::runtime::{edit::GuiObjectResolver, object_drag::Active};
use bevy::ecs::system::SystemParam;
use bevy::input::touch::{TouchInput, TouchPhase};
use bevy::window::PrimaryWindow;
use fairygui_core::{drag_drop::ObjectDrag, geom::Rect};

type Configurations<'w, 's> = Query<'w, 's, (Entity, &'static GuiDraggable, Has<GObjectRef>)>;

/// Immediate movement of a ready control view or root/window owner. No
/// GuiDraggable component or preceding press on that control is required.
/// None chooses the selected window's mouse; Some(id) chooses an active finger.
/// GuiDraggable bounds, when present, apply to explicit movement too.
///
/// Use ParamSet when also accessing GuiMut, GuiDrag, or mutable root/window
/// components. GuiObjectDragState is the published ECS snapshot.
#[derive(SystemParam)]
pub struct GuiObjectDrag<'w, 's> {
    runtime: NonSendMut<'w, GuiRuntime>,
    input: ResMut<'w, InputRouter>,
    resolver: GuiObjectResolver<'w, 's>,
    configurations: Configurations<'w, 's>,
    windows: Query<'w, 's, (Entity, &'static Window, Has<PrimaryWindow>)>,
    settings: Res<'w, GuiInputSettings>,
}
impl std::fmt::Debug for GuiObjectDrag<'_, '_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GuiObjectDrag").finish_non_exhaustive()
    }
}
impl GuiObjectDrag<'_, '_> {
    /// Start without a threshold or DragStart event. Replacing an existing
    /// object drag emits its DragEnd. Returns false for an unready/stale target,
    /// unavailable pointer, invalid bounds, blocked control or active proxy drag.
    pub fn start(&mut self, entity: Entity, touch_id: Option<u64>) -> bool {
        let Some(owner) = self.resolver.object(&self.runtime, entity) else {
            return false;
        };
        let Some(view) = self.runtime.entity_of(owner) else {
            return false;
        };
        if self.runtime.is_dragging() || !eligible(&self.runtime, owner) {
            return false;
        }
        let pointer = if let Some(id) = touch_id {
            self.input
                .object_drag_touches
                .get(&id)
                .copied()
                .filter(|(entity, _)| {
                    self.windows.get(*entity).is_ok_and(|(_, window, primary)| {
                        window.focused && self.settings.accepts_touch_window(*entity, primary)
                    })
                })
        } else {
            self.windows
                .iter()
                .find(|(entity, _, primary)| self.settings.selects_window(*entity, *primary))
                .filter(|(_, window, _)| window.focused)
                .and_then(|(entity, window, _)| window.cursor_position().map(|p| (entity, p)))
        };
        let Some((window, position)) = pointer.filter(|(_, p)| p.is_finite()) else {
            return false;
        };
        let Some(_) = bounds(&self.runtime, &self.resolver, &self.configurations, owner) else {
            return false;
        };
        let Some(motion) = ObjectDrag::begin(
            self.runtime.store_mut(),
            owner,
            Point::new(position.x, position.y),
        ) else {
            return false;
        };
        // Validate completely before ending the previous session.
        let previous: Vec<_> = self.runtime.active_object_drags.keys().copied().collect();
        for object in previous {
            self.input.stop_object_drag(&mut self.runtime, object, true);
        }
        // A different pointer may still be testing the automatic threshold.
        // Detach it before installing a session for the same object, otherwise
        // its later cancellation could end the newly installed manual drag.
        let input = &mut *self.input;
        for gesture in input
            .capture
            .iter_mut()
            .map(|capture| &mut capture.gesture)
            .chain(
                input
                    .touches
                    .values_mut()
                    .map(|capture| &mut capture.gesture),
            )
        {
            if matches!(gesture, Gesture::Object { .. } | Gesture::Window { .. }) {
                *gesture = Gesture::None;
            }
        }
        let editing = match touch_id {
            Some(id) => self
                .input
                .touches
                .get(&id)
                .and_then(|capture| capture.editing),
            None => self
                .input
                .capture
                .as_ref()
                .and_then(|capture| capture.editing),
        };
        if let Some(editing) = editing {
            self.input.cancel_text_selection(editing);
        }
        self.input.claim_drag_pointer(touch_id, &mut self.runtime);
        self.input.manual_object_drag = Some(Session {
            owner,
            origin: entity,
            view,
            window,
            start: position,
            position,
            touch_id,
            motion,
        });
        self.runtime.update_object_drag(
            owner,
            Active {
                touch_id,
                position,
                kind: crate::runtime::object_drag::Kind::Programmatic,
            },
        );
        true
    }

    /// Stop active or threshold-pending movement immediately, without DragEnd.
    /// The claimed press remains click-suppressed until it is released.
    pub fn stop(&mut self, entity: Entity) -> bool {
        let Some(owner) = self.resolver.object(&self.runtime, entity) else {
            return false;
        };
        self.input.stop_object_drag(&mut self.runtime, owner, false)
    }

    /// Live state, including changes made earlier in the same system/observer.
    pub fn is_dragging(&self, entity: Entity) -> bool {
        self.resolver
            .object(&self.runtime, entity)
            .is_some_and(|owner| self.runtime.active_object_drags.contains_key(&owner))
    }
}

#[derive(Debug)]
pub(super) struct Session {
    pub owner: GObjectId,
    origin: Entity,
    view: Entity,
    pub window: Entity,
    pub start: Vec2,
    pub position: Vec2,
    pub touch_id: Option<u64>,
    motion: ObjectDrag,
}

impl InputRouter {
    fn stop_object_drag(
        &mut self,
        runtime: &mut GuiRuntime,
        owner: GObjectId,
        emit_end: bool,
    ) -> bool {
        let mut stopped = runtime.active_object_drags.contains_key(&owner);
        if self
            .manual_object_drag
            .as_ref()
            .is_some_and(|drag| drag.owner == owner)
        {
            self.manual_object_drag = None;
            stopped = true;
        }
        for gesture in self
            .capture
            .iter_mut()
            .map(|c| &mut c.gesture)
            .chain(self.touches.values_mut().map(|c| &mut c.gesture))
        {
            if matches!(gesture, Gesture::Object { owner: target, .. } | Gesture::Window { owner: target, .. } if *target == owner)
            {
                *gesture = Gesture::None;
                stopped = true;
            }
        }
        if emit_end {
            runtime.end_object_drag(owner);
        } else {
            runtime.clear_object_drag(owner);
        }
        stopped
    }
}

fn bounds(
    runtime: &GuiRuntime,
    resolver: &GuiObjectResolver,
    configurations: &Configurations,
    owner: GObjectId,
) -> Option<Option<Rect>> {
    let mut selected: Option<(bool, &GuiDraggable)> = None;
    for (entity, config, is_view) in configurations {
        if resolver
            .view(runtime, entity)
            .is_some_and(|(id, _)| id == owner)
            && selected.is_none_or(|(view, _)| !view)
        {
            selected = Some((is_view, config));
        }
    }
    crate::runtime::object_drag::resolve_bounds(
        runtime,
        resolver,
        selected.and_then(|(_, config)| config.bounds),
    )
}

fn move_to(
    runtime: &mut GuiRuntime,
    session: &mut Session,
    position: Vec2,
    bounds: Option<Rect>,
) -> bool {
    if !position.is_finite() {
        return false;
    }
    if position == session.position {
        return true;
    }
    let stage = runtime.root_container();
    if !session.motion.update(
        runtime.store_mut(),
        Point::new(position.x, position.y),
        bounds,
        stage,
    ) {
        return false;
    }
    session.position = position;
    let active = Active {
        touch_id: session.touch_id,
        position,
        kind: crate::runtime::object_drag::Kind::Programmatic,
    };
    runtime.update_object_drag(session.owner, active);
    runtime.object_drag_event(session.owner, EventKind::DragMove, active);
    true
}

pub(super) fn route(
    mut input: ResMut<InputRouter>,
    mut runtime: NonSendMut<GuiRuntime>,
    resolver: GuiObjectResolver,
    configurations: Configurations,
    windows: Query<(Entity, &Window, Has<PrimaryWindow>)>,
    settings: Res<GuiInputSettings>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut touches: MessageReader<TouchInput>,
) {
    let samples: Vec<_> = touches.read().copied().collect();
    // Track fingers even when their initial press missed the GUI entirely.
    for event in &samples {
        match event.phase {
            TouchPhase::Started | TouchPhase::Moved => {
                if event.position.is_finite()
                    && windows.get(event.window).is_ok_and(|(_, window, primary)| {
                        window.focused && settings.accepts_touch_window(event.window, primary)
                    })
                {
                    input
                        .object_drag_touches
                        .insert(event.id, (event.window, event.position));
                }
            }
            TouchPhase::Ended | TouchPhase::Canceled => {
                input.object_drag_touches.remove(&event.id);
            }
        }
    }
    input.object_drag_touches.retain(|_, (entity, _)| {
        windows.get(*entity).is_ok_and(|(_, window, primary)| {
            window.focused && settings.accepts_touch_window(*entity, primary)
        })
    });
    let Some(mut session) = input.manual_object_drag.take() else {
        return;
    };
    let valid = resolver.object(&runtime, session.origin) == Some(session.owner)
        && runtime.entity_of(session.owner) == Some(session.view)
        && eligible(&runtime, session.owner)
        && runtime
            .store()
            .object(session.owner)
            .is_some_and(|o| o.parent() == session.motion.parent())
        && windows
            .get(session.window)
            .is_ok_and(|(_, window, primary)| {
                window.focused
                    && match session.touch_id {
                        Some(_) => settings.accepts_touch_window(session.window, primary),
                        None => settings.selects_window(session.window, primary),
                    }
            });
    let drag_bounds = bounds(&runtime, &resolver, &configurations, session.owner);
    if !valid || drag_bounds.is_none() {
        runtime.end_object_drag(session.owner);
        return;
    }
    let mut ended = false;
    if let Some(id) = session.touch_id {
        let window = session.window;
        for event in samples.iter().filter(|e| e.id == id && e.window == window) {
            match event.phase {
                TouchPhase::Started | TouchPhase::Moved => {
                    if !move_to(
                        &mut runtime,
                        &mut session,
                        event.position,
                        drag_bounds.unwrap(),
                    ) {
                        ended = true;
                        break;
                    }
                }
                TouchPhase::Ended | TouchPhase::Canceled => {
                    if event.position.is_finite() {
                        session.position = event.position;
                        if let Some(active) = runtime.active_object_drags.get_mut(&session.owner) {
                            active.position = event.position;
                        }
                    }
                    ended = true;
                    break;
                }
            }
        }
        ended |= !input.object_drag_touches.contains_key(&id);
    } else {
        let cursor = windows
            .get(session.window)
            .ok()
            .and_then(|(_, w, _)| w.cursor_position())
            .filter(|p| p.is_finite());
        ended = match cursor {
            Some(position) if !mouse.just_released(MouseButton::Left) => {
                !move_to(&mut runtime, &mut session, position, drag_bounds.unwrap())
            }
            Some(position) => {
                if let Some(active) = runtime.active_object_drags.get_mut(&session.owner) {
                    active.position = position;
                }
                true
            }
            None => true,
        };
    }
    if ended {
        runtime.end_object_drag(session.owner);
    } else {
        input.manual_object_drag = Some(session);
    }
}

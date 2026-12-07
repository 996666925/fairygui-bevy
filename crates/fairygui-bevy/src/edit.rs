//! Direct object editing for behavior such as playback and scrolling.
use super::*;
use crate::ListNavigationDirection;
use bevy::ecs::system::SystemParam;
use fairygui_core::package::ObjectType;

/// Final native mount and the ECS mount observed by the latest operation.
#[derive(Debug)]
pub(super) struct ContentMount {
    owner: Entity,
    original_parent: Option<Entity>,
    original_active: bool,
    parent: Option<Entity>,
    native_parent: Option<GObjectId>,
    active: bool,
}

fn apply_content_mounts(world: &mut World) {
    let pending = std::mem::take(&mut world.non_send_mut::<GuiRuntime>().content_mounts);
    for (object, pending) in pending {
        let valid = world.get::<GuiView>(pending.owner).is_some_and(|source| {
            let runtime = world.non_send::<GuiRuntime>();
            runtime.view_source_matches(pending.owner, source)
                && runtime.view_object(pending.owner) == Some(object)
                && source.parent == pending.original_parent
                && source.active == pending.original_active
                && runtime
                    .store()
                    .object(object)
                    .is_some_and(|object| object.parent() == pending.native_parent)
        });
        if valid && let Some(mut source) = world.get_mut::<GuiView>(pending.owner) {
            source.parent = pending.parent;
            source.active = pending.active;
        }
    }
}

/// Resolve direct-service targets against the owner's current template. A view
/// keeps its identity until disposal; an owner alias is invalid as soon as its
/// source component is removed or points at a different template.
pub(crate) fn resolve_object(
    runtime: &GuiRuntime,
    entity: Entity,
    reference: Option<&GObjectRef>,
    root: Option<&GuiView>,
    window: Option<&windows::FairyGuiWindow>,
) -> Option<GObjectId> {
    if let Some(source) = root {
        if runtime
            .view_object(entity)
            .and_then(|id| runtime.entity_of(id))
            == Some(entity)
            && reference.is_none()
        {
            return None;
        }
        return runtime
            .view_source_matches(entity, source)
            .then(|| runtime.view_object(entity))
            .flatten()
            .filter(|object| runtime.store().contains(*object));
    }
    if runtime.ecs_views.contains_key(&entity) {
        return None;
    }
    reference
        .map(|reference| reference.0)
        .or_else(|| {
            window
                .filter(|source| runtime.ecs_window_source_matches(entity, source))
                .and_then(|_| runtime.ecs_window_object(entity))
        })
        .filter(|&object| runtime.store().contains(object))
}

#[derive(SystemParam, Debug)]
pub(crate) struct GuiObjectResolver<'w, 's> {
    references: Query<'w, 's, &'static GObjectRef>,
    roots: Query<'w, 's, (Entity, &'static GuiView)>,
    windows: Query<'w, 's, &'static windows::FairyGuiWindow>,
}
impl GuiObjectResolver<'_, '_> {
    /// Resolve declarative configuration to its current, materialized view.
    /// Copied GObjectRef components cannot declare policies for another view.
    pub(crate) fn view(&self, runtime: &GuiRuntime, entity: Entity) -> Option<(GObjectId, Entity)> {
        let object = self.object(runtime, entity)?;
        let view = runtime.entity_of(object)?;
        (self.references.get(entity).is_err() || entity == view).then_some((object, view))
    }

    pub(crate) fn object(&self, runtime: &GuiRuntime, entity: Entity) -> Option<GObjectId> {
        resolve_object(
            runtime,
            entity,
            self.references.get(entity).ok(),
            self.roots.get(entity).ok().map(|(_, source)| source),
            self.windows.get(entity).ok(),
        )
    }
}

/// Direct access to materialized GUI objects. Calls apply immediately; pending
/// assets return `None`. Use writable ECS components for declarative properties.
/// Root/window aliases require their current template to match the materialized
/// view. Use ParamSet with mutable GuiView/FairyGuiWindow queries, since
/// this service reads those components to validate aliases at the time of use.
#[derive(SystemParam)]
pub struct GuiMut<'w, 's> {
    runtime: NonSendMut<'w, GuiRuntime>,
    resolver: GuiObjectResolver<'w, 's>,
    commands: Commands<'w, 's>,
}
impl std::fmt::Debug for GuiMut<'_, '_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GuiMut").finish_non_exhaustive()
    }
}
impl<'w, 's> GuiMut<'w, 's> {
    /// Edit a ready named transition through ECS identities. Missing transitions,
    /// pending assets and owners whose current template changed return None.
    pub fn transition_mut(
        &mut self,
        owner: Entity,
        name: &str,
    ) -> Option<crate::GuiTransitionMut<'_, 'w, 's>> {
        let object = self.object_for_entity(owner)?;
        self.runtime.store().transition_state(object, name)?;
        Some(crate::GuiTransitionMut {
            runtime: &mut self.runtime,
            resolver: &self.resolver,
            owner: object,
            name: name.into(),
        })
    }

    /// Borrow a live property tween by view, root owner or window owner identity.
    pub fn tween_mut(
        &mut self,
        owner: Entity,
        property: crate::GuiTweenProperty,
    ) -> Option<crate::GuiTweenMut<'_>> {
        let object = self.object_for_entity(owner)?;
        self.runtime.store().tween_state(object, property)?;
        Some(crate::GuiTweenMut {
            runtime: &mut self.runtime,
            object,
            property,
        })
    }

    /// Live top window view, skipping menus, tooltips and modal backdrops.
    pub fn top_window(&self) -> Option<Entity> {
        self.runtime
            .top_window()
            .and_then(|window| self.runtime.entity_of(window.owner()))
    }

    /// Hide all attached windows now. Objects and ECS views are retained.
    /// Visibility and wait requests are reflected in ECS during synchronization.
    pub fn hide_all_windows(&mut self) -> usize {
        self.runtime.hide_all_windows()
    }

    /// Hide only attached nonmodal windows, preserving modal windows and popups.
    pub fn hide_non_modal_windows(&mut self) -> usize {
        self.runtime.hide_non_modal_windows()
    }

    /// Assign or clear a component mask immediately using ready view/root/window
    /// entities. Pending, stale, self and ancestor sources fail without retry.
    pub fn set_mask(&mut self, owner: Entity, source: Option<Entity>, reversed: bool) -> bool {
        let Some(owner) = self.object_for_entity(owner) else {
            return false;
        };
        let source = match source {
            Some(source) => {
                let Some(source) = self.object_for_entity(source) else {
                    return false;
                };
                Some(source)
            }
            None => None,
        };
        self.runtime
            .store_mut()
            .set_component_mask(owner, source, reversed)
    }
    /// Replace a ready window's content using a materialized component entity.
    /// Accepts window owner/view aliases. None detaches without disposing; invalid,
    /// pending, stale, non-container and cyclic targets fail without mutation.
    /// Geometry and GuiWindowState are published by the next synchronization.
    pub fn set_window_content(&mut self, window: Entity, content: Option<Entity>) -> bool {
        let Some(index) = self
            .object_for_entity(window)
            .and_then(|object| self.runtime.window_index(object))
        else {
            return false;
        };
        let content = match content {
            Some(entity) => {
                let Some(object) = self.object_for_entity(entity) else {
                    return false;
                };
                Some(object)
            }
            None => None,
        };
        let native = self.runtime.window(index).unwrap();
        let previous = native.content();
        let detached_previous = previous.filter(|&previous| {
            self.runtime
                .store()
                .object(previous)
                .is_some_and(|object| object.parent() == Some(native.owner()))
        });
        if !self.runtime.set_window_content(index, content) {
            return false;
        }
        if previous != content {
            for (entity, source) in &self.resolver.roots {
                if !self.runtime.view_source_matches(entity, source) {
                    continue;
                }
                let Some(object) = self.runtime.view_object(entity) else {
                    continue;
                };
                let (parent, active) = if Some(object) == content {
                    (Some(window), true)
                } else if Some(object) == detached_previous {
                    (None, false)
                } else {
                    continue;
                };
                let native_parent = self
                    .runtime
                    .store()
                    .object(object)
                    .and_then(|object| object.parent());
                let pending = self
                    .runtime
                    .content_mounts
                    .entry(object)
                    .or_insert(ContentMount {
                        owner: entity,
                        original_parent: source.parent,
                        original_active: source.active,
                        parent,
                        native_parent,
                        active,
                    });
                pending.original_parent = source.parent;
                pending.original_active = source.active;
                pending.parent = parent;
                pending.native_parent = native_parent;
                pending.active = active;
            }
            // Coalesce multiple immediate operations before projecting their
            // final mount. Application edits made afterwards remain authoritative.
            self.commands.queue(apply_content_mounts);
        }
        true
    }

    /// Replace or clear the close-button binding. Accepts current window/root
    /// owners or views, including a button outside the window. Invalid targets
    /// return false without changing the previous binding.
    pub fn set_window_close_button(&mut self, window: Entity, button: Option<Entity>) -> bool {
        self.set_window_part(window, button, GuiRuntime::set_window_close_button)
    }

    /// Replace or clear the title drag area. Graphs become transparent hit
    /// rectangles; changing the area cancels a gesture captured on the old area.
    pub fn set_window_drag_area(&mut self, window: Entity, area: Option<Entity>) -> bool {
        self.set_window_part(window, area, GuiRuntime::set_window_drag_area)
    }

    /// Replace or clear the modal-wait content area. Like native contentArea,
    /// this changes the next wait show request, not an already visible pane.
    pub fn set_window_content_area(&mut self, window: Entity, area: Option<Entity>) -> bool {
        self.set_window_part(window, area, GuiRuntime::set_window_content_area)
    }

    fn set_window_part(
        &mut self,
        window: Entity,
        part: Option<Entity>,
        set: WindowPartSetter,
    ) -> bool {
        let Some(index) = self
            .object_for_entity(window)
            .and_then(|object| self.runtime.window_index(object))
        else {
            return false;
        };
        let part = match part {
            Some(entity) => {
                let Some(object) = self.object_for_entity(entity) else {
                    return false;
                };
                Some(object)
            }
            None => None,
        };
        set(&mut self.runtime, index, part)
    }

    fn object_for_entity(&self, entity: Entity) -> Option<GObjectId> {
        self.resolver.object(&self.runtime, entity)
    }
    pub fn get_mut(&mut self, entity: Entity) -> Option<GuiObjectMut<'_>> {
        let object = self.object_for_entity(entity)?;
        self.runtime.store().object(object)?;
        Some(GuiObjectMut {
            runtime: &mut self.runtime,
            object,
        })
    }
    pub fn edit(&mut self, entity: Entity, edit: impl FnOnce(&mut GuiObjectMut<'_>)) -> bool {
        if let Some(mut object) = self.get_mut(entity) {
            edit(&mut object);
            true
        } else {
            false
        }
    }

    /// Capture a custom notification's logical bubbling path now and publish it
    /// as GuiCustomEvent during the next input event dispatch. Accepts ready views or
    /// current root/window owners. Returns false for unavailable/stale entities;
    /// no retry is queued. Dispatch from an observer handling this dispatch publishes on
    /// the next frame.
    pub fn dispatch_custom(
        &mut self,
        entity: Entity,
        name: impl Into<String>,
        data: crate::GuiEventData,
    ) -> bool {
        let Some(object) = self.object_for_entity(entity) else {
            return false;
        };
        dispatch_custom(&mut self.runtime, object, name.into(), data);
        true
    }

    /// Reveal a parented target using current logical geometry. Direct children
    /// use their untransformed bounds; nested targets convert the parent's two
    /// rectangle corners, matching native ScrollPane. Accepts ready view/root/
    /// window entities. Returns whether the scroll target or animation changed.
    /// Missing targets, singular transforms and non-scroll containers return false.
    /// For unmaterialized virtual rows, use scroll_list_item_to_view instead.
    pub fn scroll_object_to_view(
        &mut self,
        container: Entity,
        target: Entity,
        animated: bool,
        set_first: bool,
    ) -> bool {
        let Some((container, target)) = self
            .object_for_entity(container)
            .zip(self.object_for_entity(target))
        else {
            return false;
        };
        self.runtime
            .store_mut()
            .scroll_object_to_view(container, target, animated, set_first)
    }

    /// Swap two ready siblings using native sorting restrictions. Both view
    /// entities and current root/window owners are accepted. Applies immediately;
    /// Sync publishes the logical and paint order without rebuilding views.
    /// Returns whether order changed; stale, pending or unrelated targets fail.
    pub fn swap_children(&mut self, first: Entity, second: Entity) -> bool {
        let Some((first, second)) = self
            .object_for_entity(first)
            .zip(self.object_for_entity(second))
        else {
            return false;
        };
        self.runtime.store_mut().swap_children(first, second)
    }

    /// Join a ready sibling GGroup, or leave with None. Applies membership
    /// immediately; Sync refreshes layout, display and hierarchy snapshots.
    /// Returns whether changed. Unready/non-group/cross-parent targets and
    /// membership cycles are rejected. Repeating an assignment is a no-op.
    pub fn set_group(&mut self, member: Entity, group: Option<Entity>) -> bool {
        let Some(member) = self.object_for_entity(member) else {
            return false;
        };
        let group = match group {
            Some(entity) => {
                let Some(group) = self.object_for_entity(entity) else {
                    return false;
                };
                Some(group)
            }
            None => None,
        };
        set_group(&mut self.runtime, member, group)
    }

    /// Retain a relation between ready view/root/window entities. Preserves the
    /// current offset and applies immediately. Duplicate definitions keep their
    /// original percent policy. Missing, pending or self targets return false.
    pub fn add_relation(
        &mut self,
        owner: Entity,
        target: Entity,
        relation: crate::RelationType,
        percent: bool,
    ) -> bool {
        let Some((owner, target)) = self
            .object_for_entity(owner)
            .zip(self.object_for_entity(target))
        else {
            return false;
        };
        self.runtime
            .store_mut()
            .add_relation(owner, target, relation, percent)
    }

    /// Remove one type; Size removes both Width and Height. Returns whether changed.
    pub fn remove_relation(
        &mut self,
        owner: Entity,
        target: Entity,
        relation: crate::RelationType,
    ) -> bool {
        let Some((owner, target)) = self
            .object_for_entity(owner)
            .zip(self.object_for_entity(target))
        else {
            return false;
        };
        self.runtime
            .store_mut()
            .remove_relation(owner, target, relation)
    }

    /// Check a retained type. Size requires both Width and Height.
    pub fn has_relation(
        &mut self,
        owner: Entity,
        target: Entity,
        relation: crate::RelationType,
    ) -> bool {
        let Some((owner, target)) = self
            .object_for_entity(owner)
            .zip(self.object_for_entity(target))
        else {
            return false;
        };
        self.runtime
            .store_mut()
            .has_relation(owner, target, relation)
    }

    /// Clear every definition referring to one ready entity.
    pub fn clear_relations_to(&mut self, owner: Entity, target: Entity) -> bool {
        let Some((owner, target)) = self
            .object_for_entity(owner)
            .zip(self.object_for_entity(target))
        else {
            return false;
        };
        self.runtime.store_mut().clear_relations_to(owner, target)
    }

    /// Clear exported and runtime relations on one ready entity.
    pub fn clear_relations(&mut self, owner: Entity) -> bool {
        let Some(owner) = self.object_for_entity(owner) else {
            return false;
        };
        self.runtime.store_mut().clear_relations(owner)
    }
}
/// An immediate mutable view of one native object.
pub struct GuiObjectMut<'a> {
    runtime: &'a mut GuiRuntime,
    object: GObjectId,
}
impl std::fmt::Debug for GuiObjectMut<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GuiObjectMut")
            .field("object", &self.object)
            .finish()
    }
}
impl GuiObjectMut<'_> {
    /// Execute native GButton.fireClick. Check/Radio selection changes enqueue
    /// GuiStateChanged; no GuiClick or pointer press is synthesized and linked
    /// popups stay untouched. Common buttons optionally show 100/200 ms down/up
    /// feedback. Hidden/noninteractive buttons still execute native behavior.
    /// Returns false for a non-button; uses current model settings immediately.
    pub fn fire_click(&mut self, down_effect: bool) -> bool {
        self.runtime.fire_button_click(self.object, down_effect)
    }

    /// Unsubscribe this object from all exported and runtime relation targets.
    pub fn clear_relations(&mut self) -> bool {
        self.runtime.store_mut().clear_relations(self.object)
    }
    /// Raise a ready native window without sending a lifecycle message.
    pub fn bring_window_to_front(&mut self) -> bool {
        self.runtime
            .window_index(self.object)
            .is_some_and(|index| self.runtime.bring_window_to_front(index))
    }

    /// Show or raise a ready window using native show semantics, including
    /// offscreen correction. Repeated calls do not repeat WindowShown.
    pub fn show_window(&mut self) -> bool {
        self.runtime
            .window_index(self.object)
            .is_some_and(|index| self.runtime.show_existing_window(index))
    }

    /// Hide only if this window is topmost; otherwise show/raise it. A menu
    /// above the window makes it non-topmost, matching Window.toggleStatus.
    pub fn toggle_window(&mut self) -> bool {
        self.runtime
            .window_index(self.object)
            .is_some_and(|index| self.runtime.toggle_existing_window(index))
    }

    /// Center in the logical parent, falling back to the FairyGUI viewport for
    /// detached objects. Preserves fractional coordinates, scale and pivot.
    /// Restraint follows target size changes and, for parented controls, self resize;
    /// false does not remove existing relations.
    pub fn center(&mut self, restraint: bool) -> bool {
        let parent = self
            .runtime
            .store()
            .object(self.object)
            .and_then(|object| object.parent());
        let target = parent.unwrap_or_else(|| {
            let size = self
                .runtime
                .viewport_size
                .unwrap_or(fairygui_core::Size::new(1280., 720.));
            self.runtime.ensure_root(size)
        });
        self.runtime
            .store_mut()
            .center_on(self.object, target, restraint)
    }

    /// Center a ready window in the current FairyGUI viewport with native
    /// integer rounding. Restraint retains center relations across resize;
    /// false does not remove existing relations. Viewport size is refreshed
    /// from GuiInputSettings' chosen Bevy window during synchronization.
    pub fn center_window(&mut self, restraint: bool) -> bool {
        let Some(index) = self.runtime.window_index(self.object) else {
            return false;
        };
        let Some(root) = self.runtime.root.as_ref() else {
            return false;
        };
        self.runtime.windows[index].center_on(&mut self.runtime.store, root, restraint)
    }
    pub fn set_tree_settings(&mut self, settings: crate::GuiTreeSettings) {
        use crate::properties::Property;
        if let Some(native) = crate::GuiTreeSettings::read(self.runtime, self.object) {
            settings.apply(&native, &native, self.runtime, self.object);
        }
    }
    pub fn set_list_settings(&mut self, settings: crate::GuiListSettings) {
        use crate::properties::Property;
        if let Some(native) = crate::GuiListSettings::read(self.runtime, self.object) {
            settings.apply(&native, &native, self.runtime, self.object);
        }
    }
    pub fn set_group_layout(&mut self, layout: crate::GuiGroupLayout) {
        use crate::properties::Property;
        if let Some(native) = crate::GuiGroupLayout::read(self.runtime, self.object) {
            layout.apply(&native, &native, self.runtime, self.object);
        }
    }
    pub fn set_list_layout(&mut self, layout: crate::GuiListLayout) {
        use crate::properties::Property;
        if let Some(native) = crate::GuiListLayout::read(self.runtime, self.object) {
            layout.apply(&native, &native, self.runtime, self.object);
        }
    }
    pub fn set_scroll_settings(&mut self, settings: crate::GuiScrollSettings) {
        use crate::properties::Property;
        if let Some(native) = crate::GuiScrollSettings::read(self.runtime, self.object) {
            settings.apply(&native, &native, self.runtime, self.object);
        }
    }
    pub fn set_opaque(&mut self, opaque: bool) {
        self.runtime
            .store_mut()
            .set_component_opaque(self.object, opaque);
    }

    pub fn set_clip_softness(&mut self, softness: Vec2) {
        self.runtime.store_mut().set_clip_softness(
            self.object,
            fairygui_core::Point::new(softness.x, softness.y),
        );
    }
    pub fn set_pixel_snapping(&mut self, enabled: bool) {
        self.runtime
            .store_mut()
            .set_pixel_snapping(self.object, enabled);
    }
    pub fn set_margin(&mut self, margin: crate::GuiMargin) {
        use crate::properties::Property;
        if let Some(native) = crate::GuiMargin::read(self.runtime, self.object) {
            margin.apply(&native, &native, self.runtime, self.object);
        }
    }
    pub fn set_image_flip(&mut self, flip: crate::FlipType) {
        self.runtime.store_mut().set_image_flip(self.object, flip);
    }
    pub fn set_blend_mode(&mut self, mode: Option<crate::BlendMode>) {
        use crate::properties::Property;
        let value = crate::GuiBlendMode(mode);
        if let Some(native) = crate::GuiBlendMode::read(self.runtime, self.object) {
            value.apply(&native, &native, self.runtime, self.object);
        }
    }
    pub fn set_color_filter(&mut self, filter: Option<crate::ColorFilterParams>) {
        use crate::properties::Property;
        let value = crate::GuiColorFilter(filter);
        if let Some(native) = crate::GuiColorFilter::read(self.runtime, self.object) {
            value.apply(&native, &native, self.runtime, self.object);
        }
    }
    pub fn set_graph(&mut self, graph: crate::GuiGraph) {
        use crate::properties::Property;
        if let Some(native) = crate::GuiGraph::read(self.runtime, self.object) {
            graph.apply(&native, &native, self.runtime, self.object);
        }
    }
    pub fn set_button_settings(&mut self, settings: crate::GuiButtonSettings) {
        use crate::properties::Property;
        if let Some(native) = crate::GuiButtonSettings::read(self.runtime, self.object) {
            settings.apply(&native, &native, self.runtime, self.object);
        }
    }
    pub fn set_input_settings(&mut self, settings: crate::GuiTextInputSettings) {
        use crate::properties::Property;
        if let Some(native) = crate::GuiTextInputSettings::read(self.runtime, self.object) {
            settings.apply(&native, &native, self.runtime, self.object);
        }
    }
    pub fn set_color(&mut self, color: Color) {
        use crate::properties::Property;
        let value = crate::GuiColor(color);
        if let Some(native) = crate::GuiColor::read(self.runtime, self.object) {
            value.apply(&native, &native, self.runtime, self.object);
        }
    }
    pub fn set_image_fill(&mut self, fill: crate::GuiImageFill) {
        use crate::properties::Property;
        if let Some(native) = crate::GuiImageFill::read(self.runtime, self.object) {
            fill.apply(&native, &native, self.runtime, self.object);
        }
    }
    pub fn set_loader_settings(&mut self, settings: crate::GuiLoaderSettings) {
        use crate::properties::Property;
        if let Some(native) = crate::GuiLoaderSettings::read(self.runtime, self.object) {
            settings.apply(&native, &native, self.runtime, self.object);
        }
    }
    pub fn text_format(&self) -> Option<crate::GuiTextFormat> {
        <crate::GuiTextFormat as crate::properties::Property>::read(self.runtime, self.object)
    }

    pub fn set_text_format(&mut self, format: crate::GuiTextFormat) {
        use crate::properties::Property;
        if let Some(native) = self.text_format() {
            format.apply(&native, &native, self.runtime, self.object);
        }
    }
    pub fn set_text_variables(&mut self, variables: crate::GuiTextVars) {
        self.runtime
            .store_mut()
            .set_object_text_variables(self.object, variables.0);
    }
    pub fn set_html_options(&mut self, options: crate::GuiHtmlOptions) {
        self.runtime
            .store_mut()
            .set_object_html_options(self.object, options.into());
    }
    pub fn set_children_render_order(&mut self, order: crate::ChildrenRenderOrder) {
        self.runtime
            .store_mut()
            .set_children_render_order(self.object, order);
    }
    pub fn set_apex_index(&mut self, index: i32) {
        self.runtime.store_mut().set_apex_index(self.object, index);
    }
    pub fn sorting_order(&self) -> i32 {
        self.runtime
            .store()
            .object(self.object)
            .unwrap()
            .sorting_order()
    }
    pub fn set_sorting_order(&mut self, order: i32) {
        self.runtime
            .store_mut()
            .set_sorting_order(self.object, order);
    }
    pub fn child_index(&self) -> Option<usize> {
        self.runtime.store().child_index(self.object)
    }
    /// Move this ordinary child, clamping before siblings with nonzero priority.
    pub fn set_child_index(&mut self, index: usize) -> Option<usize> {
        self.runtime.store_mut().set_child_index(self.object, index)
    }
    /// The index is measured before removing this child from its current slot.
    pub fn set_child_index_before(&mut self, index: usize) -> Option<usize> {
        self.runtime
            .store_mut()
            .set_child_index_before(self.object, index)
    }
    pub fn text(&self) -> Option<&str> {
        self.runtime.store().object_text(self.object)
    }
    pub fn set_animation_playing(&mut self, playing: bool) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        runtime.store_mut().set_animation_playing(object, playing);
    }
    pub fn set_animation_frame(&mut self, frame: i32) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        runtime.store_mut().set_animation_frame(object, frame);
    }
    pub fn set_animation_time_scale(&mut self, scale: f32) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        runtime.store_mut().set_animation_time_scale(object, scale);
    }
    pub fn set_animation_play_settings(&mut self, settings: crate::GuiAnimationPlaySettings) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        runtime
            .store_mut()
            .set_animation_play_settings(object, settings);
    }
    pub fn advance_animation(&mut self, seconds: f32) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        runtime.store_mut().advance_animation(object, seconds);
    }
    pub fn rewind_animation(&mut self) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        runtime.store_mut().rewind_animation(object);
    }
    pub fn tween(&mut self, target: crate::GuiTweenTarget, duration: f32, ease: i32) {
        self.tween_with_options(
            target,
            crate::GuiTweenOptions {
                duration,
                ease,
                ..Default::default()
            },
        );
    }
    /// Start from the current property value, replacing only its existing tween.
    /// Invalid options or a target unsupported by this object leave playback intact.
    pub fn tween_with_options(
        &mut self,
        target: crate::GuiTweenTarget,
        options: crate::GuiTweenOptions,
    ) -> bool {
        target.apply(self.runtime.store_mut(), self.object, options)
    }
    pub fn tween_mut(
        &mut self,
        property: crate::GuiTweenProperty,
    ) -> Option<crate::GuiTweenMut<'_>> {
        self.runtime.store().tween_state(self.object, property)?;
        Some(crate::GuiTweenMut {
            runtime: self.runtime,
            object: self.object,
            property,
        })
    }
    pub fn stop_tween(&mut self, property: crate::GuiTweenProperty) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        runtime.store_mut().kill_tween_property(object, property)
    }
    pub fn set_position(&mut self, position: Vec2) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        if position.is_finite() {
            runtime.store_mut().set_xy(object, position.x, position.y);
        }
    }
    pub fn set_size_constraints(&mut self, constraints: crate::GuiSizeConstraints) {
        use crate::properties::Property;
        let object = self.object;
        let runtime = &mut *self.runtime;
        if let Some(native) = crate::GuiSizeConstraints::read(runtime, object) {
            constraints.apply(&native, &native, runtime, object);
        }
    }
    pub fn set_width(&mut self, width: f32) {
        if width.is_finite() && width >= 0. {
            let runtime = &mut *self.runtime;
            let object = self.object;
            runtime.store_mut().set_width(object, width);
        }
    }
    pub fn view_size(&self) -> Option<Vec2> {
        let size = self.runtime.store().component_view_size(self.object)?;
        Some(Vec2::new(size.width, size.height))
    }
    pub fn set_view_width(&mut self, width: f32) {
        self.runtime
            .store_mut()
            .set_component_view_width(self.object, width);
    }
    pub fn set_view_height(&mut self, height: f32) {
        self.runtime
            .store_mut()
            .set_component_view_height(self.object, height);
    }
    pub fn set_view_size(&mut self, size: Vec2) {
        self.runtime
            .store_mut()
            .set_component_view_size(self.object, fairygui_core::Size::new(size.x, size.y));
    }
    pub fn set_height(&mut self, height: f32) {
        if height.is_finite() && height >= 0. {
            let runtime = &mut *self.runtime;
            let object = self.object;
            runtime.store_mut().set_height(object, height);
        }
    }
    pub fn set_size(&mut self, size: Vec2) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        if size.is_finite() && size.min_element() >= 0.0 {
            runtime.store_mut().set_size(object, size.x, size.y);
        }
    }
    pub fn set_visible(&mut self, visible: bool) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        runtime.store_mut().set_visible(object, visible);
    }
    pub fn set_touchable(&mut self, touchable: bool) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        runtime.store_mut().set_touchable(object, touchable);
    }
    pub fn set_alpha(&mut self, alpha: f32) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        if alpha.is_finite() {
            runtime.store_mut().set_alpha(object, alpha);
        }
    }
    pub fn set_scale(&mut self, scale: Vec2) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        if scale.is_finite() {
            runtime.store_mut().set_scale(object, scale.x, scale.y);
        }
    }
    pub fn set_pivot(&mut self, pivot: Vec2, as_anchor: bool) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        if pivot.is_finite() {
            runtime
                .store_mut()
                .set_pivot(object, pivot.x, pivot.y, as_anchor);
        }
    }
    pub fn set_rotation(&mut self, rotation: f32) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        if rotation.is_finite() {
            runtime.store_mut().set_rotation(object, rotation);
        }
    }
    pub fn set_text(&mut self, text: impl Into<String>) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        let text = text.into();
        let text = &text;
        runtime.store_mut().set_object_text(object, text);
    }
    pub fn set_combo_items(&mut self, items: Vec<String>) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        runtime.store_mut().set_combo_items(object, items);
    }
    pub fn set_combo_values(&mut self, values: Vec<String>) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        runtime.store_mut().set_combo_values(object, values);
    }
    pub fn set_combo_icons(&mut self, icons: Option<Vec<Option<String>>>) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        runtime.store_mut().set_combo_icons(object, icons);
    }
    pub fn set_combo_selection(&mut self, index: i32) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        runtime.store_mut().select_combo_index(object, index);
    }
    pub fn set_combo_value(&mut self, value: Option<String>) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        runtime
            .store_mut()
            .select_combo_value(object, value.as_deref());
    }
    pub fn set_combo_visible_item_count(&mut self, count: i32) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        runtime
            .store_mut()
            .set_combo_visible_item_count(object, count);
    }
    pub fn set_combo_popup_direction(&mut self, direction: crate::GuiPopupDirection) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        let code = match direction {
            crate::GuiPopupDirection::Auto => 0,
            crate::GuiPopupDirection::Up => 1,
            crate::GuiPopupDirection::Down => 2,
        };
        runtime.store_mut().set_combo_popup_direction(object, code);
    }
    pub fn set_combo_selection_controller(&mut self, name: Option<String>) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        let name = &name;
        runtime
            .store_mut()
            .set_combo_selection_controller(object, name.as_deref());
    }
    pub fn set_tooltips(&mut self, text: Option<String>) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        runtime.store_mut().set_tooltips(object, text);
    }
    pub fn set_data(&mut self, data: Option<String>) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        runtime.store_mut().set_data(object, data);
    }
    pub fn ensure_text_size(&mut self) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        let measurer = runtime.text_measurer.clone();
        measurer.borrow_mut().ensure(&mut runtime.store, object);
    }
    pub fn set_icon(&mut self, icon: impl Into<String>) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        let icon = icon.into();
        let icon = &icon;
        runtime.store_mut().apply_icon_to(object, icon);
    }
    pub fn set_grayed(&mut self, grayed: bool) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        runtime.store_mut().set_grayed(object, grayed);
    }
    pub fn set_button_selected(&mut self, selected: bool) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        runtime.store_mut().set_button_selected(object, selected);
    }
    pub fn set_button_change_state_on_click(&mut self, enabled: bool) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        runtime
            .store_mut()
            .set_button_change_state_on_click(object, enabled);
    }
    pub fn set_slider_value(&mut self, value: f64) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        runtime.store_mut().set_slider_value(object, value);
    }
    pub fn set_slider_range(&mut self, min: f64, max: f64) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        runtime.store_mut().set_slider_range(object, min, max);
    }
    pub fn set_slider_whole_numbers(&mut self, whole: bool) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        runtime.store_mut().set_slider_whole_numbers(object, whole);
    }
    pub fn set_slider_change_on_click(&mut self, change: bool) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        runtime
            .store_mut()
            .set_slider_change_on_click(object, change);
    }
    pub fn set_slider_can_drag(&mut self, can_drag: bool) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        runtime.store_mut().set_slider_can_drag(object, can_drag);
    }
    pub fn set_slider_title_type(&mut self, title_type: i32) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        runtime
            .store_mut()
            .set_slider_title_type(object, title_type);
    }
    pub fn set_controller_page(&mut self, name: impl Into<String>, index: i32) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        let name = name.into();
        let name = &name;
        runtime
            .store_mut()
            .set_controller_page_index(object, name, index);
    }
    pub fn set_progress(&mut self, value: f64) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        runtime.store_mut().set_progress(object, value);
    }
    pub fn set_progress_range(&mut self, min: f64, max: f64) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        runtime.store_mut().set_progress_range(object, min, max);
    }
    pub fn set_progress_title_type(&mut self, title_type: i32) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        runtime
            .store_mut()
            .set_progress_title_type(object, title_type);
    }
    pub fn tween_progress(&mut self, value: f64, duration: f32) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        runtime.store_mut().tween_progress(object, value, duration);
    }
    pub fn stop_progress_tween(&mut self) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        runtime.store_mut().stop_progress_tween(object);
    }
    pub fn set_list_selection(&mut self, index: i32) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        runtime.store_mut().set_list_selection(object, index);
    }
    /// Explicit native arrow navigation, starting at the first selected row.
    /// Replaces selection and reveals the destination without emitting a click.
    /// Bind keyboard/gamepad input in your own ECS system. Returns whether the
    /// selected indices changed; unavailable rows and boundaries are ignored.
    pub fn navigate_list(&mut self, direction: ListNavigationDirection) -> bool {
        self.runtime
            .store_mut()
            .navigate_list_selection(self.object, direction)
    }
    pub fn set_tree_expanded(&mut self, index: usize, expanded: bool) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        runtime
            .store_mut()
            .set_tree_node_expanded(object, index, expanded);
    }
    pub fn toggle_tree_node(&mut self, index: usize) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        runtime.toggle_tree_node(object, index);
    }
    pub fn expand_tree(&mut self) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        runtime.expand_tree(object);
    }
    pub fn collapse_tree(&mut self) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        runtime.collapse_tree(object);
    }
    /// Expand a folder and every descendant folder using its current logical
    /// preorder index, as in native GTree.expandAll(folder). Ancestors and other
    /// branches keep their states. Returns whether any folder state changed.
    pub fn expand_tree_branch(&mut self, index: usize) -> bool {
        self.runtime
            .store_mut()
            .set_tree_branch_expanded(self.object, index, true)
    }
    /// Collapse a folder and every descendant folder, including hidden ones.
    /// Uses the logical preorder index (not the visible row index). Row entities
    /// are retained; Sync publishes visibility, layout and selection changes.
    pub fn collapse_tree_branch(&mut self, index: usize) -> bool {
        self.runtime
            .store_mut()
            .set_tree_branch_expanded(self.object, index, false)
    }
    pub fn select_tree_node(&mut self, index: usize, scroll_to_view: bool) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        let valid = matches!(runtime.store().object(object).map(|o|o.control()),Some(ControlData::Tree(data)) if index<data.node_count());
        if valid {
            runtime.expand_tree_to(object, index);
            if let Some(visible) = runtime.store().tree_visible_index_of_node(object, index) {
                runtime
                    .store_mut()
                    .add_list_selection_with_scroll(object, visible, scroll_to_view);
            }
        }
    }
    /// Select a node by its current visible GTree child index.
    pub fn select_tree_visible_node(&mut self, visible_index: usize, scroll_to_view: bool) -> bool {
        let runtime = &mut *self.runtime;
        let object = self.object;
        let Some(index) = runtime
            .store()
            .tree_node_at_visible_index(object, visible_index)
        else {
            return false;
        };
        runtime.expand_tree_to(object, index);
        runtime
            .store()
            .tree_visible_index_of_node(object, index)
            .is_some_and(|visible| {
                runtime
                    .store_mut()
                    .add_list_selection_with_scroll(object, visible, scroll_to_view)
            })
    }
    /// Lock a scroll header in logical pixels; zero releases it. Call in Update
    /// to set the boundary before the first release animation tick. Returns
    /// whether the lock changed; invalid sizes and non-scroll objects are ignored.
    pub fn lock_scroll_header(&mut self, size: f32) -> bool {
        self.runtime
            .store_mut()
            .lock_scroll_header(self.object, size)
    }
    /// Lock a scroll footer in logical pixels; zero releases it. Like header
    /// locking, this applies immediately and reports whether the lock changed.
    pub fn lock_scroll_footer(&mut self, size: f32) -> bool {
        self.runtime
            .store_mut()
            .lock_scroll_footer(self.object, size)
    }
    pub fn set_scroll_position(&mut self, position: Vec2, allow_bounce: bool) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        if position.is_finite() {
            runtime
                .store_mut()
                .set_scroll_pos(object, position.x, position.y, allow_bounce);
        }
    }
    /// Scroll a logical list item into view without changing its selection.
    pub fn scroll_list_item_to_view(&mut self, index: usize, animated: bool) {
        self.runtime
            .store_mut()
            .scroll_list_item_to_view(self.object, index, animated, false);
    }
    /// Native resizeToFit: fit height for SingleColumn/FlowHorizontal, width
    /// otherwise. None uses the native 100000-item limit. Ordinary lists apply
    /// min_size; virtual lists use template dimensions and ignore that minimum.
    /// Measures ready text before fitting and preserves margins/bar gutters.
    /// Returns whether the effective size changed; Sync projects ECS geometry.
    pub fn resize_list_to_fit(&mut self, item_count: Option<usize>, min_size: f32) -> bool {
        if !min_size.is_finite()
            || min_size < 0.
            || self
                .runtime
                .store()
                .list_layout_settings(self.object)
                .is_none()
        {
            return false;
        }
        self.runtime
            .text_measurer
            .borrow_mut()
            .ensure_subtree(&mut self.runtime.store, self.object);
        self.runtime
            .store_mut()
            .resize_list_to_fit(self.object, item_count, min_size)
    }
    /// Native getMaxItemWidth: maximum unscaled materialized row width,
    /// including hidden rows. Returns None for a non-list object.
    pub fn max_list_item_width(&self) -> Option<f32> {
        self.runtime.store().list_max_item_width(self.object)
    }
    /// Read a cached virtual-row rectangle in logical content coordinates.
    /// Returns None for non-virtual lists or indices outside the logical count.
    pub fn virtual_item_rect(&self, index: usize) -> Option<fairygui_core::Rect> {
        self.runtime.store().virtual_item_rect(self.object, index)
    }
    /// Native virtualItemSize baseline, independent of measured row dimensions.
    pub fn virtual_item_size(&self) -> Option<Vec2> {
        self.runtime
            .store()
            .virtual_item_size(self.object)
            .map(|size| Vec2::new(size.width, size.height))
    }
    /// Change an initialized virtual list's baseline. Existing cached row sizes
    /// and the pane's scroll step remain intact. Sync refreshes visible rows.
    pub fn set_virtual_item_size(
        &mut self,
        size: Vec2,
    ) -> Result<(), fairygui_core::object::VirtualListError> {
        self.runtime
            .store_mut()
            .set_virtual_item_size(self.object, fairygui_core::Size::new(size.x, size.y))
    }
    pub fn select_list_index(&mut self, index: usize, scroll_to_view: bool) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        runtime
            .store_mut()
            .add_list_selection_with_scroll(object, index, scroll_to_view);
    }
    pub fn scroll_to(&mut self, position: Vec2, animated: bool) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        if position.is_finite() {
            runtime.store_mut().layout_scroll_bars(object);
            runtime
                .store_mut()
                .set_scroll_pos_animated(object, position.x, position.y, animated);
        }
    }
    pub fn set_scroll_percentage(&mut self, percentage: Vec2, animated: bool) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        if percentage.is_finite() {
            runtime.store_mut().layout_scroll_bars(object);
            if let Some(pane) = runtime.store().scroll_pane(object) {
                let max = pane.max_scroll_pos();
                let position = percentage.clamp(Vec2::ZERO, Vec2::ONE) * Vec2::new(max.x, max.y);
                runtime
                    .store_mut()
                    .set_scroll_pos_animated(object, position.x, position.y, animated);
            }
        }
    }
    pub fn scroll_to_view(
        &mut self,
        rect: fairygui_core::geom::Rect,
        animated: bool,
        set_first: bool,
    ) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        let rect = &rect;
        runtime
            .store_mut()
            .scroll_rect_to_view(object, *rect, animated, set_first);
    }
    pub fn play_transition(&mut self, name: impl Into<String>, times: i32) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        let name = name.into();
        let name = &name;
        runtime.store_mut().play_transition(object, name, times);
    }
    pub fn play_transition_with_options(
        &mut self,
        name: impl Into<String>,
        options: fairygui_core::transition::TransitionPlayOptions,
    ) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        let name = name.into();
        let name = &name;
        let options = &options;
        runtime
            .store_mut()
            .play_transition_with_options(object, name, *options);
    }
    pub fn set_transition_paused(&mut self, name: impl Into<String>, paused: bool) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        let name = name.into();
        let name = &name;
        runtime
            .store_mut()
            .set_transition_paused(object, name, paused);
    }
    pub fn set_transition_time_scale(&mut self, name: impl Into<String>, scale: f32) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        let name = name.into();
        let name = &name;
        if scale.is_finite() {
            runtime
                .store_mut()
                .set_transition_time_scale(object, name, scale);
        }
    }
    pub fn play_transition_reverse(&mut self, name: impl Into<String>, delay: f32) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        let name = name.into();
        let name = &name;
        if delay.is_finite() {
            runtime
                .store_mut()
                .play_transition_reverse(object, name, delay);
        }
    }
    pub fn stop_transition(&mut self, name: impl Into<String>) {
        let runtime = &mut *self.runtime;
        let object = self.object;
        let name = name.into();
        let name = &name;
        runtime.store_mut().stop_transition(object, name);
    }
}
type WindowPartSetter = fn(&mut GuiRuntime, usize, Option<GObjectId>) -> bool;

fn set_world_window_part(
    world: &mut World,
    window: Entity,
    part: Option<Entity>,
    set: WindowPartSetter,
) -> bool {
    let Some(object) = world_object(world, window) else {
        return false;
    };
    let part = match part {
        Some(entity) => {
            let Some(object) = world_object(world, entity) else {
                return false;
            };
            Some(object)
        }
        None => None,
    };
    let Some(mut runtime) = world.get_non_send_mut::<GuiRuntime>() else {
        return false;
    };
    let Some(index) = runtime.window_index(object) else {
        return false;
    };
    set(&mut runtime, index, part)
}

/// Direct object access for exclusive systems and tests.
pub trait GuiWorldExt {
    /// Equivalent of GuiAnimations::sync_status for exclusive systems.
    fn gui_sync_animation_status(&mut self, target: Entity, source: Entity) -> bool;
    /// Immediate equivalent of GuiMut::set_mask for exclusive systems.
    fn gui_set_mask(&mut self, owner: Entity, source: Option<Entity>, reversed: bool) -> bool;
    fn gui_mut(&mut self, entity: Entity) -> Option<GuiObjectMut<'_>>;
    /// Immediate equivalent of GuiMut::set_window_content, including ECS mounts.
    fn gui_set_window_content(&mut self, window: Entity, content: Option<Entity>) -> bool;
    /// Immediate equivalent of GuiMut::set_window_close_button.
    fn gui_set_window_close_button(&mut self, window: Entity, button: Option<Entity>) -> bool;
    /// Immediate equivalent of GuiMut::set_window_drag_area.
    fn gui_set_window_drag_area(&mut self, window: Entity, area: Option<Entity>) -> bool;
    /// Immediate equivalent of GuiMut::set_window_content_area.
    fn gui_set_window_content_area(&mut self, window: Entity, area: Option<Entity>) -> bool;
    /// Equivalent of GuiMut::scroll_object_to_view for exclusive systems.
    fn gui_scroll_object_to_view(
        &mut self,
        container: Entity,
        target: Entity,
        animated: bool,
        set_first: bool,
    ) -> bool;
    /// Equivalent of GuiMut::dispatch_custom for exclusive systems.
    fn gui_dispatch_custom(
        &mut self,
        entity: Entity,
        name: impl Into<String>,
        data: crate::GuiEventData,
    ) -> bool;
    /// Immediate equivalent of GuiMut::swap_children for exclusive systems.
    fn gui_swap_children(&mut self, first: Entity, second: Entity) -> bool;
    /// Immediate equivalent of GuiMut::set_group for exclusive systems.
    fn gui_set_group(&mut self, member: Entity, group: Option<Entity>) -> bool;
    /// Immediate equivalent of GuiMut::add_relation for exclusive systems.
    fn gui_add_relation(
        &mut self,
        owner: Entity,
        target: Entity,
        relation: crate::RelationType,
        percent: bool,
    ) -> bool;
    fn gui_remove_relation(
        &mut self,
        owner: Entity,
        target: Entity,
        relation: crate::RelationType,
    ) -> bool;
    fn gui_has_relation(
        &mut self,
        owner: Entity,
        target: Entity,
        relation: crate::RelationType,
    ) -> bool;
    fn gui_clear_relations_to(&mut self, owner: Entity, target: Entity) -> bool;
}

fn dispatch_custom(
    runtime: &mut GuiRuntime,
    object: GObjectId,
    name: String,
    data: crate::GuiEventData,
) {
    runtime.dispatch_event(
        fairygui_core::object::UiEvent::new(fairygui_core::object::EventKind::Other(name), object)
            .with_data(data),
    );
}

fn set_group(runtime: &mut GuiRuntime, member: GObjectId, group: Option<GObjectId>) -> bool {
    let Some(object) = runtime.store().object(member) else {
        return false;
    };
    if object.group() == group {
        return false;
    }
    if let Some(group) = group {
        let Some(target) = runtime.store().object(group) else {
            return false;
        };
        if target.kind() != ObjectType::Group
            || object.parent().is_none()
            || object.parent() != target.parent()
        {
            return false;
        }
    }
    runtime.store_mut().set_group(member, group);
    runtime.store().object(member).unwrap().group() == group
}

fn world_object(world: &World, entity: Entity) -> Option<GObjectId> {
    resolve_object(
        world.get_non_send::<GuiRuntime>()?,
        entity,
        world.get::<GObjectRef>(entity),
        world.get::<GuiView>(entity),
        world.get::<windows::FairyGuiWindow>(entity),
    )
}
impl GuiWorldExt for World {
    fn gui_set_window_close_button(&mut self, window: Entity, button: Option<Entity>) -> bool {
        set_world_window_part(self, window, button, GuiRuntime::set_window_close_button)
    }
    fn gui_set_window_drag_area(&mut self, window: Entity, area: Option<Entity>) -> bool {
        set_world_window_part(self, window, area, GuiRuntime::set_window_drag_area)
    }
    fn gui_set_window_content_area(&mut self, window: Entity, area: Option<Entity>) -> bool {
        set_world_window_part(self, window, area, GuiRuntime::set_window_content_area)
    }
    fn gui_set_window_content(&mut self, window: Entity, content: Option<Entity>) -> bool {
        let mut state = bevy::ecs::system::SystemState::<GuiMut>::new(self);
        let result = state
            .get_mut(self)
            .is_ok_and(|mut gui| gui.set_window_content(window, content));
        state.apply(self);
        result
    }
    fn gui_sync_animation_status(&mut self, target: Entity, source: Entity) -> bool {
        crate::animation_sync::sync_world(self, target, source)
    }
    fn gui_set_mask(&mut self, owner: Entity, source: Option<Entity>, reversed: bool) -> bool {
        let Some(owner) = world_object(self, owner) else {
            return false;
        };
        let source = match source {
            Some(source) => {
                let Some(source) = world_object(self, source) else {
                    return false;
                };
                Some(source)
            }
            None => None,
        };
        self.get_non_send_mut::<GuiRuntime>()
            .is_some_and(|mut runtime| {
                runtime
                    .store_mut()
                    .set_component_mask(owner, source, reversed)
            })
    }
    fn gui_scroll_object_to_view(
        &mut self,
        container: Entity,
        target: Entity,
        animated: bool,
        set_first: bool,
    ) -> bool {
        let Some((container, target)) =
            world_object(self, container).zip(world_object(self, target))
        else {
            return false;
        };
        self.get_non_send_mut::<GuiRuntime>()
            .is_some_and(|mut runtime| {
                runtime
                    .store_mut()
                    .scroll_object_to_view(container, target, animated, set_first)
            })
    }
    fn gui_dispatch_custom(
        &mut self,
        entity: Entity,
        name: impl Into<String>,
        data: crate::GuiEventData,
    ) -> bool {
        let Some(object) = world_object(self, entity) else {
            return false;
        };
        let Some(mut runtime) = self.get_non_send_mut::<GuiRuntime>() else {
            return false;
        };
        dispatch_custom(&mut runtime, object, name.into(), data);
        true
    }

    fn gui_swap_children(&mut self, first: Entity, second: Entity) -> bool {
        let Some((first, second)) = world_object(self, first).zip(world_object(self, second))
        else {
            return false;
        };
        self.get_non_send_mut::<GuiRuntime>()
            .is_some_and(|mut runtime| runtime.store_mut().swap_children(first, second))
    }

    fn gui_set_group(&mut self, member: Entity, group: Option<Entity>) -> bool {
        let Some(member) = world_object(self, member) else {
            return false;
        };
        let group = match group {
            Some(entity) => {
                let Some(group) = world_object(self, entity) else {
                    return false;
                };
                Some(group)
            }
            None => None,
        };
        self.get_non_send_mut::<GuiRuntime>()
            .is_some_and(|mut runtime| set_group(&mut runtime, member, group))
    }

    fn gui_mut(&mut self, entity: Entity) -> Option<GuiObjectMut<'_>> {
        let object = world_object(self, entity)?;
        let runtime = self.get_non_send_mut::<GuiRuntime>()?.into_inner();
        runtime.store().object(object)?;
        Some(GuiObjectMut { runtime, object })
    }
    fn gui_add_relation(
        &mut self,
        owner: Entity,
        target: Entity,
        relation: crate::RelationType,
        percent: bool,
    ) -> bool {
        let Some((owner, target)) = world_object(self, owner).zip(world_object(self, target))
        else {
            return false;
        };
        self.get_non_send_mut::<GuiRuntime>()
            .is_some_and(|mut runtime| {
                runtime
                    .store_mut()
                    .add_relation(owner, target, relation, percent)
            })
    }
    fn gui_remove_relation(
        &mut self,
        owner: Entity,
        target: Entity,
        relation: crate::RelationType,
    ) -> bool {
        let Some((owner, target)) = world_object(self, owner).zip(world_object(self, target))
        else {
            return false;
        };
        self.get_non_send_mut::<GuiRuntime>()
            .is_some_and(|mut runtime| runtime.store_mut().remove_relation(owner, target, relation))
    }
    fn gui_has_relation(
        &mut self,
        owner: Entity,
        target: Entity,
        relation: crate::RelationType,
    ) -> bool {
        let Some((owner, target)) = world_object(self, owner).zip(world_object(self, target))
        else {
            return false;
        };
        self.get_non_send_mut::<GuiRuntime>()
            .is_some_and(|mut runtime| runtime.store_mut().has_relation(owner, target, relation))
    }
    fn gui_clear_relations_to(&mut self, owner: Entity, target: Entity) -> bool {
        let Some((owner, target)) = world_object(self, owner).zip(world_object(self, target))
        else {
            return false;
        };
        self.get_non_send_mut::<GuiRuntime>()
            .is_some_and(|mut runtime| runtime.store_mut().clear_relations_to(owner, target))
    }
}
impl GuiRuntime {
    /// Edit an already materialized object by its view or owner entity.
    pub fn edit(&mut self, entity: Entity, edit: impl FnOnce(&mut GuiObjectMut<'_>)) -> bool {
        let object = self
            .entities
            .iter()
            .find_map(|(&object, &view)| (view == entity).then_some(object))
            .or_else(|| self.view_object(entity))
            .or_else(|| self.ecs_window_object(entity));
        let Some(object) = object.filter(|&object| self.store().contains(object)) else {
            return false;
        };
        edit(&mut GuiObjectMut {
            runtime: self,
            object,
        });
        true
    }
}

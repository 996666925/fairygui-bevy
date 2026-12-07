//! An explicit stage and the lifecycle of entity-owned views.
use crate::{GObjectRef, GuiReady, GuiRuntime, GuiViewState};
use bevy::ecs::bundle::Bundle;
use bevy::ecs::component::ComponentId;
use bevy::ecs::system::EntityCommands;
use bevy::prelude::*;
use fairygui_core::object::GObjectId;

/// The application's FairyGUI stage. One stage is supported per runtime.
/// Views may share this root; it never selects a package component.
/// By default it follows the primary window (or GuiInputSettings::window).
#[derive(Component, Debug, Clone, PartialEq)]
pub struct FairyGuiRoot {
    pub window: Option<Entity>,
    pub position: Vec2,
    pub size: Option<Vec2>,
    pub follow_window_size: bool,
}
impl Default for FairyGuiRoot {
    fn default() -> Self {
        Self {
            window: None,
            position: Vec2::ZERO,
            size: None,
            follow_window_size: true,
        }
    }
}
impl FairyGuiRoot {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn with_window(mut self, window: Entity) -> Self {
        self.window = Some(window);
        self
    }
    pub fn with_position(mut self, position: Vec2) -> Self {
        self.position = position;
        self
    }
    pub fn with_size(mut self, size: Vec2) -> Self {
        self.size = Some(size);
        self.follow_window_size = false;
        self
    }
    pub fn with_window_size(mut self) -> Self {
        self.follow_window_size = true;
        self
    }
}

// Capture only components introduced by materialization, so rebuilding a view
// preserves its application components, source, observers and entity identity.
#[derive(Component, Default)]
struct Projection {
    before: Vec<ComponentId>,
    generated: Vec<ComponentId>,
    children_before: Vec<Entity>,
    children: Vec<Entity>,
}
pub(crate) fn begin_projection(commands: &mut Commands, target: Entity) {
    commands.queue(move |world: &mut World| {
        if let Ok(entity) = world.get_entity(target) {
            let before = entity.archetype().components().to_vec();
            let children_before = entity
                .get::<Children>()
                .map(|children| children.iter().collect())
                .unwrap_or_default();
            world.entity_mut(target).insert(Projection {
                before,
                generated: Vec::new(),
                children_before,
                children: Vec::new(),
            });
        }
    });
}
pub(crate) fn insert<B: Bundle>(entity: &mut EntityCommands, bundle: B) {
    let target = entity.id();
    entity.insert(bundle);
    entity.commands().queue(move |world: &mut World| {
        let contributed = world
            .register_bundle::<B>()
            .contributed_components()
            .to_vec();
        if let Some(mut projection) = world.get_mut::<Projection>(target) {
            for id in contributed {
                if !projection.before.contains(&id) && !projection.generated.contains(&id) {
                    projection.generated.push(id);
                }
            }
        }
    });
}
pub(crate) fn finish_projection(commands: &mut Commands, target: Entity) {
    commands.queue(move |world: &mut World| {
        if let Some(projection) = world.get::<Projection>(target) {
            let children = world
                .get::<Children>(target)
                .into_iter()
                .flat_map(|children| children.iter())
                .filter(|child| {
                    !projection.children_before.contains(child)
                        && world.get::<GObjectRef>(*child).is_none()
                })
                .collect();
            world.get_mut::<Projection>(target).unwrap().children = children;
            world.entity_mut(target).insert(GuiReady(target));
        }
    });
}

pub(crate) fn clear_projection(world: &mut World, target: Entity) {
    if world.get_entity(target).is_err() {
        return;
    }
    // Native children are disposed from the object store first. Rendering-only
    // child surfaces and sibling inline images belong to this projection too.
    crate::extension::clear_projection(world, target);
    let mut parts = world
        .get::<Projection>(target)
        .map(|projection| projection.children.clone())
        .unwrap_or_default();
    if let Some(children) = world.get::<Children>(target) {
        parts.extend(children.iter().filter(|child| {
            world.get::<crate::graph::GraphSurface>(*child).is_some()
                || world.get::<super::content::ContentVisual>(*child).is_some()
                || world.get::<TextSpan>(*child).is_some()
        }));
    }
    if let Some(glyphs) = world.get::<super::BitmapGlyphs>(target) {
        parts.extend(glyphs.0.iter().copied());
    }
    if let Some(lines) = world.get::<super::BitmapDecorations>(target) {
        parts.extend(lines.0.iter().copied());
    }
    if let Some(images) = world.get::<super::InlineImageParts>(target) {
        parts.extend(images.iter());
    }
    for part in parts {
        if let Ok(part) = world.get_entity_mut(part) {
            part.despawn();
        }
    }
    let authored = crate::properties::clear_source_properties(world, target);
    let Ok(mut entity) = world.get_entity_mut(target) else {
        return;
    };
    let generated = entity
        .take::<Projection>()
        .map(|p| p.generated)
        .unwrap_or_default();
    // ChildOf must be removed before a former native parent's recursive despawn.
    entity.remove::<(ChildOf, GObjectRef, GuiReady, GuiViewState)>();
    let generated: Vec<_> = generated
        .into_iter()
        .filter(|id| !authored.contains(id))
        .collect();
    entity.remove_by_ids(&generated);
    entity.remove::<(
        Text,
        TextFont,
        TextColor,
        TextLayout,
        bevy::text::LineHeight,
        bevy::text::LetterSpacing,
        Underline,
        bevy::text::TextCursorStyle,
    )>();
    entity.remove::<(
        bevy::text::ComputedTextBlock,
        bevy::text::TextLayoutInfo,
        bevy::ui::widget::TextNodeFlags,
        bevy::text::FontHinting,
        super::text_fonts::TextFontBinding,
        super::InputPresentation,
        bevy::text::EditableText,
    )>();
    entity.remove::<(
        super::BitmapGlyphs,
        super::BitmapDecorations,
        super::BitmapTextMetrics,
        super::RichTextBlock,
        super::BitmapRichText,
        super::InlineImageParts,
    )>();
    // These snapshots are added after materialization. They describe the old
    // native object and must never survive a template change or source removal.
    entity.remove::<crate::graph::GraphRender>();
    entity.remove::<(
        crate::GuiObjectInfo,
        crate::GuiSpace,
        crate::GuiScrollState,
        crate::GuiTransitions,
        crate::GuiTweens,
    )>();
    entity.remove::<(
        crate::GuiInputState,
        crate::GuiListState,
        crate::GuiTreeState,
        crate::GuiMaskState,
        crate::GuiObjectDragState,
    )>();
}
impl GuiRuntime {
    pub(super) fn remove_view_entity(
        &mut self,
        commands: &mut Commands,
        object: GObjectId,
        entity: Entity,
    ) {
        if self.source_entities.remove(&object).is_some() {
            commands.queue(move |world: &mut World| clear_projection(world, entity));
        } else {
            commands.queue(move |world: &mut World| {
                if let Ok(entity) = world.get_entity_mut(entity) {
                    entity.despawn();
                }
            });
        }
    }
}

pub(crate) fn sync_root(
    mut commands: Commands,
    roots: Query<(Entity, Ref<FairyGuiRoot>)>,
    windows: Query<(Entity, &Window, Has<bevy::window::PrimaryWindow>)>,
    ready: Query<(), With<GuiReady>>,
    mut settings: Option<ResMut<crate::GuiInputSettings>>,
    mut runtime: NonSendMut<GuiRuntime>,
) {
    if let Some(previous) = runtime.stage_entity
        && roots.get(previous).is_err()
    {
        if let Some(object) = runtime.root_container() {
            runtime.despawn_subtree(&mut commands, object);
        }
        runtime.root = None;
        runtime.stage_entity = None;
    }
    // A runtime has one native GRoot, shared by panels, popups and windows.
    let chosen = runtime
        .stage_entity
        .and_then(|entity| roots.get(entity).ok())
        .or_else(|| roots.iter().min_by_key(|(entity, _)| entity.to_bits()));
    let Some((entity, source)) = chosen else {
        return;
    };
    if roots.iter().count() > 1 && roots.iter().any(|(_, root)| root.is_changed()) {
        tracing::error!("Only one FairyGuiRoot is supported per FairyGuiPlugin runtime");
    }
    if let Some(window) = source.window
        && let Some(settings) = settings.as_mut()
        && settings.window != Some(window)
    {
        settings.window = Some(window);
    }
    let requested_window = source
        .window
        .or_else(|| settings.as_ref().and_then(|s| s.window));
    let window_size = windows
        .iter()
        .find(|(entity, _, primary)| {
            requested_window.map_or(*primary, |requested| requested == *entity)
        })
        .map(|(_, window, _)| Vec2::new(window.width(), window.height()));
    let size = if source.follow_window_size {
        window_size.or(source.size)
    } else {
        source.size
    }
    .unwrap_or(Vec2::new(800., 600.));
    let size = if size.is_finite() {
        size.max(Vec2::ZERO)
    } else {
        Vec2::ZERO
    };
    let native_size = fairygui_core::Size::new(size.x, size.y);
    let object = runtime.ensure_root(native_size);
    if runtime.stage_entity != Some(entity) {
        // An implicit root may already exist for a window. Rebind that stage to
        // the requested entity, preserving native children and modal state.
        if let Some(old) = runtime.entities.remove(&object) {
            commands.queue(move |world: &mut World| {
                if let Ok(mut old) = world.get_entity_mut(old) {
                    old.remove::<Children>();
                    old.despawn();
                }
            });
        }
        runtime.source_entities.insert(object, entity);
        runtime.queue_spawn(object);
        runtime.stage_entity = Some(entity);
    }
    runtime.viewport_size = Some(native_size);
    runtime.set_root_size(native_size);
    if source.is_changed() && source.position.is_finite() {
        runtime
            .store
            .set_xy(object, source.position.x, source.position.y);
    }
    if runtime.entities.contains_key(&object) && !ready.contains(entity) {
        commands.entity(entity).insert(GuiReady(entity));
    }
}

#[cfg(test)]
#[path = "view_tests.rs"]
mod tests;

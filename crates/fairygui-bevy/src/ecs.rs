//! ECS queries for FairyGUI roots and logical control hierarchies.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use fairygui_core::object::GObject;
use fairygui_core::package::ObjectType;

use crate::GuiWindowState;
use crate::list::GuiListState;
use crate::runtime::{GObjectRef, GuiRuntime, GuiViewState};

#[cfg(test)]
#[path = "ecs_scroll_tests.rs"]
mod scroll_tests;
#[cfg(test)]
#[path = "ecs_space_tests.rs"]
mod space_tests;

#[cfg(test)]
#[path = "ecs_initialize_tests.rs"]
mod initialize_tests;
#[cfg(test)]
#[path = "ecs_transition_schema_tests.rs"]
mod transition_schema_tests;
#[cfg(test)]
#[path = "ecs_transition_tests.rs"]
mod transition_tests;

/// Read-only state of one exported transition, with time and duration in seconds.
#[derive(Debug, Clone, PartialEq)]
pub struct GuiTransitionState {
    name: String,
    playing: bool,
    paused: bool,
    reversed: bool,
    time: f32,
    duration: f32,
    time_scale: f32,
    play_generation: u64,
    auto_play: bool,
    auto_play_times: i32,
    auto_play_delay: f32,
    label_names: Vec<String>,
}

impl GuiTransitionState {
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn is_playing(&self) -> bool {
        self.playing
    }
    pub fn is_paused(&self) -> bool {
        self.paused
    }
    pub fn is_reversed(&self) -> bool {
        self.reversed
    }
    pub fn time(&self) -> f32 {
        self.time
    }
    /// Exported nominal duration; repeated and nested tasks can finish later.
    pub fn duration(&self) -> f32 {
        self.duration
    }
    pub fn time_scale(&self) -> f32 {
        self.time_scale
    }
    pub fn play_generation(&self) -> u64 {
        self.play_generation
    }

    pub fn auto_play(&self) -> bool {
        self.auto_play
    }
    pub fn auto_play_times(&self) -> i32 {
        self.auto_play_times
    }
    pub fn auto_play_delay(&self) -> f32 {
        self.auto_play_delay
    }

    /// Available nonempty start/end label names, sorted and deduplicated.
    /// Action repetition and export order do not change this name set.
    pub fn label_names(&self) -> &[String] {
        &self.label_names
    }

    pub(crate) fn matches_label_names(&self, expected: &[&str]) -> bool {
        self.label_names
            .iter()
            .all(|label| expected.contains(&label.as_str()))
            && expected
                .iter()
                .all(|label| self.label_names.iter().any(|name| name == label))
    }

    fn matches(&self, source: &fairygui_core::transition::Transition) -> bool {
        self.name == source.name
            && source.matches_label_names(&self.label_names)
            && self.playing == source.is_playing()
            && self.paused == source.is_paused()
            && self.reversed == source.is_reversed()
            && self.time == source.time()
            && self.duration == source.total_duration
            && self.time_scale == source.time_scale()
            && self.play_generation == source.play_generation()
            && self.auto_play == source.auto_play
            && self.auto_play_times == source.auto_play_times
            && self.auto_play_delay == source.auto_play_delay
    }

    fn from_transition(source: &fairygui_core::transition::Transition) -> Self {
        let mut label_names: Vec<_> = source.label_names().map(str::to_owned).collect();
        label_names.sort_unstable();
        label_names.dedup();
        Self {
            name: source.name.clone(),
            playing: source.is_playing(),
            paused: source.is_paused(),
            reversed: source.is_reversed(),
            time: source.time(),
            duration: source.total_duration,
            time_scale: source.time_scale(),
            play_generation: source.play_generation(),
            auto_play: source.auto_play,
            auto_play_times: source.auto_play_times,
            auto_play_delay: source.auto_play_delay,
            label_names,
        }
    }
}

/// Exported transitions in package order. Refreshed before Publish and after
/// Sync; absent on objects without transitions. Edit through GuiMut::transition_mut.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct GuiTransitions(Vec<GuiTransitionState>);

impl GuiTransitions {
    pub fn states(&self) -> &[GuiTransitionState] {
        &self.0
    }
    pub fn get(&self, name: &str) -> Option<&GuiTransitionState> {
        self.0.iter().find(|state| state.name == name)
    }
}

/// A materialized UI, available in `GuiSchedule::Initialize`.
/// For GuiView and FairyGuiRoot this contains the entity itself. Window
/// controllers still point at their separately managed window surface.
/// Removed during source replacement and inserted when the new object is ready.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuiReady(pub Entity);

/// Native refresh overlay. Sizes use logical pixels; source size is the
/// exported size, independent of the current pull extent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GuiPullPart {
    pub entity: Entity,
    pub size: Vec2,
    pub source_size: Vec2,
}

/// Read-only scroll-pane state in logical pixels, refreshed before input events
/// publish and after Sync. Absent on controls without a scroll pane.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct GuiScrollState {
    position: Vec2,
    display_position: Vec2,
    view_size: Vec2,
    content_size: Vec2,
    max_position: Vec2,
    percentage: Vec2,
    display_percentage: Vec2,
    current_page: IVec2,
    animating: bool,
    dragging: bool,
    header: Option<GuiPullPart>,
    footer: Option<GuiPullPart>,
    refresh_vertical: Option<bool>,
    header_locked_size: f32,
    footer_locked_size: f32,
}

impl GuiScrollState {
    pub fn is_dragging(&self) -> bool {
        self.dragging
    }
    /// Logical endpoint requested by an animated scroll.
    pub fn position(&self) -> Vec2 {
        self.position
    }

    /// Current offset used for rendering and hit testing during animation.
    pub fn display_position(&self) -> Vec2 {
        self.display_position
    }

    pub fn view_size(&self) -> Vec2 {
        self.view_size
    }

    pub fn content_size(&self) -> Vec2 {
        self.content_size
    }

    pub fn max_position(&self) -> Vec2 {
        self.max_position
    }

    /// Clamped 0..=1 logical progress; zero on an axis without overflow.
    pub fn percentage(&self) -> Vec2 {
        self.percentage
    }

    pub fn display_percentage(&self) -> Vec2 {
        self.display_percentage
    }

    pub fn current_page(&self) -> IVec2 {
        self.current_page
    }

    pub fn is_animating(&self) -> bool {
        self.animating
    }
    pub fn header(&self) -> Option<&GuiPullPart> {
        self.header.as_ref()
    }
    pub fn footer(&self) -> Option<&GuiPullPart> {
        self.footer.as_ref()
    }
    /// True for a vertical refresh axis, false for horizontal; absent without refresh resources.
    pub fn refresh_vertical(&self) -> Option<bool> {
        self.refresh_vertical
    }
    pub fn header_locked_size(&self) -> f32 {
        self.header_locked_size
    }
    pub fn footer_locked_size(&self) -> f32 {
        self.footer_locked_size
    }
}

/// Controller pages in package order. Edit selection through `get_mut`; page
/// metadata and the previous native index are refreshed by the runtime.
/// Updates before input events publish, before AfterLayout, and after Sync.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct GuiControllers(Vec<GuiControllerState>);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiControllerState {
    name: String,
    page_ids: Vec<String>,
    page_names: Vec<String>,
    /// Requested page index. Sync applies native gears and controller actions,
    /// then publishes the resulting index. Out-of-range indices select no page.
    pub selected_index: i32,
    previous_index: i32,
}
impl GuiControllerState {
    /// Select by exported page name. An unknown name selects the first page.
    pub fn set_selected_page_name(&mut self, name: &str) -> bool {
        let index = self
            .page_names
            .iter()
            .position(|page| page == name)
            .unwrap_or(0);
        let changed = self.selected_index != index as i32;
        self.selected_index = index as i32;
        changed
    }
    /// Select by exported page ID; an unknown ID cancels selection.
    pub fn set_selected_page_id(&mut self, id: &str) -> bool {
        let index = self
            .page_ids
            .iter()
            .position(|page| page == id)
            .map_or(-1, |i| i as i32);
        let changed = self.selected_index != index;
        self.selected_index = index;
        changed
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn page_ids(&self) -> &[String] {
        &self.page_ids
    }
    pub fn page_names(&self) -> &[String] {
        &self.page_names
    }
    pub fn selected_index(&self) -> i32 {
        self.selected_index
    }
    pub fn previous_index(&self) -> i32 {
        self.previous_index
    }
    pub fn selected_page_id(&self) -> Option<&str> {
        usize::try_from(self.selected_index)
            .ok()
            .and_then(|index| self.page_ids.get(index))
            .map(String::as_str)
    }
    pub fn selected_page_name(&self) -> Option<&str> {
        usize::try_from(self.selected_index)
            .ok()
            .and_then(|index| self.page_names.get(index))
            .map(String::as_str)
    }
}
impl GuiControllers {
    /// Initial page indices to apply once the owner's package becomes available.
    /// Exported page metadata is filled during synchronization. Names that do
    /// not exist in the template are ignored; unspecified controllers keep their
    /// exported selections.
    pub fn new<N: Into<String>>(pages: impl IntoIterator<Item = (N, i32)>) -> Self {
        Self(
            pages
                .into_iter()
                .map(|(name, selected_index)| GuiControllerState {
                    name: name.into(),
                    page_ids: Vec::new(),
                    page_names: Vec::new(),
                    selected_index,
                    previous_index: -1,
                })
                .collect(),
        )
    }
    pub fn states(&self) -> &[GuiControllerState] {
        &self.0
    }
    pub fn get(&self, name: &str) -> Option<&GuiControllerState> {
        self.0.iter().find(|state| state.name == name)
    }
    pub fn get_mut(&mut self, name: &str) -> Option<&mut GuiControllerState> {
        self.0.iter_mut().find(|state| state.name == name)
    }
}

/// Writable native text property, before translation, markup and masking.
///
/// Buttons expose their base title; labels and combo boxes forward to the title
/// child. Inputs expose committed text, excluding prompts and IME preedit.
/// Absent on objects without a text property. Edit this component directly.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct GuiText(pub String);

impl GuiText {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }
    pub fn set(&mut self, value: impl Into<String>) {
        self.0 = value.into();
    }
    pub fn value(&self) -> &str {
        &self.0
    }
}

/// Native icon URL of a Loader, button, label or combo box. Empty means no icon;
/// buttons expose the base icon even while a selected icon is displayed.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct GuiIcon(pub String);
impl GuiIcon {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }
    pub fn set(&mut self, value: impl Into<String>) {
        self.0 = value.into();
    }
    pub fn value(&self) -> &str {
        &self.0
    }
}

/// Native sibling priority. Ordinary children (0) precede the ascending sorted
/// suffix. Equal nonzero priorities preserve insertion order; negatives clamp
/// to zero. Edit this component directly, including on an unloaded root owner.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct GuiSortingOrder(pub i32);

/// Paint order of a component's children, independent of their logical indices.
/// Arch paints the prefix forward and suffix backward, ending at `apex_index`.
/// The raw apex is retained; painting clamps it to the current child count.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct GuiRenderOrder {
    pub order: crate::ChildrenRenderOrder,
    pub apex_index: i32,
}

/// Writable local drawing and interaction state from the FairyGUI model.
///
/// Explicit visibility, controller/group display visibility and stage attachment
/// are independent. `display_visible` excludes ancestor visibility and clipping;
/// it does not guarantee a painted pixel or an eligible input target.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct GuiDisplay {
    pub visible: bool,
    pub(crate) display_visible: bool,
    pub(crate) on_stage: bool,
    pub alpha: f32,
    pub(crate) effective_alpha: f32,
    pub grayed: bool,
    pub touchable: bool,
}

impl GuiDisplay {
    pub fn visible(&self) -> bool {
        self.visible
    }

    pub fn display_visible(&self) -> bool {
        self.display_visible
    }

    pub fn on_stage(&self) -> bool {
        self.on_stage
    }

    pub fn alpha(&self) -> f32 {
        self.alpha
    }

    /// Product of this object's alpha and all logical ancestors' alpha.
    pub fn effective_alpha(&self) -> f32 {
        self.effective_alpha
    }

    pub fn grayed(&self) -> bool {
        self.grayed
    }

    pub fn touchable(&self) -> bool {
        self.touchable
    }
}

/// Writable FairyGUI geometry, refreshed after `GuiSchedule::AfterSync`.
///
/// Position is relative to the logical parent, in logical pixels, and size is
/// unscaled. Rotation and skew use degrees. These are model values, before
/// Bevy layout, scroll offsets, pivot compensation and inherited transforms.
/// Edit the public fields; Sync applies changed fields to the native model.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct GuiTransform {
    pub position: Vec2,
    pub size: Vec2,
    pub scale: Vec2,
    pub skew: Vec2,
    pub pivot: Vec2,
    pub pivot_as_anchor: bool,
    pub rotation: f32,
}

/// Native logical local/global conversion snapshot, including anchor pivots,
/// ancestor transforms, margins, scroll display offsets and virtual alignment.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct GuiSpace(fairygui_core::object::CoordinateTransform);
impl GuiSpace {
    pub fn local_to_global(&self, point: Vec2) -> Option<Vec2> {
        let point = self
            .0
            .transform_point(fairygui_core::Point::new(point.x, point.y))?;
        Some(Vec2::new(point.x, point.y))
    }
    pub fn global_to_local(&self, point: Vec2) -> Option<Vec2> {
        let point = self
            .0
            .inverse()?
            .transform_point(fairygui_core::Point::new(point.x, point.y))?;
        Some(Vec2::new(point.x, point.y))
    }
    pub fn local_to_global_rect(&self, rect: fairygui_core::Rect) -> Option<fairygui_core::Rect> {
        let low = self.local_to_global(Vec2::new(rect.x, rect.y))?;
        let high = self.local_to_global(Vec2::new(rect.right(), rect.bottom()))?;
        Some(fairygui_core::Rect::new(
            low.x,
            low.y,
            high.x - low.x,
            high.y - low.y,
        ))
    }
    pub fn global_to_local_rect(&self, rect: fairygui_core::Rect) -> Option<fairygui_core::Rect> {
        let low = self.global_to_local(Vec2::new(rect.x, rect.y))?;
        let high = self.global_to_local(Vec2::new(rect.right(), rect.bottom()))?;
        Some(fairygui_core::Rect::new(
            low.x,
            low.y,
            high.x - low.x,
            high.y - low.y,
        ))
    }
}

impl GuiTransform {
    pub fn position(&self) -> Vec2 {
        self.position
    }

    pub fn size(&self) -> Vec2 {
        self.size
    }

    pub fn scale(&self) -> Vec2 {
        self.scale
    }

    pub fn skew(&self) -> Vec2 {
        self.skew
    }

    /// Pivot as a fraction of the unscaled size.
    pub fn pivot(&self) -> Vec2 {
        self.pivot
    }

    pub fn pivot_as_anchor(&self) -> bool {
        self.pivot_as_anchor
    }

    pub fn rotation(&self) -> f32 {
        self.rotation
    }

    pub(crate) fn from_object(object: &GObject) -> Self {
        let pivot = object.pivot();
        Self {
            position: Vec2::new(object.x(), object.y()),
            size: Vec2::new(object.width(), object.height()),
            scale: Vec2::new(object.scale_x(), object.scale_y()),
            skew: Vec2::new(object.skew_x(), object.skew_y()),
            pivot: Vec2::new(pivot.x, pivot.y),
            pivot_as_anchor: object.pivot_as_anchor(),
            rotation: object.rotation(),
        }
    }
}

/// Read-only identity and logical hierarchy of a rendered FairyGUI control.
/// Decorative Bevy entities are excluded, and children retain FairyGUI order.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct GuiObjectInfo {
    name: String,
    package_id: Option<String>,
    package_item_id: Option<String>,
    tooltips: Option<String>,
    kind: ObjectType,
    parent: Option<Entity>,
    group: Option<Entity>,
    children: Vec<Entity>,
    children_in_view: Option<Vec<Entity>>,
}

impl GuiObjectInfo {
    /// Package that supplies the control, including inline controls.
    pub fn package_id(&self) -> Option<&str> {
        self.package_id.as_deref()
    }
    /// Source template item; absent on inline controls.
    pub fn package_item_id(&self) -> Option<&str> {
        self.package_item_id.as_deref()
    }
    pub fn tooltips(&self) -> Option<&str> {
        self.tooltips.as_deref()
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn kind(&self) -> ObjectType {
        self.kind
    }

    pub fn parent(&self) -> Option<Entity> {
        self.parent
    }

    /// Logical GGroup membership; the group and member remain siblings.
    pub fn group(&self) -> Option<Entity> {
        self.group
    }

    pub fn children(&self) -> &[Entity] {
        &self.children
    }

    /// Direct children intersecting this component's native viewport. This is
    /// a geometry query, independent of visibility, scaling or ancestor clips.
    pub fn children_in_view(&self) -> Option<&[Entity]> {
        self.children_in_view.as_deref()
    }
}

// Capture the removal stream boundary without consuming it. A request issued
// after remove+insert belongs to the new component, even with identical templates.
pub(crate) fn removal_status<T: Component>(
    removed: &RemovedComponents<T>,
    owner: Entity,
) -> (bool, usize) {
    removed.messages().map_or((false, 0), |messages| {
        let count = messages.oldest_message_count() + messages.len();
        let recent = messages.get_cursor().read(messages).any(|removed| {
            let entity: Entity = removed.clone().into();
            entity == owner
        });
        (recent, count)
    })
}

/// Read FairyGUI identities and find control entities using only ECS queries.
///
/// Every method accepts either a root owner or a control view entity. Hierarchy
/// and geometry in `Update` read the preceding Sync snapshot.
/// Text, display, scroll and transition state also refresh before input events
/// publish.
/// Use `GuiSchedule::Initialize` to bind controls before their first layout.
#[derive(SystemParam, Debug)]
pub struct GuiQuery<'w, 's> {
    mounts: Query<'w, 's, &'static crate::GuiMountState>,
    roots: Query<'w, 's, &'static GuiReady>,
    objects: Query<'w, 's, &'static GuiObjectInfo>,
    transforms: Query<'w, 's, &'static GuiTransform>,
    pixel_snapping: Query<'w, 's, &'static crate::GuiPixelSnapping>,
    size_constraints: Query<'w, 's, &'static crate::GuiSizeConstraints>,
    spaces: Query<'w, 's, &'static GuiSpace>,
    texts: Query<'w, 's, &'static GuiText>,
    text_formats: Query<'w, 's, &'static crate::GuiTextFormat>,
    text_variables: Query<'w, 's, &'static crate::GuiTextVars>,
    html_options: Query<'w, 's, &'static crate::GuiHtmlOptions>,
    input_settings: Query<'w, 's, &'static crate::GuiTextInputSettings>,
    data: Query<'w, 's, &'static crate::GuiData>,
    button_settings: Query<'w, 's, &'static crate::GuiButtonSettings>,
    graphs: Query<'w, 's, &'static crate::GuiGraph>,
    blend_modes: Query<'w, 's, &'static crate::GuiBlendMode>,
    color_filters: Query<'w, 's, &'static crate::GuiColorFilter>,
    icons: Query<'w, 's, &'static GuiIcon>,
    colors: Query<'w, 's, &'static crate::GuiColor>,
    image_fills: Query<'w, 's, &'static crate::GuiImageFill>,
    image_flips: Query<'w, 's, &'static crate::GuiImageFlip>,
    opaque: Query<'w, 's, &'static crate::GuiOpaque>,
    clip_softness: Query<'w, 's, &'static crate::GuiClipSoftness>,
    margins: Query<'w, 's, &'static crate::GuiMargin>,
    masks: Query<'w, 's, &'static crate::GuiMaskState>,
    view_sizes: Query<'w, 's, &'static crate::GuiViewSize>,
    loader_settings: Query<'w, 's, &'static crate::GuiLoaderSettings>,
    sorting_orders: Query<'w, 's, &'static GuiSortingOrder>,
    render_orders: Query<'w, 's, &'static GuiRenderOrder>,
    loaders: Query<'w, 's, &'static crate::GuiLoaderState>,
    displays: Query<'w, 's, &'static GuiDisplay>,
    scrolls: Query<'w, 's, &'static GuiScrollState>,
    scroll_settings: Query<'w, 's, &'static crate::GuiScrollSettings>,
    list_layouts: Query<'w, 's, &'static crate::GuiListLayout>,
    group_layouts: Query<'w, 's, &'static crate::GuiGroupLayout>,
    list_settings: Query<'w, 's, &'static crate::GuiListSettings>,
    transitions: Query<'w, 's, &'static GuiTransitions>,
    tweens: Query<'w, 's, &'static crate::GuiTweens>,
    animations: Query<'w, 's, &'static crate::GuiAnimationState>,
    lists: Query<'w, 's, &'static GuiListState>,
    combos: Query<'w, 's, &'static crate::GuiComboBoxState>,
    sliders: Query<'w, 's, &'static crate::GuiSliderState>,
    progress: Query<'w, 's, &'static crate::GuiProgressState>,
    controllers: Query<'w, 's, &'static GuiControllers>,
    windows: Query<'w, 's, &'static GuiWindowState>,
    trees: Query<'w, 's, &'static crate::GuiTreeState>,
    tree_settings: Query<'w, 's, &'static crate::GuiTreeSettings>,
}

impl GuiQuery<'_, '_> {
    pub fn mask(&self, entity: Entity) -> Option<&crate::GuiMaskState> {
        self.masks.get(self.view(entity)?).ok()
    }
    pub fn view_size(&self, entity: Entity) -> Option<Vec2> {
        Some(self.view_sizes.get(self.view(entity)?).ok()?.0)
    }
    pub fn pixel_snapping(&self, entity: Entity) -> Option<bool> {
        Some(self.pixel_snapping.get(self.view(entity)?).ok()?.0)
    }
    pub fn margin(&self, entity: Entity) -> Option<&crate::GuiMargin> {
        self.margins.get(self.view(entity)?).ok()
    }
    pub fn size_constraints(&self, entity: Entity) -> Option<&crate::GuiSizeConstraints> {
        self.size_constraints.get(self.view(entity)?).ok()
    }
    pub fn clip_softness(&self, entity: Entity) -> Option<Vec2> {
        Some(self.clip_softness.get(self.view(entity)?).ok()?.0)
    }
    pub fn opaque(&self, entity: Entity) -> Option<bool> {
        Some(self.opaque.get(self.view(entity)?).ok()?.0)
    }
    pub fn image_flip(&self, entity: Entity) -> Option<crate::FlipType> {
        Some(self.image_flips.get(self.view(entity)?).ok()?.0)
    }
    pub fn blend_mode(&self, entity: Entity) -> Option<&crate::GuiBlendMode> {
        self.blend_modes.get(self.view(entity)?).ok()
    }
    pub fn color_filter(&self, entity: Entity) -> Option<&crate::GuiColorFilter> {
        self.color_filters.get(self.view(entity)?).ok()
    }
    pub fn graph(&self, entity: Entity) -> Option<&crate::GuiGraph> {
        self.graphs.get(self.view(entity)?).ok()
    }
    pub fn button_settings(&self, entity: Entity) -> Option<&crate::GuiButtonSettings> {
        self.button_settings.get(self.view(entity)?).ok()
    }
    pub fn root_mount(&self, owner: Entity) -> Option<&crate::GuiMountState> {
        self.mounts.get(owner).ok()
    }
    /// Resolve a root owner to its view; control entities resolve to themselves.
    pub fn view(&self, entity: Entity) -> Option<Entity> {
        if self.objects.contains(entity) {
            return Some(entity);
        }
        let view = self.roots.get(entity).ok()?.0;
        self.objects.contains(view).then_some(view)
    }
    /// Highest visible native window view in the published snapshot, even if a
    /// popup or tooltip is above it. GuiMut::top_window reads immediate state.
    pub fn top_window(&self) -> Option<Entity> {
        self.windows
            .iter()
            .find(|state| state.is_top_window())
            .map(|state| state.view())
    }

    pub fn window(&self, entity: Entity) -> Option<&GuiWindowState> {
        self.windows
            .get(entity)
            .ok()
            .or_else(|| self.windows.get(self.view(entity)?).ok())
    }

    pub fn get(&self, entity: Entity) -> Option<&GuiObjectInfo> {
        self.objects.get(self.view(entity)?).ok()
    }

    /// Native object name from the latest hierarchy snapshot.
    pub fn name(&self, entity: Entity) -> Option<&str> {
        Some(self.get(entity)?.name())
    }

    /// Logical geometry of a root owner or control view entity.
    pub fn transform(&self, entity: Entity) -> Option<&GuiTransform> {
        self.transforms.get(self.view(entity)?).ok()
    }

    pub fn space(&self, entity: Entity) -> Option<&GuiSpace> {
        self.spaces.get(self.view(entity)?).ok()
    }
    pub fn local_to_global(&self, entity: Entity, point: Vec2) -> Option<Vec2> {
        self.space(entity)?.local_to_global(point)
    }
    pub fn global_to_local(&self, entity: Entity, point: Vec2) -> Option<Vec2> {
        self.space(entity)?.global_to_local(point)
    }
    pub fn local_to_global_rect(
        &self,
        entity: Entity,
        rect: fairygui_core::Rect,
    ) -> Option<fairygui_core::Rect> {
        self.space(entity)?.local_to_global_rect(rect)
    }
    pub fn global_to_local_rect(
        &self,
        entity: Entity,
        rect: fairygui_core::Rect,
    ) -> Option<fairygui_core::Rect> {
        self.space(entity)?.global_to_local_rect(rect)
    }

    /// Native text of a root owner or control view, before presentation.
    pub fn text(&self, entity: Entity) -> Option<&str> {
        Some(self.texts.get(self.view(entity)?).ok()?.value())
    }

    pub fn sorting_order(&self, entity: Entity) -> Option<i32> {
        Some(self.sorting_orders.get(self.view(entity)?).ok()?.0)
    }

    pub fn render_order(&self, entity: Entity) -> Option<&GuiRenderOrder> {
        self.render_orders.get(self.view(entity)?).ok()
    }

    pub fn text_format(&self, entity: Entity) -> Option<&crate::GuiTextFormat> {
        self.text_formats.get(self.view(entity)?).ok()
    }
    pub fn text_variables(&self, entity: Entity) -> Option<&crate::GuiTextVars> {
        self.text_variables.get(self.view(entity)?).ok()
    }

    pub fn html_options(&self, entity: Entity) -> Option<&crate::GuiHtmlOptions> {
        self.html_options.get(self.view(entity)?).ok()
    }

    pub fn input_settings(&self, entity: Entity) -> Option<&crate::GuiTextInputSettings> {
        self.input_settings.get(self.view(entity)?).ok()
    }

    pub fn color(&self, entity: Entity) -> Option<Color> {
        Some(self.colors.get(self.view(entity)?).ok()?.0)
    }

    pub fn image_fill(&self, entity: Entity) -> Option<&crate::GuiImageFill> {
        self.image_fills.get(self.view(entity)?).ok()
    }

    pub fn loader_settings(&self, entity: Entity) -> Option<&crate::GuiLoaderSettings> {
        self.loader_settings.get(self.view(entity)?).ok()
    }

    /// Logical index among all siblings, independent of list paint order.
    pub fn child_index(&self, entity: Entity) -> Option<usize> {
        let view = self.view(entity)?;
        let parent = self.get(view)?.parent()?;
        self.get(parent)?
            .children()
            .iter()
            .position(|&child| child == view)
    }

    pub fn combo_box(&self, entity: Entity) -> Option<&crate::GuiComboBoxState> {
        self.combos.get(self.view(entity)?).ok()
    }
    pub fn slider(&self, entity: Entity) -> Option<&crate::GuiSliderState> {
        self.sliders.get(self.view(entity)?).ok()
    }
    pub fn progress(&self, entity: Entity) -> Option<&crate::GuiProgressState> {
        self.progress.get(self.view(entity)?).ok()
    }

    pub fn tooltips(&self, entity: Entity) -> Option<&str> {
        self.get(entity)?.tooltips()
    }

    pub fn data(&self, entity: Entity) -> Option<&str> {
        self.data.get(self.view(entity)?).ok()?.0.as_deref()
    }

    pub fn icon(&self, entity: Entity) -> Option<&str> {
        Some(self.icons.get(self.view(entity)?).ok()?.value())
    }

    pub fn loader(&self, entity: Entity) -> Option<&crate::GuiLoaderState> {
        self.loaders.get(self.view(entity)?).ok()
    }

    pub fn display(&self, entity: Entity) -> Option<&GuiDisplay> {
        self.displays.get(self.view(entity)?).ok()
    }

    pub fn scroll(&self, entity: Entity) -> Option<&GuiScrollState> {
        self.scrolls.get(self.view(entity)?).ok()
    }

    pub fn scroll_settings(&self, entity: Entity) -> Option<&crate::GuiScrollSettings> {
        self.scroll_settings.get(self.view(entity)?).ok()
    }

    pub fn list(&self, entity: Entity) -> Option<&GuiListState> {
        self.lists.get(self.view(entity)?).ok()
    }
    pub fn group_layout(&self, entity: Entity) -> Option<&crate::GuiGroupLayout> {
        self.group_layouts.get(self.view(entity)?).ok()
    }
    /// Projected group membership. Refreshed with the logical hierarchy during Sync.
    pub fn group(&self, entity: Entity) -> Option<Entity> {
        self.get(entity)?.group()
    }
    /// Direct members in FairyGUI sibling order, including hidden members.
    /// Nested groups are returned as members; their contents are not flattened.
    /// Missing and non-group entities return None; an empty group yields no members.
    pub fn group_members(&self, group: Entity) -> Option<impl Iterator<Item = Entity> + '_> {
        let group = self.view(group)?;
        let info = self.get(group)?;
        if info.kind() != ObjectType::Group {
            return None;
        }
        let siblings = info
            .parent()
            .and_then(|parent| self.get(parent))
            .map_or(&[][..], GuiObjectInfo::children);
        Some(siblings.iter().copied().filter(move |&entity| {
            self.objects
                .get(entity)
                .is_ok_and(|info| info.group() == Some(group))
        }))
    }
    pub fn list_layout(&self, entity: Entity) -> Option<&crate::GuiListLayout> {
        self.list_layouts.get(self.view(entity)?).ok()
    }
    pub fn list_settings(&self, entity: Entity) -> Option<&crate::GuiListSettings> {
        self.list_settings.get(self.view(entity)?).ok()
    }
    pub fn tree(&self, entity: Entity) -> Option<&crate::GuiTreeState> {
        self.trees.get(self.view(entity)?).ok()
    }
    pub fn tree_settings(&self, entity: Entity) -> Option<&crate::GuiTreeSettings> {
        self.tree_settings.get(self.view(entity)?).ok()
    }
    pub fn controllers(&self, entity: Entity) -> Option<&GuiControllers> {
        self.controllers.get(self.view(entity)?).ok()
    }
    pub fn controller(&self, entity: Entity, name: &str) -> Option<&GuiControllerState> {
        self.controllers(entity)?.get(name)
    }

    pub fn transitions(&self, entity: Entity) -> Option<&GuiTransitions> {
        self.transitions.get(self.view(entity)?).ok()
    }

    pub fn tweens(&self, entity: Entity) -> Option<&crate::GuiTweens> {
        self.tweens.get(self.view(entity)?).ok()
    }
    pub fn tween(
        &self,
        entity: Entity,
        property: crate::GuiTweenProperty,
    ) -> Option<&crate::GuiTweenState> {
        self.tweens(entity)?.get(property)
    }

    pub fn animation(&self, entity: Entity) -> Option<&crate::GuiAnimationState> {
        self.animations.get(self.view(entity)?).ok()
    }

    pub fn transition(&self, entity: Entity, name: &str) -> Option<&GuiTransitionState> {
        self.transitions(entity)?.get(name)
    }

    /// First direct child with the exact FairyGUI object name.
    pub fn child_by_name(&self, parent: Entity, name: &str) -> Option<Entity> {
        self.get(parent)?
            .children
            .iter()
            .copied()
            .find(|&child| self.objects.get(child).is_ok_and(|info| info.name == name))
    }

    /// Native inclusive-edge geometry test for a direct logical child. Owners
    /// resolve to views; missing/non-component/unrelated targets return None.
    /// Like hierarchy/geometry snapshots, refreshes before AfterLayout and at Sync end.
    pub fn is_child_in_view(&self, parent: Entity, child: Entity) -> Option<bool> {
        let parent = self.view(parent)?;
        let child = self.view(child)?;
        if self.get(child)?.parent() != Some(parent) {
            return None;
        }
        let info = self.get(parent)?;
        Some(info.children_in_view()?.contains(&child))
    }

    /// Find a descendant using FairyGUI's direct-children-before-subtrees order.
    /// The root itself is excluded, as in `ObjectStore::find_by_name`.
    pub fn find_by_name(&self, root: Entity, name: &str) -> Option<Entity> {
        if let Some(child) = self.child_by_name(root, name) {
            return Some(child);
        }
        for &child in &self.get(root)?.children {
            if let Some(found) = self.find_by_name(child, name) {
                return Some(found);
            }
        }
        None
    }

    /// Follow exact child names separated by `/`. An empty path returns the view.
    pub fn child_by_path(&self, root: Entity, path: &str) -> Option<Entity> {
        let mut entity = self.view(root)?;
        if !path.is_empty() {
            for name in path.split('/') {
                entity = self.child_by_name(entity, name)?;
            }
        }
        Some(entity)
    }
}

/// Refresh before publishing input events and after all model/view updates.
pub(crate) fn sync_gui_transitions(
    mut commands: Commands,
    runtime: NonSend<GuiRuntime>,
    objects: Query<(Entity, &GObjectRef, Option<&GuiTransitions>)>,
) {
    for (entity, reference, current) in &objects {
        if runtime.entity_of(reference.0) != Some(entity) {
            continue;
        }
        let transitions = runtime
            .store()
            .object(reference.0)
            .and_then(|object| object.control().component())
            .map_or(&[][..], |component| component.transitions.as_slice());
        if transitions.is_empty() {
            if current.is_some() {
                commands.entity(entity).remove::<GuiTransitions>();
            }
            continue;
        }
        if current.is_none_or(|current| {
            current.0.len() != transitions.len()
                || !current
                    .0
                    .iter()
                    .zip(transitions)
                    .all(|(state, transition)| state.matches(transition))
        }) {
            commands.entity(entity).insert(GuiTransitions(
                transitions
                    .iter()
                    .map(GuiTransitionState::from_transition)
                    .collect(),
            ));
        }
    }
}

pub(crate) fn sync_gui_scroll_state(
    mut commands: Commands,
    runtime: NonSend<GuiRuntime>,
    objects: Query<(Entity, &GObjectRef, Option<&GuiScrollState>)>,
) {
    for (entity, reference, current) in &objects {
        if runtime.entity_of(reference.0) != Some(entity) {
            continue;
        }
        let Some(pane) = runtime.store().scroll_pane(reference.0) else {
            if current.is_some() {
                commands.entity(entity).remove::<GuiScrollState>();
            }
            continue;
        };
        let point = |p: fairygui_core::geom::Point| Vec2::new(p.x, p.y);
        let size = |s: fairygui_core::geom::Size| Vec2::new(s.width, s.height);
        let part = |id: Option<fairygui_core::object::GObjectId>| {
            let id = id?;
            let object = runtime.store().object(id)?;
            Some(GuiPullPart {
                entity: runtime.entity_of(id)?,
                size: size(object.size()),
                source_size: size(object.source_size()),
            })
        };
        let next = GuiScrollState {
            position: point(pane.pos()),
            display_position: point(pane.display_pos()),
            view_size: size(pane.view_size()),
            content_size: size(pane.content_size()),
            max_position: point(pane.max_scroll_pos()),
            percentage: Vec2::new(pane.perc_x(), pane.perc_y()),
            display_percentage: Vec2::new(pane.display_perc_x(), pane.display_perc_y()),
            current_page: IVec2::new(pane.current_page_x(), pane.current_page_y()),
            animating: pane.is_animating(),
            dragging: pane.is_dragging(),
            header: part(runtime.store().scroll_header(reference.0)),
            footer: part(runtime.store().scroll_footer(reference.0)),
            refresh_vertical: pane.refresh_axis(),
            header_locked_size: pane.header_locked_size(),
            footer_locked_size: pane.footer_locked_size(),
        };
        if current != Some(&next) {
            commands.entity(entity).insert(next);
        }
    }
}

#[allow(clippy::type_complexity)]
pub(crate) fn sync_gui_objects(
    mut commands: Commands,
    runtime: NonSend<GuiRuntime>,
    mut objects: Query<(
        Entity,
        &GObjectRef,
        Option<&mut GuiObjectInfo>,
        Option<&GuiSpace>,
        Option<&Name>,
    )>,
    roots: Query<(Entity, &GuiViewState, Option<&GuiReady>)>,
) {
    for (entity, reference, current, space, debug_name) in &mut objects {
        if runtime.entity_of(reference.0) != Some(entity) {
            continue;
        }
        let Some(object) = runtime.store().object(reference.0) else {
            continue;
        };
        let name = if object.name().is_empty() {
            object.kind().as_str()
        } else {
            object.name()
        };
        if debug_name.is_none_or(|current| current.as_str() != name) {
            commands.entity(entity).insert(Name::new(name.to_owned()));
        }
        if let Some(next) = runtime
            .store()
            .coordinate_transform(reference.0)
            .map(GuiSpace)
            && space != Some(&next)
        {
            commands.entity(entity).insert(next);
        }
        let parent = object.parent().and_then(|id| runtime.entity_of(id));
        let group = object.group().and_then(|id| runtime.entity_of(id));
        let children = object
            .children()
            .iter()
            .filter_map(|&id| runtime.entity_of(id));
        let children_in_view = object.control().component().map(|_| {
            object
                .children()
                .iter()
                .copied()
                .filter(|&child| runtime.store().is_child_in_view(reference.0, child) == Some(true))
                .filter_map(|child| runtime.entity_of(child))
                .collect::<Vec<_>>()
        });
        if let Some(mut current) = current {
            if current.package_id.as_deref() != object.source_package_id() {
                current.package_id = object.source_package_id().map(str::to_owned);
            }
            if current.package_item_id.as_deref() != object.package_item_id() {
                current.package_item_id = object.package_item_id().map(str::to_owned);
            }
            if current.tooltips.as_deref() != object.tooltips() {
                current.tooltips = object.tooltips().map(str::to_owned);
            }
            if current.name != object.name() {
                current.name = object.name().to_owned();
            }
            if current.kind != object.kind() {
                current.kind = object.kind();
            }
            if current.parent != parent {
                current.parent = parent;
            }
            if current.group != group {
                current.group = group;
            }
            if current.children_in_view != children_in_view {
                current.children_in_view = children_in_view;
            }
            if !current.children.iter().copied().eq(children.clone()) {
                current.children = children.collect();
            }
        } else {
            commands.entity(entity).insert(GuiObjectInfo {
                name: object.name().to_owned(),
                package_id: object.source_package_id().map(str::to_owned),
                package_item_id: object.package_item_id().map(str::to_owned),
                tooltips: object.tooltips().map(str::to_owned),
                kind: object.kind(),
                parent,
                group,
                children: children.collect(),
                children_in_view,
            });
        }
    }

    for (owner, instance, current) in &roots {
        match runtime.entity_of(instance.object) {
            Some(view) if current.map(|current| current.0) != Some(view) => {
                commands.entity(owner).insert(GuiReady(view));
            }
            None if current.is_some() => {
                commands.entity(owner).remove::<GuiReady>();
            }
            _ => {}
        }
    }
}

impl crate::properties::Property for GuiControllers {
    fn read(runtime: &GuiRuntime, object: fairygui_core::object::GObjectId) -> Option<Self> {
        let source = runtime
            .store()
            .object(object)
            .and_then(|object| object.control().component())
            .map_or(&[][..], |component| component.controllers.as_slice());
        if source.is_empty() {
            return None;
        }
        Some(Self(
            source
                .iter()
                .map(|controller| GuiControllerState {
                    name: controller.name.clone(),
                    page_ids: controller.page_ids.clone(),
                    page_names: controller.page_names.clone(),
                    selected_index: controller.selected_index,
                    previous_index: controller.previous_index,
                })
                .collect(),
        ))
    }

    fn apply(
        &self,
        previous: &Self,
        native: &Self,
        runtime: &mut GuiRuntime,
        object: fairygui_core::object::GObjectId,
    ) {
        for state in &self.0 {
            let Some(current) = native.get(&state.name) else {
                continue;
            };
            if state.selected_index != current.selected_index
                && previous
                    .get(&state.name)
                    .is_none_or(|p| state.selected_index != p.selected_index)
            {
                runtime.store_mut().set_controller_page_index(
                    object,
                    &state.name,
                    state.selected_index,
                );
            }
        }
    }
}

impl Default for GuiDisplay {
    fn default() -> Self {
        Self {
            visible: true,
            display_visible: true,
            on_stage: false,
            alpha: 1.,
            effective_alpha: 1.,
            grayed: false,
            touchable: true,
        }
    }
}
impl Default for GuiTransform {
    fn default() -> Self {
        Self {
            position: Vec2::ZERO,
            size: Vec2::ZERO,
            scale: Vec2::ONE,
            skew: Vec2::ZERO,
            pivot: Vec2::ZERO,
            pivot_as_anchor: false,
            rotation: 0.,
        }
    }
}

impl GuiDisplay {
    pub fn hidden() -> Self {
        Self {
            visible: false,
            ..Default::default()
        }
    }
    pub fn with_alpha(mut self, alpha: f32) -> Self {
        self.alpha = alpha;
        self
    }
}

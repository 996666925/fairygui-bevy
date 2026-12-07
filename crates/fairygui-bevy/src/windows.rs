//! Entity-owned native windows and writable lifecycle configuration.
use super::*;
use crate::GuiInputSettings;
use bevy::window::PrimaryWindow;

#[cfg(test)]
#[path = "ecs_window_tests.rs"]
mod tests;

/// Native window created from a package or as an empty component. Removing the
/// component or despawning its owner disposes its current subtree. Hiding retains
/// it for reuse. Native close-button input updates visible=false here.
#[derive(Component, Debug, Clone, PartialEq)]
#[component(on_remove = invalidate_window_owner)]
pub struct FairyGuiWindow {
    /// None creates an empty native window; Some uses the named package template.
    pub asset: Option<Handle<FuiAsset>>,
    pub item_name: String,
    pub visible: bool,
    pub modal: bool,
    pub draggable: bool,
    /// None captures GuiConfig.window when the native window is created.
    /// Some overrides that default; resetting to None restores the captured
    /// value, without rebuilding or sampling later global configuration.
    pub bring_to_front_on_click: Option<bool>,
    pub center_on_create: bool,
    /// Initial/requested geometry. Reapplied only when the field changes.
    /// An explicit position takes precedence over center_on_create.
    pub position: Option<Vec2>,
    pub size: Option<Vec2>,
    /// Local template name or registered ui:// URL, created lazily on first wait.
    /// None inherits GuiConfig.window_modal_wait; Some overrides that default.
    pub modal_wait: Option<String>,
    /// Some(token) displays the retained modal wait pane; None closes it.
    /// Applied when assets are ready. Native hide resets this value to None.
    pub modal_wait_request: Option<u32>,
}
impl FairyGuiWindow {
    pub fn new(asset: Handle<FuiAsset>, item_name: impl Into<String>) -> Self {
        Self {
            asset: Some(asset),
            item_name: item_name.into(),
            visible: true,
            modal: false,
            draggable: true,
            bring_to_front_on_click: None,
            center_on_create: true,
            position: None,
            size: None,
            modal_wait: None,
            modal_wait_request: None,
        }
    }
    /// Create a native window without loading a package. Add children with
    /// GuiView::with_parent or install a ready pane with GuiMut.
    pub fn empty() -> Self {
        Self {
            asset: None,
            ..Self::new(Handle::default(), "")
        }
    }
    pub fn with_position(mut self, position: Vec2) -> Self {
        self.position = Some(position);
        self
    }
    pub fn with_size(mut self, size: Vec2) -> Self {
        self.size = Some(size);
        self
    }
    fn same_template(&self, other: &Self) -> bool {
        self.asset == other.asset && (self.asset.is_none() || self.item_name == other.item_name)
    }
    /// Close only a matching request (zero closes any request). This protects a
    /// newer wait from an older asynchronous job completing later.
    pub fn close_modal_wait(&mut self, request: u32) -> bool {
        if self.modal_wait_request.is_some()
            && (request == 0 || self.modal_wait_request == Some(request))
        {
            self.modal_wait_request = None;
            true
        } else {
            false
        }
    }
}

impl Default for FairyGuiWindow {
    fn default() -> Self {
        Self::empty()
    }
}

/// The retained native backdrop beneath modal windows. Query GuiGraph with
/// this marker to edit its fill color without replacing the layer or windows.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuiModalLayer;

/// Snapshot on the owner and window view, refreshed before Publish and at Sync end.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct GuiWindowState {
    view: Entity,
    showing: bool,
    top: bool,
    top_window: bool,
    modal: bool,
    draggable: bool,
    bring_to_front_on_click: bool,
    dragging: bool,
    frame: Option<Entity>,
    content: Option<Entity>,
    content_area: Option<Entity>,
    drag_area: Option<Entity>,
    close_button: Option<Entity>,
    modal_waiting: bool,
    modal_wait_request: u32,
    modal_wait_pane: Option<Entity>,
    modal_wait_error: Option<String>,
}
impl GuiWindowState {
    pub fn view(&self) -> Entity {
        self.view
    }
    pub fn is_showing(&self) -> bool {
        self.showing
    }
    /// Last logical child, including menus and dropdowns above windows.
    pub fn is_top(&self) -> bool {
        self.top
    }
    /// Highest visible native window, even when a popup or tooltip is above it.
    pub fn is_top_window(&self) -> bool {
        self.top_window
    }
    pub fn is_modal(&self) -> bool {
        self.modal
    }
    pub fn is_draggable(&self) -> bool {
        self.draggable
    }
    pub fn bring_to_front_on_click(&self) -> bool {
        self.bring_to_front_on_click
    }
    pub fn is_dragging(&self) -> bool {
        self.dragging
    }
    pub fn frame(&self) -> Option<Entity> {
        self.frame
    }
    pub fn content(&self) -> Option<Entity> {
        self.content
    }
    pub fn content_area(&self) -> Option<Entity> {
        self.content_area
    }
    pub fn drag_area(&self) -> Option<Entity> {
        self.drag_area
    }
    pub fn close_button(&self) -> Option<Entity> {
        self.close_button
    }
    pub fn is_modal_waiting(&self) -> bool {
        self.modal_waiting
    }
    pub fn modal_wait_request(&self) -> u32 {
        self.modal_wait_request
    }
    pub fn modal_wait_pane(&self) -> Option<Entity> {
        self.modal_wait_pane
    }
    pub fn modal_wait_error(&self) -> Option<&str> {
        self.modal_wait_error.as_deref()
    }
}
#[derive(Debug)]
pub(super) struct Binding {
    source_removed: bool,
    source: FairyGuiWindow,
    object: Option<GObjectId>,
    pub(super) failed: bool,
    bring_to_front_default: bool,
    wait_pane: Option<GObjectId>,
    wait_error: Option<String>,
}

fn invalidate_window_owner(
    mut world: bevy::ecs::world::DeferredWorld,
    context: bevy::ecs::lifecycle::HookContext,
) {
    if let Some(mut runtime) = world.get_non_send_mut::<GuiRuntime>()
        && let Some(binding) = runtime.ecs_windows.get_mut(&context.entity)
    {
        binding.source_removed = true;
    }
}

impl GuiRuntime {
    /// Highest attached native window in current logical child order. Popups,
    /// backdrops and tooltips are skipped, matching GRoot.getTopWindow.
    pub fn top_window(&self) -> Option<&fairygui_core::window::Window> {
        self.store
            .object(self.root_container()?)?
            .children()
            .iter()
            .rev()
            .find_map(|&object| self.window_index(object).map(|index| &self.windows[index]))
    }

    /// Hide all currently attached windows, retaining their objects and views.
    /// Returns the number hidden; popups and pending windows are unaffected.
    pub fn hide_all_windows(&mut self) -> usize {
        self.hide_windows(false)
    }

    /// Hide attached nonmodal windows, retaining modal windows and other layers.
    pub fn hide_non_modal_windows(&mut self) -> usize {
        self.hide_windows(true)
    }

    fn hide_windows(&mut self, keep_modals: bool) -> usize {
        let indices: Vec<_> = self
            .root_container()
            .and_then(|root| self.store.object(root))
            .into_iter()
            .flat_map(|root| root.children())
            .filter_map(|&object| self.window_index(object))
            .filter(|&index| {
                self.windows[index].is_showing()
                    && (!keep_modals || !self.windows[index].is_modal())
            })
            .collect();
        indices
            .into_iter()
            .filter(|&index| self.hide_window(index))
            .count()
    }

    pub(crate) fn ecs_window_pending(&self, owner: Entity) -> bool {
        self.ecs_windows
            .get(&owner)
            .is_some_and(|binding| binding.object.is_none() && !binding.failed)
    }
    pub(crate) fn ecs_window_object(&self, owner: Entity) -> Option<GObjectId> {
        self.ecs_windows
            .get(&owner)?
            .object
            .filter(|&id| self.store.contains(id))
    }
    pub(crate) fn ecs_window_source_matches(&self, owner: Entity, source: &FairyGuiWindow) -> bool {
        self.ecs_windows
            .get(&owner)
            .is_some_and(|binding| !binding.source_removed && binding.source.same_template(source))
    }
    pub(crate) fn window_index(&self, object: GObjectId) -> Option<usize> {
        self.windows
            .iter()
            .position(|window| window.owner() == object)
    }
    fn dispose_ecs_window(&mut self, commands: &mut Commands, object: GObjectId) {
        if let Some(index) = self.window_index(object) {
            self.close_window(commands, index);
        }
    }

    fn clear_ecs_wait(&mut self, owner: Entity) {
        let (object, pane) = {
            let Some(binding) = self.ecs_windows.get_mut(&owner) else {
                return;
            };
            binding.wait_error = None;
            (binding.object, binding.wait_pane.take())
        };
        if let Some(index) = object.and_then(|object| self.window_index(object)) {
            self.windows[index].clear_modal_wait_pane(&mut self.store);
        }
        if let Some(pane) = pane {
            self.store.remove(pane);
        }
    }

    fn resolve_window_wait_template(
        &self,
        object: GObjectId,
        reference: &str,
    ) -> Option<templates::ResolvedTemplate> {
        let package = if reference.starts_with("ui://") {
            self.registry
                .resolve_url(reference)
                .map(|(package, _)| package.clone())
        } else {
            let content = self
                .window_index(object)
                .and_then(|index| self.windows[index].content());
            [Some(object), content]
                .into_iter()
                .flatten()
                .find_map(|object| {
                    self.store
                        .object(object)
                        .and_then(|object| object.source_package_id())
                        .and_then(|id| self.registry.get_by_id(id))
                        .cloned()
                })
        }?;
        self.resolve_template(&package, reference)
    }

    fn show_ecs_wait(&mut self, index: usize, request: u32, default: Option<&str>) {
        let object = self.windows[index].owner();
        let owner = self
            .ecs_windows
            .iter()
            .find_map(|(&owner, binding)| (binding.object == Some(object)).then_some(owner));
        if let Some(owner) = owner {
            let reference = self.ecs_windows[&owner]
                .source
                .modal_wait
                .clone()
                .or_else(|| default.map(str::to_owned));
            self.ecs_windows.get_mut(&owner).unwrap().wait_error = None;
            if let Some(reference) = reference {
                let existing = self.ecs_windows[&owner]
                    .wait_pane
                    .filter(|&pane| self.store.contains(pane));
                let pane = existing.or_else(|| {
                    let template = self.resolve_window_wait_template(object, &reference)?;
                    let pane = self.create_template(&template)?;
                    self.ecs_windows.get_mut(&owner).unwrap().wait_pane = Some(pane);
                    Some(pane)
                });
                self.ecs_windows.get_mut(&owner).unwrap().wait_error =
                    pane.is_none().then_some(reference);
                if let Some(pane) = pane {
                    self.windows[index].set_modal_wait_pane(pane);
                }
            }
        }
        self.show_window_modal_wait(index, request);
    }
}
pub(crate) fn viewport(
    runtime: &mut GuiRuntime,
    windows: &Query<(Entity, &Window, Has<PrimaryWindow>)>,
    settings: &GuiInputSettings,
) {
    if runtime.stage_entity.is_some() {
        return;
    }
    if let Some((_, window, _)) = windows
        .iter()
        .find(|(entity, _, primary)| settings.window.map_or(*primary, |chosen| chosen == *entity))
    {
        let size = fairygui_core::Size::new(window.width(), window.height());
        runtime.viewport_size = Some(size);
        runtime.ensure_root(size);
        runtime.set_root_size(size);
    } else if runtime.root_container().is_none() {
        runtime.ensure_root(fairygui_core::Size::new(1280., 720.));
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn sync_ecs_windows(
    mut commands: Commands,
    sources: Query<(Entity, Ref<FairyGuiWindow>)>,
    existing: Query<()>,
    mut removed: RemovedComponents<FairyGuiWindow>,
    assets: Res<Assets<FuiAsset>>,
    windows: Query<(Entity, &Window, Has<PrimaryWindow>)>,
    settings: Res<GuiInputSettings>,
    config: Res<GuiConfig>,
    mut runtime: NonSendMut<GuiRuntime>,
) {
    if !sources.is_empty() {
        viewport(&mut runtime, &windows, &settings);
    }
    for entity in removed.read() {
        if let Some(binding) = runtime.ecs_windows.remove(&entity)
            && let Some(object) = binding.object
        {
            runtime.dispose_ecs_window(&mut commands, object);
        }
        if existing.contains(entity) {
            commands
                .entity(entity)
                .remove::<(GuiWindowState, GuiReady)>();
        }
    }
    for (entity, source) in &sources {
        let source_changed = source.is_changed();
        if runtime
            .ecs_windows
            .get(&entity)
            .is_some_and(|binding| binding.source.modal_wait != source.modal_wait)
        {
            runtime.clear_ecs_wait(entity);
        }
        let mut binding = runtime.ecs_windows.remove(&entity).unwrap_or(Binding {
            source_removed: false,
            source: (*source).clone(),
            object: None,
            failed: false,
            bring_to_front_default: true,
            wait_pane: None,
            wait_error: None,
        });
        let mut apply_wait = binding.source.modal_wait_request != source.modal_wait_request
            || binding.source.modal_wait != source.modal_wait
            || (source_changed && binding.wait_error.is_some() && binding.source == *source)
            || (config.is_changed() && source.modal_wait.is_none() && binding.wait_pane.is_none())
            || binding
                .object
                .zip(binding.wait_error.as_deref())
                .is_some_and(|(object, reference)| {
                    source.modal_wait_request.is_some()
                        && runtime
                            .resolve_window_wait_template(object, reference)
                            .is_some()
                });
        if !binding.source.same_template(&source) {
            if let Some(object) = binding.object.take() {
                runtime.dispose_ecs_window(&mut commands, object);
            }
            binding.failed = false;
            binding.wait_pane = None;
            binding.wait_error = None;
            commands
                .entity(entity)
                .remove::<(GuiWindowState, GuiReady)>();
        }
        if binding
            .object
            .is_some_and(|object| !runtime.store.contains(object))
        {
            if let Some(pane) = binding.wait_pane.take() {
                runtime.store.remove(pane);
            }
            binding.object = None;
            binding.failed = true;
            commands
                .entity(entity)
                .remove::<(GuiWindowState, GuiReady)>();
        }
        if let Some(object) = binding.object {
            if let Some(index) = runtime.window_index(object) {
                apply_root_geometry(
                    &mut runtime,
                    object,
                    (binding.source.position != source.position)
                        .then_some(source.position)
                        .flatten(),
                    (binding.source.size != source.size)
                        .then_some(source.size)
                        .flatten(),
                );
                if binding.source.visible != source.visible {
                    if source.visible {
                        runtime.show_existing_window(index);
                    } else {
                        runtime.hide_window(index);
                    }
                }
                if binding.source.modal != source.modal {
                    let runtime = &mut *runtime;
                    if let Some(root) = runtime.root.as_mut() {
                        runtime.windows[index].set_modal(&mut runtime.store, root, source.modal);
                    }
                }
                runtime.windows[index].set_draggable(source.draggable);
                if binding.source.bring_to_front_on_click != source.bring_to_front_on_click {
                    runtime.windows[index].set_bring_to_front_on_click(
                        source
                            .bring_to_front_on_click
                            .unwrap_or(binding.bring_to_front_default),
                    );
                }
            }
        } else if !binding.failed
            && (source.asset.is_none()
                || source
                    .asset
                    .as_ref()
                    .is_some_and(|handle| assets.contains(handle)))
        {
            viewport(&mut runtime, &windows, &settings);
            let object = if let Some(handle) = source.asset.as_ref() {
                let asset = assets.get(handle).unwrap();
                runtime.register_package(handle.clone(), &asset.package);
                runtime.create_window_object(&asset.package, &source.item_name)
            } else {
                Some(
                    runtime
                        .store
                        .create(fairygui_core::package::ObjectType::Component),
                )
            };
            let index = object.and_then(|object| {
                apply_root_geometry(&mut runtime, object, source.position, source.size);
                let center = source.center_on_create
                    && source.position.is_none_or(|position| !position.is_finite());
                runtime.finish_window(object, source.modal, source.visible, center)
            });
            if let Some(index) = index {
                runtime.windows[index].set_draggable(source.draggable);
                binding.bring_to_front_default = runtime.windows[index].bring_to_front_on_click();
                runtime.windows[index].set_bring_to_front_on_click(
                    source
                        .bring_to_front_on_click
                        .unwrap_or(binding.bring_to_front_default),
                );
                binding.object = Some(runtime.windows[index].owner());
                apply_wait = true;
            } else {
                binding.failed = true;
                tracing::warn!(?entity, item = %source.item_name, "ECS FairyGUI window could not be created");
            }
        }
        binding.source = (*source).clone();
        let object = binding.object;
        runtime.ecs_windows.insert(entity, binding);
        if apply_wait && let Some(index) = object.and_then(|object| runtime.window_index(object)) {
            if let Some(request) = source.modal_wait_request {
                runtime.show_ecs_wait(index, request, config.window_modal_wait.as_deref());
            } else {
                runtime.close_window_modal_wait(index, 0);
            }
        }
    }
}

pub(crate) fn sync_window_state(
    mut commands: Commands,
    mut runtime: NonSendMut<GuiRuntime>,
    mut sources: Query<(
        Entity,
        &mut FairyGuiWindow,
        Option<&GuiWindowState>,
        Option<&GuiReady>,
    )>,
    states: Query<&GuiWindowState, Without<FairyGuiWindow>>,
) {
    let top_window = runtime.top_window().map(|window| window.owner());
    for (entity, mut source, current, root_view) in &mut sources {
        let Some(object) = runtime.ecs_window_object(entity) else {
            continue;
        };
        let Some(index) = runtime.window_index(object) else {
            continue;
        };
        let Some(view) = runtime.entity_of(object) else {
            continue;
        };
        let window = &runtime.windows[index];
        let state = GuiWindowState {
            view,
            showing: window.is_showing(),
            top: window.is_top(runtime.store()),
            top_window: top_window == Some(object),
            modal: window.is_modal(),
            draggable: window.is_draggable(),
            bring_to_front_on_click: window.bring_to_front_on_click(),
            dragging: window.is_dragging(),
            frame: window.frame().and_then(|id| runtime.entity_of(id)),
            content: window.content().and_then(|id| runtime.entity_of(id)),
            content_area: window.content_area().and_then(|id| runtime.entity_of(id)),
            drag_area: window.drag_area().and_then(|id| runtime.entity_of(id)),
            close_button: window.close_button().and_then(|id| runtime.entity_of(id)),
            modal_waiting: window.is_modal_waiting(),
            modal_wait_request: window.modal_wait_request(),
            modal_wait_pane: window
                .modal_wait_pane()
                .and_then(|id| runtime.entity_of(id)),
            modal_wait_error: runtime.ecs_windows[&entity].wait_error.clone(),
        };
        if current != Some(&state) {
            commands.entity(entity).insert(state.clone());
        }
        if states.get(view).ok() != Some(&state) {
            commands.entity(view).insert(state.clone());
        }
        if root_view.map(|root| root.0) != Some(view) {
            commands.entity(entity).insert(GuiReady(view));
        }
        let binding = runtime.ecs_windows.get_mut(&entity).unwrap();
        // Do not overwrite a new application visibility request before reconciliation.
        if source.visible == binding.source.visible && source.visible != state.showing {
            source.visible = state.showing;
            binding.source.visible = state.showing;
        }
        let request = state.modal_waiting.then_some(state.modal_wait_request);
        if source.modal_wait_request == binding.source.modal_wait_request
            && source.modal_wait_request != request
        {
            source.modal_wait_request = request;
            binding.source.modal_wait_request = request;
        }
    }
}

/// Run when MouseDown reaches the window itself, so descendant propagation
/// stops and native slider/scrollbar press boundaries also stop auto-raising.
pub(crate) fn raise_on_mouse_down(
    event: On<crate::GuiMouseDown>,
    mut runtime: NonSendMut<GuiRuntime>,
) {
    let object = event.event.current_target;
    if runtime.entity_of(object) != Some(event.entity) {
        return;
    }
    if let Some(index) = runtime.window_index(object)
        && runtime
            .window(index)
            .is_some_and(|window| window.bring_to_front_on_click())
    {
        runtime.bring_window_to_front(index);
    }
}

/// Closing is a listener on the configured button, so a descendant can stop
/// the click before it reaches that button. The button may belong to another
/// subtree and may be shared by several windows. Like native Window.hide(),
/// this retains the window and its contents for reuse.
pub(crate) fn close_on_click(event: On<crate::GuiClick>, mut runtime: NonSendMut<GuiRuntime>) {
    let button = event.event.current_target;
    if runtime.entity_of(button) != Some(event.entity) {
        return;
    }
    for index in 0..runtime.windows.len() {
        if runtime.windows[index].close_button() == Some(button) {
            runtime.hide_window(index);
        }
    }
}

/// Synchronize after model edits and before pending views are materialized, so
/// a newly shown modal window and its backdrop appear in the same frame.
pub(crate) fn sync_modal_layer(mut runtime: NonSendMut<GuiRuntime>) {
    let runtime = &mut *runtime;
    if let Some(root) = runtime.root.as_mut() {
        root.sync_modal_layer(&mut runtime.store);
        if let Some(layer) = root.modal_layer()
            && runtime.store.contains(layer)
            && !runtime.entities.contains_key(&layer)
        {
            runtime.queue_spawn(layer);
        }
    }
}

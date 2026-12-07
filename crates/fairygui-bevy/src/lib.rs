//! FairyGUI 运行时的 Bevy 集成层。
//!
//! 面向应用的界面生命周期、事件响应与控件修改都通过 Bevy ECS 完成：用
//! [`FairyGuiRoot`] 拥有界面，用 [`GuiQuery`] 查找控件实体，用 [`GuiClick`] 等具体事件的
//! observer 响应交互，直接修改可变属性组件（如 [`GuiText`]、[`GuiTextFormat`]）；
//! 播放、滚动等使用 [`GuiMut`]。
//!
//! [`fairygui_core`] 在内部执行 FairyGUI 包语义，运行时把结果同步到对应的 ECS
//! 实体与 Bevy UI 组件。应用代码通常不需要直接访问 [`GuiRuntime`] 或
//! `ObjectStore`；它们保留给尚未封装为 ECS 操作的高级能力。
//!
//! # 分层约定
//!
//! 核心层不依赖 Bevy。渲染表示由 [`backend`]、[`text`] 与 [`movie`] 负责，
//! [`runtime`] 管理模型与实体之间的同步，[`input`] 管理指针路由与捕获。
//! 应用 observer 与消息处理系统放入 [`GuiSystems::Respond`]，修改的组件会在本帧
//! [`GuiSystems::Sync`] 应用并同步到 Bevy UI 组件。
//!
//! # 渲染方案
//!
//! 每个对象对应一个绝对定位的 [`bevy::ui::Node`]，按需附加图片、文本与二维变换。
//! 图集切片不生成子纹理，直接用节点的子区域引用截取。
//!
//! # 用法
//!
//! ```no_run
//! use bevy::prelude::*;
//! use fairygui_bevy::FairyGuiPlugin;
//!
//! App::new()
//!     .add_plugins((DefaultPlugins, FairyGuiPlugin))
//!     .run();
//! ```
//!
//! 创建界面的方式是先加载 `.fui` 资产，再把它交给运行期：
//!
//! ```no_run
//! # use bevy::prelude::*;
//! # use fairygui_bevy::FairyGuiRoot;
//! fn spawn_ui(mut commands: Commands, asset_server: Res<AssetServer>) {
//!     commands.spawn(FairyGuiRoot::new(
//!         asset_server.load("ui/MainMenu.fui"),
//!         "Main",
//!     ));
//! }
//! ```
//!
//! The plugin waits for the asset, creates the root once and removes it when
//! the component is removed. `GuiRootInstance` exposes a stable entity-owned
//! root reference when advanced package operations need it.

pub mod animation;
pub mod asset;
pub mod atlas;
pub mod binding;
pub use animation::{GuiAnimationPlaySettings, GuiAnimationState};
mod animation_sync;
pub use animation_sync::GuiAnimations;
pub use binding::{
    GuiBinding, GuiBindingError, GuiController, GuiHandle, GuiPage, GuiTransition,
    GuiTransitionLabel, GuiType,
};
pub mod backend;
pub mod combo;
pub use combo::GuiComboBoxState;
mod data_property;
pub use data_property::GuiData;
mod name_property;
pub use name_property::GuiName;
mod component_properties;
mod compositor;
pub use component_properties::{GuiClipSoftness, GuiOpaque};
pub mod ecs;
mod effect_properties;
pub use effect_properties::{GuiBlendMode, GuiColorFilter};
pub mod extension;
mod graph;
mod graph_properties;
pub use graph_properties::GuiGraph;
mod image_fill;
pub mod input;
mod input_properties;
pub use input_properties::GuiTextInputSettings;
mod button_properties;
pub use button_properties::GuiButtonSettings;
mod button_popup;
pub use button_popup::GuiButtonPopup;
mod mask;
pub use mask::{GuiMask, GuiMaskState};
#[cfg(test)]
mod entity_scroll_tests;
pub mod list;
mod list_properties;
pub use list_properties::GuiListLayout;
mod group_properties;
pub use fairygui_core::object::{GroupLayoutSettings, GroupLayoutType, RelationType};
pub use group_properties::GuiGroupLayout;
mod list_settings;
pub use list_settings::GuiListSettings;
mod list_selection;
pub mod movie;
mod pixel_snapping;
pub mod popup;
pub mod progress;
mod properties;
mod size_properties;
pub use pixel_snapping::GuiPixelSnapping;
pub use size_properties::GuiSizeConstraints;
mod view_size;
pub use view_size::GuiViewSize;
mod margin_property;
pub use margin_property::GuiMargin;
mod native_clipping;
mod scroll_properties;
mod skew_projection;
pub use scroll_properties::GuiScrollSettings;
mod visual_properties;
pub use visual_properties::{GuiColor, GuiImageFill, GuiImageFlip, GuiLoaderSettings};
#[cfg(test)]
mod ecs_package_variables_tests;
#[cfg(test)]
mod ecs_pull_tests;
#[cfg(test)]
mod ecs_translation_tests;
#[cfg(test)]
mod group_edit_tests;
#[cfg(test)]
mod relation_edit_tests;
pub use progress::{GuiProgressState, GuiProgressTweenComplete};
pub mod runtime;
pub use events::*;
pub use runtime::events;
pub use runtime::root_mount::GuiRootMountState;
pub use runtime::{GuiMut, GuiObjectMut, GuiWorldExt};
pub mod slider;
pub use slider::GuiSliderState;
pub mod text;
mod tooltips;
pub use tooltips::GuiTooltips;
mod text_format;
pub use text_format::GuiTextFormat;
mod text_variables;
pub use text_variables::GuiTextVars;
mod html_options;
pub use html_options::GuiHtmlOptions;
mod text_decorations;
mod text_stroke;
pub mod tree;
mod tree_settings;
pub use tree_settings::GuiTreeSettings;
mod typed_transition;
pub use typed_transition::GuiTypedTransitionMut;
mod transition_edit;
pub use transition_edit::{
    GuiTransitionMut, TransitionEditError, TransitionEditValue, TransitionListenerId,
    TransitionPlayOptions,
};
pub mod tween;
pub use tween::{
    GuiTweenComplete, GuiTweenMut, GuiTweenOptions, GuiTweenProperty, GuiTweenState,
    GuiTweenTarget, GuiTweens,
};

pub use asset::{FuiAsset, FuiAssetLoader, FuiLoadError};
pub use ecs::{
    GuiControllerState, GuiControllers, GuiDisplay, GuiIcon, GuiObjectInfo, GuiPullPart, GuiQuery,
    GuiRenderOrder, GuiRootView, GuiScrollState, GuiSortingOrder, GuiSpace, GuiText, GuiTransform,
    GuiTransitionState, GuiTransitions,
};
pub use extension::{FairyGuiAppExt, GuiExtension, GuiExtensionError, GuiExtensionState};
pub use fairygui_bevy_macros::GuiExtension;
pub use input::{
    GuiInput, GuiInputSettings, GuiInputState, GuiObjectDrag, GuiPointerCapture, GuiPointerId,
    GuiTextSelection,
};
pub use list::{
    GuiListContent, GuiListContentError, GuiListContentState, GuiListItem, GuiListRow,
    GuiListState, GuiVirtualList, GuiVirtualListState,
};
pub use popup::{GuiPopup, GuiPopupDirection, GuiPopupMenu, GuiPopupState};
pub use runtime::ecs_drag_drop::{GuiDrag, GuiDragSource, GuiDragState, GuiDrop, GuiDropTarget};
pub use runtime::global_wait::{GuiGlobalWaitError, GuiGlobalWaitSettings, GuiGlobalWaitState};
pub use runtime::object_drag::{GuiDragBounds, GuiDraggable, GuiObjectDragState};
pub use runtime::tooltip::{GuiTooltip, GuiTooltipError, GuiTooltipSettings, GuiTooltipState};
pub use runtime::windows::{FairyGuiWindow, GuiModalLayer, GuiWindowState};
pub use runtime::{
    FairyGuiRoot, GObjectRef, GuiAnimationComplete, GuiButtonSelected, GuiConfig, GuiEvent,
    GuiFont, GuiLink, GuiListItemClick, GuiListSelection, GuiLoaderFailure, GuiLoaderState,
    GuiMenuAction, GuiProgressValue, GuiRootBuildProgress, GuiRootInstance, GuiRuntime,
    GuiSliderValue, GuiTextInput, GuiTransitionCallback, GuiTransitionComplete, GuiTransitionHook,
    PopupMenuTemplates,
};
pub use tree::{
    GuiTreeContent, GuiTreeContentError, GuiTreeContentState, GuiTreeItem, GuiTreeNode,
    GuiTreeNodeState, GuiTreeState,
};

pub use fairygui_core as core;
pub use fairygui_core::package::ObjectType;
pub use fairygui_core::translation::TranslationTable;
pub use fairygui_core::widget::{
    ButtonDefaults, ButtonMode, ChildrenRenderOrder, FillMethod, FlipType, GraphType,
    ListLayoutType, ListNavigationDirection, ListSelectionMode,
};
pub use fairygui_core::{
    color_matrix::ColorFilterParams,
    object::{BlendMode, ListInteractionSettings, ListLayoutSettings, TreeSettings},
};

use bevy::prelude::*;

/// Ordered frame phases. Put application UI handlers in `Respond` so mutations
/// are mirrored into Bevy entities in the same frame.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GuiSystems {
    Input,
    Publish,
    Respond,
    Advance,
    Sync,
    /// Inside Sync, after root views and logical snapshots exist, before list
    /// and tree data are prepared. Attach control components and observers here
    /// to configure newly loaded roots before their first rendered frame.
    Initialize,
    /// Inside Sync, after native list layout and row spawning, before projection.
    /// Read fresh logical snapshots and edit components or call direct methods here.
    /// This precedes Bevy's PostUpdate UI layout and text measurement.
    PostLayout,
}

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum SyncPhase {
    Materialize,
    NotifyScroll,
    Prepare,
    Project,
}

/// Common application imports; the existing crate-root API remains supported.
pub mod prelude {
    pub use crate::ObjectType;
    pub use crate::events::*;
    pub use crate::{
        BlendMode, ButtonDefaults, ButtonMode, ChildrenRenderOrder, ColorFilterParams,
        FairyGuiPlugin, FairyGuiRoot, FairyGuiWindow, FillMethod, FlipType, FuiAsset, GObjectRef,
        GraphType, GroupLayoutSettings, GroupLayoutType, GuiAnimationComplete,
        GuiAnimationPlaySettings, GuiAnimationState, GuiAnimations, GuiBlendMode, GuiButtonPopup,
        GuiButtonSelected, GuiButtonSettings, GuiClipSoftness, GuiColor, GuiColorFilter,
        GuiComboBoxState, GuiConfig, GuiControllerState, GuiControllers, GuiData, GuiDisplay,
        GuiDrag, GuiDragBounds, GuiDragSource, GuiDragState, GuiDraggable, GuiDrop, GuiDropTarget,
        GuiEvent, GuiFont, GuiGlobalWaitError, GuiGlobalWaitSettings, GuiGlobalWaitState, GuiGraph,
        GuiGroupLayout, GuiHtmlOptions, GuiIcon, GuiImageFill, GuiImageFlip, GuiInput,
        GuiInputSettings, GuiInputState, GuiLink, GuiListContent, GuiListContentError,
        GuiListContentState, GuiListItem, GuiListItemClick, GuiListLayout, GuiListRow,
        GuiListSelection, GuiListSettings, GuiListState, GuiLoaderFailure, GuiLoaderSettings,
        GuiLoaderState, GuiMargin, GuiMask, GuiMaskState, GuiMenuAction, GuiModalLayer, GuiMut,
        GuiName, GuiObjectDrag, GuiObjectDragState, GuiObjectInfo, GuiObjectMut, GuiOpaque,
        GuiPixelSnapping, GuiPointerCapture, GuiPointerId, GuiPopup, GuiPopupDirection,
        GuiPopupMenu, GuiPopupState, GuiProgressState, GuiProgressTweenComplete, GuiProgressValue,
        GuiPullDownRelease, GuiPullPart, GuiPullUpRelease, GuiQuery, GuiRenderOrder,
        GuiRootBuildProgress, GuiRootInstance, GuiRootMountState, GuiRootView, GuiRuntime,
        GuiScrollSettings, GuiScrollState, GuiSizeConstraints, GuiSliderState, GuiSliderValue,
        GuiSortingOrder, GuiSpace, GuiSystems, GuiText, GuiTextFormat, GuiTextInput,
        GuiTextInputSettings, GuiTextSelection, GuiTextVars, GuiTooltip, GuiTooltipError,
        GuiTooltipSettings, GuiTooltipState, GuiTooltips, GuiTransform, GuiTransitionCallback,
        GuiTransitionComplete, GuiTransitionHook, GuiTransitionMut, GuiTransitionState,
        GuiTransitions, GuiTreeContent, GuiTreeContentError, GuiTreeContentState, GuiTreeItem,
        GuiTreeNode, GuiTreeNodeState, GuiTreeSettings, GuiTreeState, GuiTweenComplete,
        GuiTweenMut, GuiTweenOptions, GuiTweenProperty, GuiTweenState, GuiTweenTarget, GuiTweens,
        GuiTypedTransitionMut, GuiViewSize, GuiVirtualList, GuiVirtualListState, GuiWindowState,
        GuiWorldExt, ListInteractionSettings, ListLayoutSettings, ListLayoutType,
        ListNavigationDirection, ListSelectionMode, PopupMenuTemplates, RelationType,
        TransitionEditError, TransitionEditValue, TransitionListenerId, TransitionPlayOptions,
        TranslationTable, TreeSettings,
    };
    pub use crate::{FairyGuiAppExt, GuiExtension, GuiExtensionError, GuiExtensionState};
    pub use crate::{
        GuiBinding, GuiBindingError, GuiController, GuiHandle, GuiPage, GuiTransition,
        GuiTransitionLabel, GuiType,
    };
}

/// FairyGUI 集成插件。
///
/// 注册 `.fui` 资产类型与加载器，把界面运行期接入主线程，
/// 并把指针事件桥接成界面事件。
#[derive(Debug, Default)]
pub struct FairyGuiPlugin;

impl Plugin for FairyGuiPlugin {
    fn build(&self, app: &mut App) {
        // Text source snapshots also run in renderer-free apps. Preserve an
        // existing ImagePlugin store; init_asset would replace it if repeated.
        if !app.world().contains_resource::<Assets<Image>>() {
            app.init_asset::<Image>();
        }
        if !app.world().contains_resource::<Assets<Font>>() {
            app.init_asset::<Font>();
        }
        app.init_resource::<bevy::text::FontAtlasSet>()
            .init_resource::<bevy::text::ScaleCx>();
        graph::install(app);
        image_fill::install(app);
        text_stroke::install(app);
        text_decorations::install(app);
        app.init_asset::<atlas::LayaAtlas>()
            .init_asset_loader::<atlas::LayaAtlasLoader>();
        app.configure_sets(
            Update,
            (
                GuiSystems::Input,
                GuiSystems::Publish,
                GuiSystems::Respond,
                GuiSystems::Advance,
                GuiSystems::Sync,
            )
                .chain(),
        )
        .configure_sets(
            Update,
            (
                SyncPhase::Materialize,
                GuiSystems::Initialize,
                SyncPhase::NotifyScroll,
                SyncPhase::Prepare,
                GuiSystems::PostLayout,
                SyncPhase::Project,
            )
                .chain()
                .in_set(GuiSystems::Sync),
        )
        .add_message::<GuiLink>()
        .add_message::<GuiMenuAction>()
        .add_message::<GuiTransitionHook>()
        .add_message::<GuiTransitionCallback>()
        .add_message::<GuiTransitionComplete>()
        .add_message::<GuiAnimationComplete>()
        .add_message::<GuiTextInput>()
        .add_message::<GuiListItemClick>()
        .add_message::<GuiPullDownRelease>()
        .add_message::<GuiPullUpRelease>()
        .init_resource::<GuiDragState>()
        .init_resource::<GuiGlobalWaitSettings>()
        .init_resource::<GuiGlobalWaitState>()
        .init_resource::<GuiTooltipSettings>()
        .init_resource::<GuiTooltipState>()
        .init_resource::<GuiPopupState>()
        .init_asset::<FuiAsset>()
        .init_asset_loader::<FuiAssetLoader>()
        .init_resource::<GuiConfig>()
        .init_resource::<properties::InitialNativeValues<GuiAnimationState>>()
        .init_non_send::<GuiRuntime>()
        .add_observer(runtime::windows::raise_on_mouse_down)
        .add_observer(runtime::windows::close_on_click)
        .add_systems(
            Update,
            // Consume Respond edits before any clock advances. In particular,
            // an ECS pause must stop this tick instead of one tick later.
            (runtime::sync_ui_config, properties::sync)
                .chain()
                .after(GuiSystems::Respond)
                .before(GuiSystems::Advance),
        )
        .add_systems(
            Update,
            (
                runtime::sync_gui_font,
                runtime::text_measure::sync_assets,
                runtime::advance_async_builds,
                runtime::advance_scrolls,
                runtime::advance_transitions,
                runtime::advance_gear_tweens,
                runtime::advance_tweens,
                runtime::sync_movie_sources,
                movie::advance_movie_clips,
                runtime::advance_inline_movie_clips,
                atlas::advance,
                movie::discard_unused_animation_commands,
            )
                .chain()
                .in_set(GuiSystems::Advance),
        )
        .add_systems(
            Update,
            (
                properties::sync,
                ecs::sync_gui_scroll_state,
                (
                    ecs::sync_gui_transitions,
                    tween::sync_states,
                    animation::sync_state,
                )
                    .chain(),
                popup::sync_popup_state,
                runtime::windows::sync_window_state,
                (
                    runtime::global_wait::sync_global_wait_state,
                    runtime::tooltip::sync_tooltip_state,
                )
                    .chain(),
                runtime::ecs_drag_drop::sync_drag_state,
                runtime::object_drag::sync_object_drag_state,
                tree::sync_tree_state,
                runtime::sync_loader_states,
                events::emit_scroll_events,
                (
                    runtime::emit_gui_events,
                    runtime::emit_link_messages,
                    runtime::emit_menu_actions,
                    runtime::emit_text_input_messages,
                    runtime::emit_list_item_messages,
                    runtime::emit_pull_release_messages,
                    runtime::ecs_drag_drop::emit_drops,
                ),
            )
                .chain()
                .in_set(GuiSystems::Publish),
        )
        .add_systems(
            Update,
            (
                runtime::sync_loader_components,
                runtime::sync_loader_status,
                runtime::cleanup_retained_popups,
                // ECS roots register packages after the Advance snapshot.
                // Refresh before preparing or spawning their first text views.
                runtime::text_measure::sync_assets,
                runtime::spawn_pending_roots,
                ecs::sync_gui_objects,
                properties::sync,
                ecs::sync_gui_scroll_state,
                extension::construct,
            )
                .chain()
                .in_set(SyncPhase::Materialize),
        )
        .add_systems(
            Update,
            (
                properties::sync,
                runtime::text_measure::sync_sizes,
                (
                    list::sync_list_content,
                    tree::sync_tree_content,
                    list::sync_virtual_list_bindings,
                    runtime::refresh_scroll_commands,
                    runtime::sync_virtual_lists,
                    runtime::sync_component_scroll_content,
                )
                    .chain(),
                runtime::windows::sync_modal_layer,
                runtime::spawn_pending_objects,
                (
                    runtime::sync_movie_sources,
                    movie::sync_movie_controls,
                    movie::discard_unused_animation_commands,
                    animation::sync_state,
                )
                    .chain(),
                ecs::sync_gui_objects,
                properties::sync,
                ecs::sync_gui_scroll_state,
                (tree::sync_tree_state, list::sync_list_state).chain(),
                (
                    list::sync_virtual_list_state,
                    runtime::sync_loader_states,
                    input::sync_input_state,
                    extension::construct,
                )
                    .chain(),
            )
                .chain()
                .in_set(SyncPhase::Prepare),
        )
        .add_systems(
            Update,
            (
                properties::sync,
                (
                    runtime::sync_movie_sources,
                    movie::sync_movie_controls,
                    movie::discard_unused_animation_commands,
                )
                    .chain(),
                (
                    runtime::text_measure::sync_sizes,
                    runtime::refresh_scroll_commands,
                    runtime::sync_virtual_lists,
                    runtime::tooltip::sync_tooltips,
                    runtime::windows::sync_modal_layer,
                    runtime::spawn_pending_objects,
                    ecs::sync_gui_objects,
                    properties::sync,
                    extension::construct,
                    properties::sync,
                )
                    .chain(),
                runtime::sync_text_inputs,
                runtime::text_measure::sync_sizes,
                (
                    runtime::content::sync_content_layout,
                    runtime::tooltip::reconcile_tooltips,
                )
                    .chain(),
                (
                    runtime::sync_component_scroll_content,
                    runtime::sync_dirty,
                    runtime::sync_scroll_extents,
                )
                    .chain(),
                (
                    runtime::sync_text_fonts,
                    runtime::sync_input_policy,
                    input::editing::apply_pending_selection,
                    runtime::sync_input_prompts,
                    runtime::sync_password_views,
                )
                    .chain(),
                runtime::sync_bitmap_rich_text,
                graph::sync_graphs,
                (
                    runtime::sync_rich_text,
                    runtime::text_measure::sync_padding,
                    runtime::text_measure::fit::sync,
                )
                    .chain(),
                runtime::sync_appearance,
                image_fill::sync_image_fills,
                (
                    runtime::sync_stage_hierarchy,
                    input::editing::reconcile_focus,
                )
                    .chain(),
                runtime::sync_inline_image_hierarchy,
                movie::sync_movie_visibility,
                runtime::sync_text_sizes,
                backend::align_text,
                runtime::play_queued_sounds,
            )
                .chain()
                .in_set(SyncPhase::Project),
        );
        app.add_systems(
            Update,
            (
                runtime::root_mount::prepare_mounts,
                runtime::sync_ecs_roots,
                runtime::windows::sync_ecs_windows,
                runtime::root_mount::sync_mounts,
                properties::sync,
                popup::sync_pending_popups,
                runtime::global_wait::sync_global_wait,
                (
                    runtime::tooltip::prepare_owner_tooltips,
                    runtime::tooltip::sync_tooltips,
                )
                    .chain(),
            )
                .chain()
                .in_set(SyncPhase::Materialize)
                .before(runtime::sync_loader_components),
        );
        app.add_systems(
            Update,
            (
                properties::sync,
                ecs::sync_gui_objects,
                properties::sync,
                ecs::sync_gui_scroll_state,
                (ecs::sync_gui_transitions, tween::sync_states).chain(),
                runtime::emit_transition_hooks,
                runtime::emit_transition_callbacks,
                (
                    runtime::emit_transition_completions,
                    tween::emit_completions,
                    progress::emit_completions,
                    animation::sync_state,
                    runtime::emit_animation_completions,
                )
                    .chain(),
                popup::sync_popup_state,
                runtime::windows::sync_window_state,
                (
                    runtime::global_wait::sync_global_wait_state,
                    runtime::tooltip::sync_tooltip_state,
                )
                    .chain(),
                runtime::ecs_drag_drop::prepare_drag_targets,
                runtime::ecs_drag_drop::sync_drag_state,
                runtime::object_drag::prepare_object_drags,
                runtime::object_drag::sync_object_drag_state,
                (tree::sync_tree_state, list::sync_list_state).chain(),
                (
                    list::sync_virtual_list_state,
                    runtime::sync_loader_states,
                    input::sync_input_state,
                )
                    .chain(),
            )
                .chain()
                .in_set(SyncPhase::Project)
                .after(runtime::play_queued_sounds),
        );

        app.add_systems(
            Update,
            (
                ecs::sync_gui_scroll_state,
                events::emit_scroll_events,
                properties::sync,
            )
                .chain()
                .in_set(SyncPhase::NotifyScroll),
        );

        app.add_systems(
            PostUpdate,
            runtime::text_measure::vertical::restore
                .before(runtime::text_measure::ellipsis::restore)
                .before(bevy::ui::UiSystems::Layout)
                .before(bevy::ui::widget::text_system),
        );
        app.add_systems(
            PostUpdate,
            runtime::text_measure::ellipsis::restore
                .before(bevy::ui::UiSystems::Layout)
                .before(bevy::ui::widget::text_system)
                .before(bevy::ui::widget::update_editable_text_layout),
        );
        app.add_systems(
            PostUpdate,
            runtime::text_measure::ellipsis::sync
                .after(bevy::ui::widget::text_system)
                .after(bevy::ui::widget::update_editable_text_layout)
                .after(runtime::publish_password_layout)
                .before(runtime::text_measure::vertical::sync)
                .before(runtime::position_inline_images),
        );
        app.add_systems(
            PostUpdate,
            runtime::text_measure::vertical::sync
                .after(bevy::ui::widget::text_system)
                .after(runtime::publish_password_layout)
                .before(backend::align_text)
                .before(runtime::center_inline_images),
        );
        app.add_systems(
            PostUpdate,
            backend::align_text
                .after(bevy::ui::widget::text_system)
                .after(bevy::ui::widget::update_editable_text_layout)
                .after(runtime::publish_password_layout)
                .before(runtime::position_inline_images)
                .before(bevy::ui::update::update_clipping_system),
        );
        app.add_systems(
            PostUpdate,
            skew_projection::project
                .after(bevy::ui::UiSystems::Layout)
                .before(runtime::project_scroll_overflow)
                .before(bevy::ui::widget::text_system)
                .before(bevy::ui::widget::sync_editable_text_viewports)
                .before(bevy::ui::update::update_clipping_system),
        );
        app.add_systems(
            PostUpdate,
            runtime::project_scroll_overflow
                .after(bevy::ui::UiSystems::Layout)
                .before(bevy::ui::widget::text_system)
                .before(bevy::ui::widget::sync_editable_text_viewports)
                .before(bevy::ui::update::update_clipping_system),
        );
        app.add_systems(
            PostUpdate,
            native_clipping::project.after(bevy::ui::update::update_clipping_system),
        );
        app.add_systems(
            PostUpdate,
            (
                runtime::center_inline_images,
                runtime::position_inline_images,
                runtime::finalize_inline_images,
            )
                .chain()
                .after(bevy::ui::widget::text_system)
                .after(runtime::text_measure::ellipsis::sync)
                .before(bevy::ui::update::update_clipping_system),
        );
        app.add_systems(
            PostUpdate,
            runtime::apply_input_edits
                .after(bevy::ui::widget::update_editable_text_styles)
                .after(bevy::ui::widget::sync_editable_text_viewports)
                .before(bevy::text::EditableTextSystems),
        );
        app.add_systems(
            PostUpdate,
            runtime::update_prompt_visibility
                .after(runtime::apply_input_edits)
                .before(bevy::text::EditableTextSystems)
                .before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate)
                .before(bevy::ui::update::update_clipping_system),
        );
        app.add_systems(
            PostUpdate,
            runtime::sync_input_cursors
                .after(runtime::apply_input_edits)
                .before(bevy::text::EditableTextSystems),
        );
        app.add_systems(
            PostUpdate,
            runtime::prepare_password_layout
                .after(runtime::apply_input_edits)
                .before(bevy::text::EditableTextSystems),
        );
        app.add_systems(
            PostUpdate,
            runtime::publish_password_layout.after(bevy::ui::widget::update_editable_text_layout),
        );

        // 默认不指定字体：引擎自带的那套只有拉丁字形，中日韩会渲染成空白。
        // 使用方按需插入 `GuiFont` 换成含中文的字体。
        app.init_resource::<runtime::GuiFont>();

        input::register(app);
        // Programmatic focus can be acquired before KeyboardInput/IME dispatch.
        // Canvas-only inputs need their plain editor in that same frame.
        app.add_systems(
            PreUpdate,
            (
                runtime::sync_text_fonts.run_if(input::editing::needs_input_presentation),
                runtime::sync_input_policy,
                input::editing::apply_pending_selection,
            )
                .chain()
                .after(input::editing::reconcile_focus)
                .before(bevy::input_focus::InputFocusSystems::Dispatch),
        );
        compositor::install(app);
    }
}

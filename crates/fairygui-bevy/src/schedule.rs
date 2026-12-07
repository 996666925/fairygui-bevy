//! Application scheduling boundaries around FairyGUI's internal synchronization.
use bevy::app::MainScheduleOrder;
use bevy::ecs::schedule::ScheduleLabel;
use bevy::prelude::*;

/// Optional application schedules. Ordinary UI updates and message readers belong
/// in Bevy's [`Update`]; no FairyGUI system set is required.
///
/// Frame order: `BeforeInput` → input/events → `Update` → animation/root creation
/// → `Initialize` → logical layout → `AfterLayout` → projection → `AfterSync`
/// → Bevy `PostUpdate` (including UI layout and rendering preparation).
///
/// Each schedule runs every frame. Use `Added<GuiRootView>` or your own marker to
/// initialize a view once. Systems may use normal Bevy ordering, run conditions,
/// commands and observers; commands are applied before the runtime continues.
#[derive(ScheduleLabel, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GuiSchedule {
    /// Before FairyGUI pointer routing and event publication for this frame.
    /// Use for input policy changes that must affect the current frame's hit test.
    BeforeInput,
    /// Newly loaded roots, child entities and extension components are available.
    /// Bind observers and configure list/tree content before their first layout.
    Initialize,
    /// Logical layout and list rows are ready. Read their fresh snapshots and
    /// decorate rows or edit properties before they are projected this frame.
    /// Bevy's physical UI layout still runs later in PostUpdate.
    AfterLayout,
    /// All FairyGUI snapshots and projected components are synchronized.
    /// Inspect final logical state here. Mutations require the next sync/frame.
    /// For physical layout, use PostUpdate ordered after Bevy's UiSystems::Layout.
    AfterSync,
}

#[derive(ScheduleLabel, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct GuiInputSchedule;
#[derive(ScheduleLabel, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct GuiUpdateSchedule;

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum GuiSystems {
    Input,
    Publish,
    Advance,
    Sync,
}

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum SyncPhase {
    Materialize,
    Initialize,
    NotifyScroll,
    Prepare,
    AfterLayout,
    Project,
}

pub(crate) fn install(app: &mut App) {
    app.init_schedule(GuiSchedule::BeforeInput)
        .init_schedule(GuiInputSchedule)
        .init_schedule(GuiUpdateSchedule)
        .init_schedule(GuiSchedule::Initialize)
        .init_schedule(GuiSchedule::AfterLayout)
        .init_schedule(GuiSchedule::AfterSync)
        .configure_sets(
            GuiInputSchedule,
            (GuiSystems::Input, GuiSystems::Publish).chain(),
        )
        .configure_sets(
            GuiUpdateSchedule,
            (GuiSystems::Advance, GuiSystems::Sync).chain(),
        )
        .configure_sets(
            GuiUpdateSchedule,
            (
                SyncPhase::Materialize,
                SyncPhase::Initialize,
                SyncPhase::NotifyScroll,
                SyncPhase::Prepare,
                SyncPhase::AfterLayout,
                SyncPhase::Project,
            )
                .chain()
                .in_set(GuiSystems::Sync),
        )
        .add_systems(GuiUpdateSchedule, initialize.in_set(SyncPhase::Initialize))
        .add_systems(
            GuiUpdateSchedule,
            after_layout.in_set(SyncPhase::AfterLayout),
        );
    let mut order = app.world_mut().resource_mut::<MainScheduleOrder>();
    order.insert_before(Update, GuiSchedule::BeforeInput);
    order.insert_after(GuiSchedule::BeforeInput, GuiInputSchedule);
    order.insert_after(Update, GuiUpdateSchedule);
    order.insert_after(GuiUpdateSchedule, GuiSchedule::AfterSync);
}

fn initialize(world: &mut World) {
    world.run_schedule(GuiSchedule::Initialize);
}
fn after_layout(world: &mut World) {
    world.run_schedule(GuiSchedule::AfterLayout);
}

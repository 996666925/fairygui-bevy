//! Writable native object names, independent of package resource identity.
use crate::{GuiRuntime, core::object::GObjectId, properties::Property};
use bevy::prelude::*;

/// Native `GObject.name`, used by FairyGUI child/path lookup.
///
/// Attach to a control view or root/window owner, then edit directly. Empty
/// names are valid; the view's Bevy `Name` falls back to its control kind for
/// debugging. Bevy `Name` on owners and decorative entities stays independent.
/// Removing this component keeps the current native name; materialized views
/// receive a fresh projection during Sync. Names need not be unique.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq)]
pub struct GuiName(pub String);

impl GuiName {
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

impl Property for GuiName {
    fn read(runtime: &GuiRuntime, object: GObjectId) -> Option<Self> {
        Some(Self::new(runtime.store().object(object)?.name()))
    }

    fn apply(&self, _: &Self, _: &Self, runtime: &mut GuiRuntime, object: GObjectId) {
        runtime.store_mut().set_name(object, &self.0);
    }
}

#[cfg(test)]
#[path = "ecs_name_tests.rs"]
mod tests;

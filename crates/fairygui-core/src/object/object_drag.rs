//! Live drag geometry follows external setXY writes at the time of the write.
use super::*;
use crate::geom::Rect;
use std::sync::{Arc, Mutex};

impl ObjectStore {
    pub(crate) fn track_object_drag(&mut self, owner: GObjectId, rect: Rect) -> Arc<Mutex<Rect>> {
        // The motion session owns the snapshot. Finished sessions do not retain
        // either the store or controls, including when dropped without an update.
        self.object_drag_rects
            .retain(|_, rect| rect.strong_count() != 0);
        let rect = Arc::new(Mutex::new(rect));
        self.object_drag_rects.insert(owner, Arc::downgrade(&rect));
        rect
    }

    pub(super) fn refresh_object_drag_rect(&mut self, owner: GObjectId) {
        if self.updating_object_drag {
            return;
        }
        let Some(weak) = self.object_drag_rects.get(&owner) else {
            return;
        };
        let Some(snapshot) = weak.upgrade() else {
            self.object_drag_rects.remove(&owner);
            return;
        };
        let Some(object) = self.object(owner) else {
            return;
        };
        if let Some(rect) =
            self.local_to_global_rect(owner, Rect::new(0., 0., object.width(), object.height()))
        {
            *snapshot
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = rect;
        }
    }

    pub(crate) fn set_xy_in_object_drag(&mut self, owner: GObjectId, x: f32, y: f32) {
        // Native sUpdateInDragging covers setXY and its synchronous relation /
        // group propagation, so the drag's own moves never reset its snapshot.
        let previous = std::mem::replace(&mut self.updating_object_drag, true);
        self.set_xy(owner, x, y);
        self.updating_object_drag = previous;
    }
}

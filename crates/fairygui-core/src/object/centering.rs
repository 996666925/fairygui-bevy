//! Native GObject.center / Window.centerOn geometry and retained relations.
use super::*;

impl ObjectStore {
    /// Center using logical dimensions, without scaling or pivot compensation.
    /// Retaining adds native CenterCenter / MiddleMiddle relations. Passing
    /// false does not remove relations installed by an earlier call.
    pub fn center_on(&mut self, owner: GObjectId, target: GObjectId, restraint: bool) -> bool {
        self.center_on_impl(owner, target, restraint, false)
    }

    pub(crate) fn center_on_impl(
        &mut self,
        owner: GObjectId,
        target: GObjectId,
        restraint: bool,
        rounded: bool,
    ) -> bool {
        if owner == target {
            return false;
        }
        let Some(object) = self.object(owner) else {
            return false;
        };
        let size = object.size();
        let Some(target_size) = self.object(target).map(|object| object.size()) else {
            return false;
        };
        let x = (target_size.width - size.width) / 2.;
        let y = (target_size.height - size.height) / 2.;
        let round = |value: f32| {
            if rounded {
                (value + 0.5).floor()
            } else {
                value
            }
        };
        self.set_xy(owner, round(x), round(y));
        if restraint {
            self.add_relation(owner, target, RelationType::CenterCenter, false);
            self.add_relation(owner, target, RelationType::MiddleMiddle, false);
        }
        true
    }
}

#[cfg(test)]
#[path = "centering_tests.rs"]
mod tests;

//! Parameter grouping system for hierarchical organization.
//!
//! This module provides types for organizing parameters into groups (folders)
//! in the DAW's parameter list. Groups form a tree structure that DAWs display
//! hierarchically.
//!
//! # Terminology
//!
//! - **Group**: A named container for parameters (VST3 calls these "Units", AU calls them "Groups")
//! - **Root Group**: The implicit top-level group (ID 0) containing ungrouped parameters
//! - **Nested Group**: A group inside another group
//!
//! # Example
//!
//! A flat group ("Filter") of the root has the id of its name, a nested
//! group (the field `envelope`) the id of its field path. A flat group
//! inside a nested one has its name behind that path (`envelope/Shape`):
//!
//! ```text
//! Root (id 0)
//! ├── Filter (id group_id("Filter"))
//! │   ├── cutoff
//! │   └── resonance
//! └── Envelope (id group_id("envelope"))
//!     ├── attack
//!     ├── release
//!     └── Shape (id group_id("envelope/Shape"))
//!         └── curve
//! ```

/// Parameter group ID type.
///
/// Groups are used to organize parameters into hierarchical groups in the DAW UI.
/// Each group has a unique ID and can have a parent group.
pub type GroupId = i32;

/// The id of the group at `path`: the FNV-1a hash of the path, kept to
/// 31 bits so that it is positive.
///
/// The path of a flat group (`group = "Filter"` on its parameters) is its
/// name behind the path of the struct that holds it: `"Filter"` in the
/// root, `"osc1/Tuning"` for `group = "Tuning"` in the nested field
/// `osc1`. The path of a nested group is the path of its field, as in the
/// ids of its parameters: `"filter"`, or `"filter/lfo"` for the field
/// `lfo` inside it. So a group keeps its id when other groups are added,
/// removed or moved. AUv3 hosts see it in the key paths of the parameters
/// in the group, by which they may record them. VST3 hosts get units
/// numbered by the position of the group in the plugin's list instead.
///
/// This is the hash that `#[beamer::model]` and `#[beamer::group]` use.
pub const fn group_id(path: &str) -> GroupId {
    beamer_utils::fnv1a_31(path) as GroupId
}

/// Root group ID constant (parameters with no group).
///
/// The root group (ID 0) always exists and contains ungrouped parameters.
pub const ROOT_GROUP_ID: GroupId = 0;

/// Information about a parameter group.
///
/// Groups form a tree structure via parent_id references:
/// - Root group (id=0, parent=0) always exists implicitly
/// - Top-level groups have parent_id=0
/// - Nested groups reference their parent's group_id
#[derive(Debug, Clone)]
pub struct GroupInfo {
    /// Unique group identifier.
    pub id: GroupId,
    /// Display name shown in DAW (e.g., "Filter", "Amp Envelope").
    pub name: &'static str,
    /// Parent group ID (ROOT_GROUP_ID for top-level groups).
    pub parent_id: GroupId,
}

impl GroupInfo {
    /// Create a new group info.
    pub const fn new(id: GroupId, name: &'static str, parent_id: GroupId) -> Self {
        Self { id, name, parent_id }
    }

    /// Create the root group.
    pub const fn root() -> Self {
        Self {
            id: ROOT_GROUP_ID,
            name: "",
            parent_id: ROOT_GROUP_ID,
        }
    }
}

/// Trait for querying parameter group hierarchy.
///
/// Implemented automatically by `#[beamer::model]` and `#[beamer::group]`,
/// from the groups `Parameters::collect_groups` lists for the struct as
/// the root. Provides information about parameter groups for DAW display.
///
/// The ids of the groups come from their paths at runtime (see
/// [`group_id`]), so the same nested group type can appear in several
/// fields with different parent groups, also with the flat groups inside
/// it.
///
/// A host may ask for the groups from one of its own threads while audio
/// runs. Implementations may only read immutable data.
pub trait ParameterGroups {
    /// Total number of groups (including root).
    ///
    /// Returns 1 if there are no groups (just the root group), otherwise 1
    /// plus every group, flat and nested, at any depth.
    fn group_count(&self) -> usize {
        1 // Default: only root group
    }

    /// Get group info by index.
    ///
    /// Index 0 always returns the root group.
    /// Returns `GroupInfo` by value to support dynamic construction for nested groups.
    fn group_info(&self, index: usize) -> Option<GroupInfo> {
        if index == 0 {
            Some(GroupInfo::root())
        } else {
            None
        }
    }

    /// Find group ID by name (linear search).
    fn find_group_by_name(&self, name: &str) -> Option<GroupId> {
        for i in 0..self.group_count() {
            if let Some(info) = self.group_info(i) {
                if info.name == name {
                    return Some(info.id);
                }
            }
        }
        None
    }
}

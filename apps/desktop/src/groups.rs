// @author: yangtaiwei
//! The change list's shape: which files sit under which group, as IDEA's Local Changes shows
//! them. Rendering lives in `views::changes`.

use crate::git::Change;

/// A group in the change list, in IDEA's order.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Group {
    Conflicts,
    Changes,
    Unversioned,
}

impl Group {
    /// The heading IDEA gives the group.
    pub fn label(self) -> &'static str {
        match self {
            Group::Conflicts => "Merge Conflicts",
            Group::Changes => "Changes",
            Group::Unversioned => "Unversioned Files",
        }
    }

    /// The order the groups appear in, top to bottom.
    pub const ORDER: [Group; 3] = [Group::Conflicts, Group::Changes, Group::Unversioned];
}

/// Where a change belongs: a conflicted file is its own group, an untracked one the
/// unversioned group, everything else the plain changes.
pub fn group_of(change: &Change) -> Group {
    match change.mark {
        '!' => Group::Conflicts,
        '?' => Group::Unversioned,
        _ => Group::Changes,
    }
}

/// Whether the change list folds its groups by default: IDEA collapses Unversioned Files and
/// leaves the other two open.
pub fn starts_collapsed(group: Group) -> bool {
    group == Group::Unversioned
}

/// Rows of one group, in list order, as indexes into `changes`.
pub fn rows_of(changes: &[Change], group: Group) -> Vec<usize> {
    changes.iter().enumerate().filter(|(_, c)| group_of(c) == group).map(|(i, _)| i).collect()
}

/// The number of changed files under each group, for the heading's count.
pub fn count(changes: &[Change], group: Group) -> usize {
    changes.iter().filter(|c| group_of(c) == group).count()
}

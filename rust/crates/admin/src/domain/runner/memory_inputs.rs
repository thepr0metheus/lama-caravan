//! Explicit inputs shared by placement, memory estimates and the start.
use crate::domain::aliases::BuildRoles;
use rules::{AliasRole, Coerce, RoleWords};

/// Valid only with an own start line. PackageSchema checks every binding against that line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MemoryFields {
    pub reserve: Option<&'static str>,
    pub share: Option<&'static str>,
    pub offload: Option<&'static str>,
    pub parallel: Option<&'static str>,
}

impl MemoryFields {
    pub(super) const NONE: Self = Self { reserve: None, share: None, offload: None, parallel: None };

    pub(super) fn bindings(self) -> impl Iterator<Item = (AliasRole, &'static str)> {
        [
            (AliasRole::VramReserve, self.reserve),
            (AliasRole::GpuMemory, self.share),
            (AliasRole::CpuOffload, self.offload),
            (AliasRole::TensorParallel, self.parallel),
        ]
        .into_iter()
        .filter_map(|(role, field)| Some((role, field?)))
    }

    fn inputs(self, config: &super::BuildFields) -> MemoryInputs {
        let words = RoleWords::of(self.bindings().map(|(role, field)| {
            let word = Coerce::stripped(config.get_named(field));
            (role, if word.is_empty() { rules::RoleAnswer::Unset } else { rules::RoleAnswer::Present(word) })
        }));
        // absent-ok: without a field the page offers no setting to lower.
        MemoryInputs {
            words,
            reserve: self.reserve.unwrap_or("").into(),
            share: self.share.unwrap_or("").into(),
            offload: self.offload.unwrap_or("").into(),
        }
    }
}

/// Inputs shared by the card placement and both reservations. Each input names the setting the operator can lower.
pub(super) struct MemoryInputs {
    pub(super) words: RoleWords,
    pub(super) reserve: String,
    pub(super) share: String,
    pub(super) offload: String,
}

impl MemoryInputs {
    pub(super) fn of(row: &super::RunnerRow, config: &super::BuildFields) -> Self {
        if row.memory_fields != MemoryFields::NONE {
            return row.memory_fields.inputs(config);
        }
        let roles = BuildRoles::of(row, config);
        let name = |role| if roles.carried(role) { roles.said_as(role) } else { String::new() };
        Self {
            words: roles.words(),
            reserve: name(AliasRole::VramReserve),
            share: name(AliasRole::GpuMemory),
            offload: name(AliasRole::CpuOffload),
        }
    }

    pub(super) fn cards(&self) -> super::ParallelCards {
        super::ParallelCards::of(&self.words)
    }
}

//! A walk keeps only the last totals for edited masks. It does not ask a library for a tensor directory.
use super::{AliasPart, App, PartIndex, Source, Value};
use crate::domain::aliases::ReadyAliasesTable;
use crate::fleet::build_line::BuildLine;
use rules::{AliasRole, Coerce, PartSizes, WeightFormats};
use std::collections::BTreeMap;

#[derive(Default)]
pub(in crate::models) struct CatalogParts {
    edits: Vec<(AliasRole, AliasPart)>,
    last: BTreeMap<String, Vec<Reading>>,
}

struct Reading {
    whole: Option<u64>,
    files: Vec<Option<u64>>,
}

impl Reading {
    fn of(index: &PartIndex, part: &AliasPart) -> Self {
        let whole = index.union(&[part]).get("bytes").and_then(Value::as_u64);
        let mut first = 0;
        let files = index
            .ends
            .iter()
            .map(|&end| {
                let span = index.pieces.get(first..end)?;
                first = end;
                let size = PartIndex::weigh(span, &[(part, None)]);
                if size.get("pieces")?.as_u64()? == 0 { whole.map(|_| 0) } else { size.get("bytes")?.as_u64() }
            })
            .collect();
        Self { whole, files }
    }

    fn apply(row: &mut Value, role: AliasRole, reading: Option<&Self>) {
        if let Some(meta) = row.get_mut("ggufMeta").filter(|v| v.is_object()) {
            PartSizes::set(meta, role, reading.and_then(|v| v.whole));
        }
        if let Some(files) = row.get_mut("splitParts").and_then(Value::as_array_mut) {
            for file in files {
                let bytes = file
                    .get("index")
                    .and_then(Value::as_u64)
                    .and_then(|n| reading?.files.get(usize::try_from(n.checked_sub(1)?).ok()?).copied().flatten());
                PartSizes::set(file, role, bytes);
            }
        }
    }
}

impl CatalogParts {
    fn edited(app: &App) -> Option<Vec<(AliasRole, AliasPart)>> {
        let aliases = BuildLine::of(app).aliases().ok()?;
        let ready = ReadyAliasesTable::get().ok()?;
        Some(
            PartSizes::GGUF
                .into_iter()
                .filter_map(|role| {
                    let part = aliases.roles.holder(role)?.part.as_ref()?;
                    let original = ready.aliases().iter().find(|a| a.role == Some(role))?;
                    (Some(part) != original.part.as_ref()).then(|| (role, part.clone()))
                })
                .collect(),
        )
    }

    pub(in crate::models) fn refresh(&mut self, app: &App, rows: &mut [Value]) {
        let Some(edits) = Self::edited(app) else { return };
        if edits != self.edits {
            self.last.clear();
            self.edits = edits;
        }
        if self.edits.is_empty() {
            return;
        }
        let root = app.models_dir();
        let formats = app.runners.weight_formats();
        let mut keep = BTreeMap::new();
        for row in rows {
            let rel = Coerce::text(row.get("path"));
            if formats.of_name(&rel) != Some(WeightFormats::OWN) || row.get("ggufMeta").is_none() {
                continue;
            }
            let source = (!Coerce::truthy(row.get("libraryOnly"))).then(|| Source::at(&root, &rel)).flatten();
            let sizes = source.and_then(|source| {
                let readings = self.last.remove(&source.stamp).or_else(|| {
                    let index = PartIndex::local(app, &source)?;
                    Some(self.edits.iter().map(|(_, part)| Reading::of(&index, part)).collect())
                })?;
                Some(keep.entry(source.stamp).or_insert(readings))
            });
            for (i, (role, _)) in self.edits.iter().enumerate() {
                Reading::apply(row, *role, sizes.as_ref().and_then(|s| s.get(i)));
            }
        }
        self.last = keep;
    }
}

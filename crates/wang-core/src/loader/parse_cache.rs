use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use crate::ast::ModuleAst;
use crate::parser;
use crate::source::{has_errors, Diagnostic, SourceFile};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ParseStats {
    pub hits: u64,
    pub misses: u64,
}

struct CachedModule {
    source: Arc<SourceFile>,
    ast: ModuleAst,
    diagnostics: Vec<Diagnostic>,
    used: u64,
}

/// Process-local source syntax cache; never stores resolved imports or types.
/// A hit requires the canonical file identity and byte-for-byte source match.
pub struct ParseCache {
    entries: HashMap<PathBuf, CachedModule>,
    max_entries: usize,
    max_source_bytes: usize,
    source_bytes: usize,
    clock: u64,
    stats: ParseStats,
}

impl Default for ParseCache {
    fn default() -> Self {
        Self::new(256, 16 * 1024 * 1024)
    }
}

impl ParseCache {
    /// Hard retention bounds for module count and total source bytes.
    pub fn new(max_entries: usize, max_source_bytes: usize) -> Self {
        Self {
            entries: HashMap::new(),
            max_entries,
            max_source_bytes,
            source_bytes: 0,
            clock: 0,
            stats: ParseStats::default(),
        }
    }

    pub fn stats(&self) -> ParseStats {
        self.stats
    }

    pub(super) fn parse(
        &mut self,
        path: PathBuf,
        text: String,
    ) -> (Arc<SourceFile>, ModuleAst, Vec<Diagnostic>) {
        self.clock = self.clock.saturating_add(1);
        if let Some(entry) = self.entries.get_mut(&path) {
            if entry.source.text == text {
                entry.used = self.clock;
                self.stats.hits = self.stats.hits.saturating_add(1);
                return (
                    Arc::clone(&entry.source),
                    entry.ast.clone(),
                    entry.diagnostics.clone(),
                );
            }
        }
        self.stats.misses = self.stats.misses.saturating_add(1);
        self.remove(&path);

        let source = SourceFile::new(path, text);
        let (ast, diagnostics) = parser::parse_file(Arc::clone(&source));
        let len = source.text.len();
        if self.max_entries != 0 && len <= self.max_source_bytes && !has_errors(&diagnostics) {
            while self.entries.len() >= self.max_entries
                || self.source_bytes > self.max_source_bytes - len
            {
                let oldest = self
                    .entries
                    .iter()
                    .min_by(|(p, a), (q, b)| (a.used, *p).cmp(&(b.used, *q)))
                    .map(|(path, _)| path.clone());
                let Some(oldest) = oldest else { break };
                self.remove(&oldest);
            }
            self.entries.insert(
                source.path.clone(),
                CachedModule {
                    source: Arc::clone(&source),
                    ast: ast.clone(),
                    diagnostics: diagnostics.clone(),
                    used: self.clock,
                },
            );
            self.source_bytes += len;
        }
        (source, ast, diagnostics)
    }

    fn remove(&mut self, path: &PathBuf) {
        if let Some(old) = self.entries.remove(path) {
            self.source_bytes -= old.source.text.len();
        }
    }
}

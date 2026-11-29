use std::ops::Range;
use std::path::PathBuf;
use std::sync::Arc;

use gpui::App;
use gpui::Task;
use gpui_shared_string::SharedString;
use lsp::LanguageServerName;
use rustc_hash::FxHashMap;
use smallvec::SmallVec;
use task::SpawnInTerminal;
use text::BufferSnapshot as TextBufferSnapshot;

/// Where a tree-sitter runnable is, for its language to build the tasks it offers.
#[derive(Clone, Debug, Default)]
pub struct RunContext {
    /// The runnable's tag (`#set! tag` in `runnables.scm`).
    pub tag: SharedString,
    /// Named captures of the runnable's match, `_`-prefixed ones included.
    pub captures: FxHashMap<String, String>,
    /// Absolute path of the buffer's file.
    pub file: PathBuf,
    /// Root of the file's worktree; `None` for a single-file worktree.
    pub worktree_root: Option<PathBuf>,
    /// Name of the innermost outline symbol containing the runnable.
    pub symbol: Option<String>,
}

impl RunContext {
    pub fn capture(&self, name: &str) -> Option<&str> {
        self.captures.get(name).map(String::as_str)
    }

    /// The directory containing the file.
    pub fn dir(&self) -> Option<PathBuf> {
        self.file.parent().map(PathBuf::from)
    }
}

/// What a language contributes to the gutter run icon.
pub trait ContextProvider: Send + Sync {
    /// The tasks for a tree-sitter runnable, built when its run icon is clicked.
    /// The first one is what a left click launches.
    fn runnables(&self, _: RunContext, _: &App) -> Task<Vec<SpawnInTerminal>> {
        Task::ready(Vec::new())
    }

    /// A language server name, that can return tasks using LSP (ext) for this language.
    fn lsp_task_source(&self) -> Option<LanguageServerName> {
        None
    }

    /// A resolver for runnable queries that group captures with `@run_item`.
    /// For each group, the resolver picks which `@run` range and extra captures
    /// to surface. Without a resolver, grouped matches emit no runnables.
    fn runnable_resolver(&self) -> Option<Arc<dyn RunnableResolver>> {
        None
    }
}

#[derive(Clone, Debug)]
pub struct RunnableMatchCapture {
    pub(crate) range: Range<usize>,
    pub(crate) capture: ResolverCapture,
}

/// The subset of `RunnableCapture` that's meaningful to resolvers.
#[derive(Clone, Debug)]
pub(crate) enum ResolverCapture {
    Run,
    Named(String),
}

impl RunnableMatchCapture {
    pub fn range(&self) -> Range<usize> {
        self.range.clone()
    }

    pub const fn is_run(&self) -> bool {
        matches!(self.capture, ResolverCapture::Run)
    }

    pub const fn name(&self) -> Option<&str> {
        match &self.capture {
            ResolverCapture::Named(name) => Some(name.as_str()),
            ResolverCapture::Run => None,
        }
    }
}

pub struct ResolvedRunnable {
    pub run_range: Range<usize>,
    pub extra_captures: SmallVec<[(String, String); 2]>,
}

pub trait RunnableResolver: Send + Sync {
    fn resolve(
        &self,
        local_captures: &[RunnableMatchCapture],
        shared_captures: &[RunnableMatchCapture],
        buffer: &TextBufferSnapshot,
    ) -> Option<ResolvedRunnable>;
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::ResolverCapture;
    use super::RunContext;
    use super::RunnableMatchCapture;

    #[test]
    fn runnable_match_capture_accessors() {
        let run = RunnableMatchCapture { range: 1..4, capture: ResolverCapture::Run };
        assert!(run.is_run());
        assert_eq!(run.name(), None);
        assert_eq!(run.range(), 1..4);

        let named = RunnableMatchCapture { range: 5..9, capture: ResolverCapture::Named("_field_name".to_owned()) };
        assert!(!named.is_run());
        assert_eq!(named.name(), Some("_field_name"));
    }

    #[test]
    fn run_context_reads_captures_and_dir() {
        let cx = RunContext {
            captures: rustc_hash::FxHashMap::from_iter([("_test_name".to_owned(), "it_works".to_owned())]),
            file: PathBuf::from("/a/b/c.rs"),
            ..RunContext::default()
        };
        assert_eq!(cx.capture("_test_name"), Some("it_works"));
        assert_eq!(cx.capture("missing"), None);
        assert_eq!(cx.dir(), Some(PathBuf::from("/a/b")));
    }
}

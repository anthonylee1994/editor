use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use fuzzy::Case;
use fuzzy::LengthPenalty;
use fuzzy::StringMatch;
use fuzzy::StringMatchCandidate;
use gpui::BackgroundExecutor;
use gpui::HighlightStyle;
use gpui_shared_string::SharedString;
use rope::Point;
use text::BufferSnapshot as TextBufferSnapshot;
use text::ToPoint;
use theme::SyntaxTheme;

use crate::Language;

/// An outline of all the symbols contained in a buffer.
#[derive(Debug)]
pub struct Outline<T> {
    pub items: Vec<OutlineItem<T>>,
    /// Candidates contain the full path of each item, used for matching.
    candidates: Vec<StringMatchCandidate>,
    /// leaf_offsets stores the byte offset within that full path where the
    /// item's own text starts. Anything before this offset is ancestor
    /// path text used purely as match context.
    leaf_offsets: Vec<usize>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct OutlineItem<T> {
    pub depth: usize,
    pub range: Range<T>,
    pub selection_range: Range<T>,
    pub source_range_for_text: Range<T>,
    pub text: SharedString,
    pub highlight_ranges: Vec<(Range<usize>, HighlightStyle)>,
    pub name_ranges: Vec<Range<usize>>,
    pub body_range: Option<Range<T>>,
    pub annotation_range: Option<Range<T>>,
}

/// Result of [`Outline::search`]. Real fuzzy matches are `Match`; `Ancestor`
/// rows are synthetic entries pointing at parent items, included so callers can
/// show the full path of each match (Even when the ancestor has been filtered
/// out due to not matching) but treat those synthetic ancestors differently
/// from an entry that actually matched (e.g. they are not eligible for
/// auto-selection).
#[derive(Clone, Debug)]
pub enum OutlineSearchEntry {
    Match(StringMatch),
    Ancestor { candidate_id: usize },
}

impl OutlineSearchEntry {
    pub const fn candidate_id(&self) -> usize {
        match self {
            Self::Match(m) => m.candidate_id,
            Self::Ancestor { candidate_id } => *candidate_id,
        }
    }

    pub const fn as_match(&self) -> Option<&StringMatch> {
        match self {
            Self::Match(m) => Some(m),
            Self::Ancestor { .. } => None,
        }
    }
}

impl<T: ToPoint> OutlineItem<T> {
    /// Converts to an equivalent outline item, but with parameterized over Points.
    pub fn to_point(&self, buffer: &TextBufferSnapshot) -> OutlineItem<Point> {
        OutlineItem {
            depth: self.depth,
            range: self.range.start.to_point(buffer)..self.range.end.to_point(buffer),
            selection_range: self.selection_range.start.to_point(buffer)..self.selection_range.end.to_point(buffer),
            source_range_for_text: self.source_range_for_text.start.to_point(buffer)
                ..self.source_range_for_text.end.to_point(buffer),
            text: self.text.clone(),
            highlight_ranges: self.highlight_ranges.clone(),
            name_ranges: self.name_ranges.clone(),
            body_range: self.body_range.as_ref().map(|r| r.start.to_point(buffer)..r.end.to_point(buffer)),
            annotation_range: self.annotation_range.as_ref().map(|r| r.start.to_point(buffer)..r.end.to_point(buffer)),
        }
    }
}

impl<T> Outline<T> {
    pub fn new(items: Vec<OutlineItem<T>>) -> Self {
        let mut candidates = Vec::with_capacity(items.len());
        let mut leaf_offsets = Vec::with_capacity(items.len());
        let mut path_text = String::new();
        let mut path_stack = Vec::new();

        for (id, item) in items.iter().enumerate() {
            if item.depth < path_stack.len() {
                path_stack.truncate(item.depth);
                path_text.truncate(path_stack.last().copied().unwrap_or(0));
            }
            if !path_text.is_empty() {
                path_text.push(' ');
            }
            leaf_offsets.push(path_text.len());
            path_text.push_str(&item.text);
            path_stack.push(path_text.len());
            candidates.push(StringMatchCandidate::new(id, &path_text));
        }

        Self { items, candidates, leaf_offsets }
    }

    /// Find all outline symbols that match with the nucleo fuzzy matcher, ordered by tree position.
    /// Each real match is preceded by [`OutlineSearchEntry::Ancestor`] rows carrying parent
    /// `candidate_id`s, so callers can render tree context above the match.
    pub async fn search(&self, query: &str, executor: BackgroundExecutor) -> Vec<OutlineSearchEntry> {
        let query = query.trim_start();
        if query.is_empty() {
            return Vec::new();
        }
        let mut matches = fuzzy::match_strings_async(
            &self.candidates,
            query,
            Case::Smart,
            LengthPenalty::On,
            100,
            &AtomicBool::default(),
            executor,
        )
        .await;
        matches.sort_unstable_by_key(|m| m.candidate_id);

        // Single-atom queries (no whitespace) require *all* matched chars to
        // land in the leaf — typing "drop" should only surface leaves that
        // actually contain "drop", not items whose ancestor path happens to.
        // We can rely on that behavior because nucleo prefers matches at the
        // end of the haystack, so the leafiest part of the candidate.
        //
        // Multi-atom queries (whitespace-separated) use the ancestor path
        // for scoping. Rows whose entire match landed in an ancestor are
        // kept as context, with empty positions and zero score, so
        // descendants of a matched container surface alongside it. The
        // picker's score-based auto-select skips them so they never steal
        // focus from a row with real highlights.
        let single_atom = !query.contains(char::is_whitespace);
        matches.retain_mut(|string_match| {
            let leaf_offset = self.leaf_offsets[string_match.candidate_id];
            let total = string_match.positions.len();
            string_match.positions.retain(|position| *position >= leaf_offset);
            let kept = string_match.positions.len();
            if single_atom && kept != total {
                return false;
            }
            if kept == 0 {
                string_match.score = 0.0;
            }
            for position in &mut string_match.positions {
                *position -= leaf_offset;
            }
            string_match.string.clone_from(&self.items[string_match.candidate_id].text);
            true
        });

        expand_tree(|i| self.items[i].depth, matches)
    }
}

pub fn highlight_ranges_from_text(
    text: &str,
    language: &Arc<Language>,
    syntax_theme: &SyntaxTheme,
) -> Vec<(Range<usize>, HighlightStyle)> {
    language
        .highlight_text(text, 0..text.len())
        .filter_map(|(range, highlight_id)| Some((range, *syntax_theme.get(highlight_id)?)))
        .collect()
}

/// Interleaves synthetic [`OutlineSearchEntry::Ancestor`] rows before each match so callers
/// can render the parent chain as tree context above the match.
///
/// `matches` must be sorted ascending by `candidate_id` (which is what
/// [`Outline::search`] produces), this is so that we preserve the tree
/// structure of the outline. `depth_at` returns the tree depth for the item at
/// a given candidate index. Ancestors that already appear earlier in the output
/// either as their own match or as an ancestor of an earlier match, are not
/// duplicated.
fn expand_tree(depth_at: impl Fn(usize) -> usize, matches: Vec<StringMatch>) -> Vec<OutlineSearchEntry> {
    let mut out = Vec::with_capacity(matches.len());
    let mut prev_item_ix = 0;
    for string_match in matches {
        let insertion_ix = out.len();
        let mut cur_depth = depth_at(string_match.candidate_id);
        for ix in (prev_item_ix..string_match.candidate_id).rev() {
            if cur_depth == 0 {
                break;
            }
            if depth_at(ix) == cur_depth - 1 {
                out.insert(insertion_ix, OutlineSearchEntry::Ancestor { candidate_id: ix });
                cur_depth -= 1;
            }
        }
        prev_item_ix = string_match.candidate_id + 1;
        out.push(OutlineSearchEntry::Match(string_match));
    }
    out
}

#[cfg(test)]
mod tests {
    use rope::Point;
    use text::Buffer as TextBuffer;
    use text::BufferId;

    use super::OutlineItem;

    #[test]
    fn to_point_converts_every_range() {
        let buffer = TextBuffer::new(BufferId::new(1).unwrap(), "fn a() {\n    b\n}\n");
        let buffer = buffer.snapshot();
        let item = OutlineItem {
            depth: 1,
            range: 0..16,
            selection_range: 3..4,
            source_range_for_text: 0..6,
            text: "fn a".into(),
            highlight_ranges: Vec::new(),
            name_ranges: Vec::new(),
            body_range: Some(7..16),
            annotation_range: None,
        };

        let item = item.to_point(buffer);
        assert_eq!(item.depth, 1);
        assert_eq!(item.range, Point::new(0, 0)..Point::new(2, 1));
        assert_eq!(item.selection_range, Point::new(0, 3)..Point::new(0, 4));
        assert_eq!(item.source_range_for_text, Point::new(0, 0)..Point::new(0, 6));
        assert_eq!(item.body_range, Some(Point::new(0, 7)..Point::new(2, 1)));
        assert_eq!(item.annotation_range, None);
    }
}

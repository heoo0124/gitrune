//! Pure UI model for the Welcome screen (slice W1), ported behaviour-for-behaviour from the
//! Tauri reference so every rule is unit-testable without a window:
//!
//! * `src/ui/match.ts` — `fuzzyMatch` (substring → camel-hump/word-start → plain subsequence)
//!   and the "not scattered" path rule (`recent.ts:187-190`).
//! * `src/features/welcome/recent.ts` — `tildify`, `filterRecent` (name matches first, then
//!   compact path matches, recency order kept), `recentRows` (groups first in stored order,
//!   members under expanded groups, then ungrouped; any non-blank query → flat matches).
//! * `src/workbench/projectColor.ts` — `projectColorIndex` (fold `name.charCodeAt * 31`,
//!   `(|h| % 9) + 1`) and `projectInitials` (IDEA `AvatarUtils.initials`).
//! * `src/ui/List.tsx:65-105` — `listNavigate(pageSize 8)` keyboard steps.
//! * `src/features/vcs/clone.tsx` — `cloneDirName`, `joinPath`, `validateClone`,
//!   `parseCloneDepth`.
//! * `RecentList.tsx:167-177` — `relativeTime` (popup rows only; Welcome rows show none).

/// `src/ui/match.ts:6-13` — returns matched char indices (0-based, chars of the lowercased
/// text) or `None`.
pub fn fuzzy_match(text: &str, query: &str) -> Option<Vec<usize>> {
    if query.is_empty() {
        return Some(Vec::new());
    }
    let t = text.to_lowercase();
    let q = query.to_lowercase();
    if let Some(at) = t.find(&q) {
        return Some((0..q.chars().count()).map(|i| at + i).collect());
    }
    hump_match(text, &q).or_else(|| subsequence(&t, &q))
}

/// `src/ui/match.ts:24-30` — `isWordStart`: at 0, after `[\s_\-./\\:]`, or an uppercase letter
/// following a lowercase one (camel hump).
fn is_word_start(chars: &[char], i: usize) -> bool {
    if i == 0 {
        return true;
    }
    let prev = chars[i - 1];
    let c = chars[i];
    if prev.is_whitespace() || matches!(prev, '_' | '-' | '.' | '/' | '\\' | ':') {
        return true;
    }
    c.is_uppercase() && prev.is_lowercase()
}

/// `src/ui/match.ts:32-48` (`q` arrives lowercased, as the reference passes it).
fn hump_match(text: &str, q: &str) -> Option<Vec<usize>> {
    let chars: Vec<char> = text.chars().collect();
    let lower: Vec<char> = text.to_lowercase().chars().collect();
    let query: Vec<char> = q.chars().collect();
    let mut out: Vec<usize> = Vec::new();
    let mut qi = 0usize;
    let mut i = 0usize;
    while qi < query.len() && i < lower.len() {
        // Reference: qi === 0 ? (isWordStart(text, i) || i === 0)
        //                      : (out[out.length - 1] === i - 1 || isWordStart(text, i)).
        let ok = lower[i] == query[qi]
            && if qi == 0 { is_word_start(&chars, i) || i == 0 } else { out.last().is_some_and(|&last| last + 1 == i) || is_word_start(&chars, i) };
        if ok {
            out.push(i);
            qi += 1;
        }
        i += 1;
    }
    (qi == query.len()).then_some(out)
}

/// `src/ui/match.ts:50-60`.
fn subsequence(t: &str, q: &str) -> Option<Vec<usize>> {
    let lower: Vec<char> = t.chars().collect();
    let query: Vec<char> = q.chars().collect();
    let mut out = Vec::new();
    let mut qi = 0usize;
    for (i, c) in lower.iter().enumerate() {
        if qi < query.len() && *c == query[qi] {
            out.push(i);
            qi += 1;
        }
    }
    (qi == query.len()).then_some(out)
}

/// `src/features/welcome/recent.ts:143-148` — home replaced by `~` (whole path becomes `~` when
/// equal). Paths are compared in the reference's POSIX form (`/` separators).
pub fn tildify(path: &str, home: Option<&str>) -> String {
    let Some(home) = home.filter(|h| !h.is_empty() && *h != "/") else { return path.to_string() };
    let h = home.trim_end_matches('/');
    if path == h {
        return "~".into();
    }
    if path.starts_with(&format!("{h}/")) {
        return format!("~{}", &path[h.len()..]);
    }
    path.to_string()
}

/// `src/features/welcome/recent.ts:186-190` — very scattered subsequence matches over long
/// paths are noise.
pub fn is_compact_match(indices: &[usize]) -> bool {
    if indices.len() < 2 {
        return true;
    }
    indices[indices.len() - 1] - indices[0] < indices.len() * 6
}

/// One recent project as the Welcome list sees it (`recent.ts:150-157`).
#[derive(Clone, Debug)]
pub struct RecentMatch {
    pub path: String,
    pub name: String,
    pub opened_at_ms: f64,
    pub branch: Option<String>,
    pub name_match: Option<Vec<usize>>,
    pub path_match: Option<Vec<usize>>,
    pub display_path: String,
}

/// `recent.ts:163-184`: empty query returns everything (no match marks); otherwise name
/// matches first, then compact path matches, each group in recency order.
pub fn filter_recent(projects: &[(String, String, f64, Option<String>)], query: &str, home: Option<&str>) -> Vec<RecentMatch> {
    let mut all: Vec<RecentMatch> = projects
        .iter()
        .map(|(path, name, opened, branch)| RecentMatch {
            path: path.clone(),
            name: name.clone(),
            opened_at_ms: *opened,
            branch: branch.clone(),
            name_match: None,
            path_match: None,
            display_path: tildify(path, home),
        })
        .collect();
    let q = query.trim();
    if q.is_empty() {
        return all;
    }
    let mut by_name = Vec::new();
    let mut by_path = Vec::new();
    for m in all.drain(..) {
        if let Some(name) = fuzzy_match(&m.name, q) {
            by_name.push(RecentMatch { name_match: Some(name), ..m });
            continue;
        }
        if let Some(path) = fuzzy_match(&m.display_path, q) {
            if is_compact_match(&path) {
                by_path.push(RecentMatch { path_match: Some(path), ..m });
            }
        }
    }
    by_name.extend(by_path);
    by_name
}

/// A row of the list (`recent.ts:251-253`).
#[derive(Clone, Debug)]
pub enum RecentRow {
    Group { name: String, count: usize, expanded: bool },
    Project { m: RecentMatch, in_group: bool },
}

/// `recent.ts:259-276`: without a query, groups first in stored order (members directly under
/// expanded ones), then ungrouped; while searching, flat matches only.
pub fn recent_rows(
    projects: &[(String, String, f64, Option<String>)],
    groups: &[(String, Vec<String>, bool)],
    query: &str,
    home: Option<&str>,
) -> Vec<RecentRow> {
    let matches = filter_recent(projects, query, home);
    if !query.trim().is_empty() || groups.is_empty() {
        return matches.into_iter().map(|m| RecentRow::Project { m, in_group: false }).collect();
    }
    let mut rows = Vec::new();
    let mut grouped = std::collections::HashSet::new();
    for (name, paths, expanded) in groups {
        let members: Vec<&RecentMatch> = matches.iter().filter(|m| paths.iter().any(|p| p == &m.path)).collect();
        for m in &members {
            grouped.insert(m.path.clone());
        }
        rows.push(RecentRow::Group { name: name.clone(), count: members.len(), expanded: *expanded });
        if *expanded {
            rows.extend(members.into_iter().cloned().map(|m| RecentRow::Project { m, in_group: true }));
        }
    }
    for m in matches {
        if !grouped.contains(&m.path) {
            rows.push(RecentRow::Project { m, in_group: false });
        }
    }
    rows
}

/// `src/workbench/projectColor.ts:10-14`: JS `charCodeAt * 31` folded i32.
pub fn project_color_index(name: &str) -> usize {
    let mut h: i32 = 0;
    for c in name.chars() {
        // JS charCodeAt is UTF-16 code units; hash them for an identical fold.
        let mut buf = [0u16; 2];
        for u in c.encode_utf16(&mut buf) {
            h = h.wrapping_mul(31).wrapping_add(i32::from(*u));
        }
    }
    (h.abs() % 9) as usize + 1
}

/// `projectColor.ts:21-39` — two camel-case capitals, else first letters of first+last word,
/// else one letter, else `?`.
pub fn project_initials(name: &str) -> String {
    let text = name.trim();
    let camel = camel_initials(text);
    if camel.chars().count() == 2 {
        return camel;
    }
    for separators in [" ", ",", "-", "_", ".", "`'\""] {
        let words: Vec<&str> = text.split(|c| separators.contains(c)).filter(|w| !w.is_empty()).collect();
        if words.len() >= 2 {
            let first = words[0].chars().next().unwrap_or('?');
            let last = words.last().and_then(|w| w.chars().next()).unwrap_or('?');
            return format!("{first}{last}").to_uppercase();
        }
    }
    if !camel.is_empty() { camel } else { "?".into() }
}

/// `projectColor.ts:40-49`: first letter plus the next capital of the leading word.
fn camel_initials(text: &str) -> String {
    let word: String = text
        .chars()
        .skip_while(|c| !(c.is_alphabetic()))
        .take_while(|c| c.is_alphanumeric())
        .collect();
    let mut it = word.chars();
    let Some(first) = it.next() else { return String::new() };
    match it.find(|c| !c.is_lowercase()) {
        Some(capital) => format!("{first}{capital}").to_uppercase(),
        None => first.to_uppercase().to_string(),
    }
}

/// `RecentList.tsx:167-177`: the popup row timestamp ("just now" / "Nh ago" / "Nd ago" / date).
pub fn relative_time(ms: f64, now_ms: f64) -> Option<String> {
    if ms == 0.0 {
        return None;
    }
    let diff = now_ms - ms;
    let min = 60_000.0;
    let hour = 60.0 * min;
    let day = 24.0 * hour;
    if diff < hour {
        return Some("just now".into());
    }
    if diff < day {
        return Some(format!("{}h ago", (diff / hour).round() as i64));
    }
    if diff < 30.0 * day {
        return Some(format!("{}d ago", (diff / day).round() as i64));
    }
    // toLocaleDateString(): approximate with the civil date (UTC day).
    let days = (ms / 86_400_000.0).floor() as i64;
    let (y, m, d) = civil_from_days(days);
    Some(format!("{y}/{m:02}/{d:02}"))
}

/// Howard Hinnant's `civil_from_days` (days since Unix epoch, UTC).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m as u32, d as u32)
}

/// `src/ui/List.tsx:65-105` with `pageSize 8` (ProjectsPage.tsx:245): the index the list key
/// selects, or `None` when the key is not a navigation key.
pub fn list_navigate(key: &str, at: usize, len: usize, page_size: usize) -> Option<usize> {
    if len == 0 {
        return Some(0);
    }
    let last = len - 1;
    Some(match key {
        "ArrowUp" => at.saturating_sub(1),
        "ArrowDown" => (at + 1).min(last),
        "Home" => 0,
        "End" => last,
        "PageUp" => at.saturating_sub(page_size),
        "PageDown" => (at + page_size).min(last),
        _ => return None,
    })
}

/// `clone.tsx:19-31`: the folder name git would pick for `url`.
pub fn clone_dir_name(url: &str) -> String {
    let mut u = url.trim();
    if let Some(i) = u.find(['?', '#']) {
        u = &u[..i];
    }
    let u = u.trim_end_matches(['/', '\\']);
    let u = if u.len() >= 4 && u.to_lowercase().ends_with(".git") { &u[..u.len() - 4] } else { u };
    let u = u.trim_end_matches(['/', '\\']);
    let name = u.split(['/', '\\', ':']).filter(|s| !s.is_empty()).next_back().unwrap_or("");
    let mut out: String = name
        .chars()
        .map(|c| if c.is_alphanumeric() || matches!(c, '.' | '-' | '_') { c } else { '-' })
        .collect();
    while out.starts_with('.') || out.starts_with('-') {
        out.remove(0);
    }
    out
}

/// `clone.tsx:34-37`.
pub fn join_path(parent: &str, name: &str) -> String {
    if parent.is_empty() {
        return name.to_string();
    }
    if name.is_empty() {
        return parent.to_string();
    }
    format!("{}/{}", parent.trim_end_matches(['/', '\\']), name)
}

/// `clone.tsx:40-49`: the validation hint, `None` when the form can be submitted.
pub fn validate_clone(url: &str, dir: &str) -> Option<&'static str> {
    let u = url.trim();
    if u.is_empty() {
        return Some("Enter a repository URL");
    }
    if u.chars().any(char::is_whitespace) {
        return Some("The URL must not contain spaces");
    }
    if u.starts_with('-') {
        return Some("Invalid repository URL");
    }
    if dir.trim().is_empty() {
        return Some("Choose a directory");
    }
    let d = dir.trim();
    let absolute = d.starts_with('/') || (d.as_bytes().first().is_some_and(|b| b.is_ascii_alphabetic()) && d.as_bytes().get(1) == Some(&b':'));
    if !absolute {
        return Some("The directory must be an absolute path");
    }
    None
}

/// `clone.tsx:52-57`.
pub fn parse_clone_depth(value: &str) -> Option<u32> {
    let text = value.trim();
    if text.is_empty() || !text.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let depth: i64 = text.parse().ok()?;
    (depth > 0 && depth <= 4_294_967_295).then_some(depth as u32)
}

/// `recent.ts:212-216`: why a group name is not usable (trimmed input vs existing names).
pub fn group_name_error(value: &str, existing: &[String], current: Option<&str>) -> Option<String> {
    let name = value.trim();
    if name.is_empty() {
        return Some("Enter a group name".into());
    }
    if Some(name) != current && existing.iter().any(|g| g == name) {
        return Some(format!("A group named '{name}' already exists"));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fuzzy_prefers_substring_then_hump_then_subsequence() {
        assert_eq!(fuzzy_match("acme-api", "cme"), Some(vec![1, 2, 3]));
        // word starts: 'a' of acme and 'p' of py
        assert_eq!(fuzzy_match("acme-py", "ap"), Some(vec![0, 5]));
        // loose subsequence still matches
        assert_eq!(fuzzy_match("acme", "ae").is_some(), true);
        assert_eq!(fuzzy_match("acme", "zz"), None);
        // camel hump
        assert_eq!(fuzzy_match("MyProject", "mp"), Some(vec![0, 2]));
    }

    #[test]
    fn compact_match_rejects_scattered() {
        assert!(is_compact_match(&[0, 3]));
        assert!(!is_compact_match(&[0, 100]));
        assert!(is_compact_match(&[7]));
    }

    #[test]
    fn tildify_shortens_home() {
        assert_eq!(tildify("C:/Users/dev/dev/acme", Some("C:/Users/dev")), "~/dev/acme");
        assert_eq!(tildify("C:/Users/dev", Some("C:/Users/dev/")), "~");
        assert_eq!(tildify("D:/other", Some("C:/Users/dev")), "D:/other");
        assert_eq!(tildify("/a/b", None), "/a/b");
    }

    #[test]
    fn filter_orders_name_matches_before_path_matches() {
        let projects = vec![
            ("/home/dev/alpha".to_string(), "alpha".to_string(), 3.0, None),
            ("/home/dev/tools/alpha-cli".to_string(), "alpha-cli".to_string(), 2.0, None),
            ("/home/dev/misc".to_string(), "misc".to_string(), 1.0, None),
        ];
        let m = filter_recent(&projects, "alpha", None);
        assert_eq!(m.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), vec!["alpha", "alpha-cli"]);
        assert!(m[0].name_match.is_some());
        // empty query: everything, recency order kept, no marks
        let all = filter_recent(&projects, "   ", None);
        assert_eq!(all.len(), 3);
        assert!(all.iter().all(|x| x.name_match.is_none() && x.path_match.is_none()));
    }

    #[test]
    fn rows_groups_first_then_ungrouped_collapsed_hides_members() {
        let projects = vec![
            ("/p/a".to_string(), "a".to_string(), 3.0, None),
            ("/p/b".to_string(), "b".to_string(), 2.0, None),
            ("/p/c".to_string(), "c".to_string(), 1.0, None),
        ];
        let groups = vec![("Work".to_string(), vec!["/p/b".to_string()], false)];
        let rows = recent_rows(&projects, &groups, "", None);
        match &rows[0] {
            RecentRow::Group { name, count, expanded } => {
                assert_eq!(name, "Work");
                assert_eq!(*count, 1);
                assert!(!expanded);
            }
            _ => panic!("group row first"),
        }
        // collapsed group: only a, c below, in order.
        assert_eq!(rows.len(), 3);
        let open = vec![("Work".to_string(), vec!["/p/b".to_string()], true)];
        let rows = recent_rows(&projects, &open, "", None);
        assert_eq!(rows.len(), 4);
        assert!(matches!(&rows[1], RecentRow::Project { m, in_group: true } if m.name == "b"));
        // a query flattens the groups.
        let rows = recent_rows(&projects, &open, "b", None);
        assert_eq!(rows.len(), 1);
        assert!(matches!(&rows[0], RecentRow::Project { m, in_group: false } if m.name == "b"));
    }

    #[test]
    fn project_color_is_deterministic_and_in_range() {
        for name in ["gitrune", "OpenIDEA", "py-demo", "a", "", "ünïcödé"] {
            let i = project_color_index(name);
            assert!((1..=9).contains(&i), "{name} -> {i}");
        }
        assert_eq!(project_color_index("gitrune"), project_color_index("gitrune"));
    }

    #[test]
    fn initials_follow_avatar_utils() {
        assert_eq!(project_initials("py-demo"), "PD");
        assert_eq!(project_initials("MyProject"), "MP");
        assert_eq!(project_initials("idea"), "I");
        assert_eq!(project_initials(""), "?");
    }

    #[test]
    fn relative_time_buckets() {
        let now = 1_700_000_000_000.0;
        assert_eq!(relative_time(now - 30_000.0, now).as_deref(), Some("just now"));
        assert_eq!(relative_time(now - 3_600_000.0 * 2.0, now).as_deref(), Some("2h ago"));
        assert_eq!(relative_time(now - 86_400_000.0 * 5.0, now).as_deref(), Some("5d ago"));
        assert_eq!(relative_time(0.0, now), None);
    }

    #[test]
    fn list_navigate_clamps_at_ends() {
        assert_eq!(list_navigate("ArrowUp", 0, 5, 8), Some(0));
        assert_eq!(list_navigate("ArrowDown", 4, 5, 8), Some(4));
        assert_eq!(list_navigate("PageDown", 1, 20, 8), Some(9));
        assert_eq!(list_navigate("End", 1, 20, 8), Some(19));
        assert_eq!(list_navigate("x", 1, 20, 8), None);
    }

    #[test]
    fn clone_dir_name_rules() {
        assert_eq!(clone_dir_name("https://github.com/user/repository.git"), "repository");
        assert_eq!(clone_dir_name("git@github.com:openidea/app"), "app");
        assert_eq!(clone_dir_name("https://h/o/repo?x=1"), "repo");
        assert_eq!(clone_dir_name("https://h/o/weird~name/"), "weird-name");
        assert_eq!(clone_dir_name("  "), "");
    }

    #[test]
    fn validate_clone_messages() {
        assert_eq!(validate_clone("", "/tmp/x"), Some("Enter a repository URL"));
        assert_eq!(validate_clone("a b", "/tmp/x"), Some("The URL must not contain spaces"));
        assert_eq!(validate_clone("-x", "/tmp/x"), Some("Invalid repository URL"));
        assert_eq!(validate_clone("https://a/b", "  "), Some("Choose a directory"));
        assert_eq!(validate_clone("https://a/b", "relative/path"), Some("The directory must be an absolute path"));
        assert_eq!(validate_clone("https://a/b", "/tmp/b"), None);
        assert_eq!(validate_clone("https://a/b", "C:/tmp/b"), None);
    }

    #[test]
    fn parse_depth_rules() {
        assert_eq!(parse_clone_depth("1"), Some(1));
        assert_eq!(parse_clone_depth("0"), None);
        assert_eq!(parse_clone_depth("x"), None);
        assert_eq!(parse_clone_depth(""), None);
    }

    #[test]
    fn group_name_validation() {
        let existing = vec!["Work".to_string()];
        assert!(group_name_error("", &existing, None).is_some());
        assert!(group_name_error(" Work ", &existing, None).is_some());
        assert!(group_name_error("Work", &existing, Some("Work")).is_none());
        assert!(group_name_error("Oss", &existing, None).is_none());
    }
}

//! An outline from the document's printed table of contents, for PDFs
//! without bookmarks (talkingtext fork).
//!
//! The TOC is found among the first pages (a "Contents" title, in several
//! languages, or a page of TOC-like lines), its entries are parsed ("3 Title
//! …… 45", "Chapter 3 Title 45", "3.2: Title", run-together LibreTexts-style
//! entries without page numbers), and each entry is located in the body: the
//! first line after the TOC, in book order, whose text starts with the entry's
//! title. Entries with a printed page number that cannot be found by title
//! are placed by the printed-to-physical page offset the found ones agree on.
//!
//! The result has the shape of `stages::outline` (bookmarks), so a caller can
//! use it wherever bookmarks would go: heading classification, chapters.

use crate::stages::InternalLink;
use crate::types::{OutlineTarget, ParsedPage};

/// Where a TOC may start: the first pages of the document.
const SCAN_PAGES: usize = 40;
/// How far after the previous entry an entry's page is looked for.
const SEARCH_WINDOW: usize = 200;
/// Fewer located entries than this: no outline.
const MIN_LOCATED: usize = 3;

const TOC_TITLES: &[&str] = &[
    "contents",
    "table of contents",
    "brief contents",
    "contents at a glance",
    "indice",
    "índice",
    "contenido",
    "contenidos",
    "indice general",
    "índice general",
    "sumario",
    "sumário",
    "inhalt",
    "inhaltsverzeichnis",
    "sommaire",
    "table des matières",
    "table des matieres",
    "indice generale",
    "spis treści",
    "inhoud",
    "inhoudsopgave",
    "目录",
    "目次",
    "차례",
    "목차",
];

#[derive(Debug, Clone, PartialEq)]
struct Entry {
    level: u8,
    /// As printed, number included ("3.2: Title").
    title: String,
    /// What a body line must start with (normalized).
    key: String,
    /// Shorter key without the number, for headings that drop it.
    key_bare: String,
    printed: Option<i32>,
    /// Where the entry's link goes: (page index, y in PDF user space).
    link: Option<(usize, Option<f32>)>,
}

fn norm(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

fn is_toc_title(text: &str) -> bool {
    let t = text.trim().trim_end_matches(':').trim().to_lowercase();
    TOC_TITLES.contains(&t.as_str())
}

const KEYWORDS: &[&str] = &[
    "chapter", "chapitre", "capítulo", "capitulo", "kapitel", "unit", "unidad", "lesson", "part", "parte", "teil",
];

/// A section number at the start of `s`: "3", "3.2", "3.2.1" (≤ 3 digits per part, ≤ 4 parts).
fn section_number(s: &str) -> Option<&str> {
    let mut end = 0;
    let mut parts = 0;
    let b = s.as_bytes();
    loop {
        let start = end;
        while end < b.len() && b[end].is_ascii_digit() && end - start < 4 {
            end += 1;
        }
        if end == start || end - start > 3 {
            return if parts > 0 { Some(&s[..start - 1]) } else { None };
        }
        parts += 1;
        if parts < 4 && end + 1 < b.len() && b[end] == b'.' && b[end + 1].is_ascii_digit() {
            end += 1;
            continue;
        }
        return Some(&s[..end]);
    }
}

fn roman(s: &str) -> Option<&str> {
    let n = s.chars().take_while(|c| "ivxlcIVXLC".contains(*c)).count();
    (n > 0 && n <= 7).then(|| &s[..n])
}

/// "1.1: A 1.2: B" → ["1.1: A", "1.2: B"]: LibreTexts runs entries together.
fn split_run_together(line: &str) -> Vec<String> {
    let mut cuts = vec![0];
    for (i, ch) in line.char_indices() {
        if i == 0 || !ch.is_ascii_digit() || !line[..i].ends_with(char::is_whitespace) {
            continue;
        }
        if let Some(n) = section_number(&line[i..]) {
            if line[i + n.len()..].starts_with(": ") {
                cuts.push(i);
            }
        }
    }
    cuts.push(line.len());
    cuts.windows(2).map(|w| line[w[0]..w[1]].trim().to_string()).filter(|s| !s.is_empty()).collect()
}

fn parse_entry(text: &str) -> Option<Entry> {
    let text = text.trim();
    if text.len() < 3 || text.len() > 200 || is_toc_title(text) {
        return None;
    }
    let mut rest = text;
    // Keyword ("Chapter 3 …").
    let lower = rest.to_lowercase();
    let kw = KEYWORDS.iter().find(|k| {
        lower.starts_with(*k) && lower[k.len()..].starts_with(char::is_whitespace)
    });
    let kw_text = kw.map(|k| &text[..k.len()]);
    if let Some(k) = kw {
        rest = rest[k.len()..].trim_start();
    }
    // Number: arabic always, roman only after a keyword ("Part IV").
    let num = section_number(rest).or_else(|| kw.and_then(|_| roman(rest)));
    let numbered = num.is_some_and(|n| n.starts_with(|c: char| c.is_ascii_digit()));
    if let Some(n) = num {
        rest = &rest[n.len()..];
    }
    // "1.E: Exercises", "2.S: Summary" (LibreTexts end-of-chapter sections): one level down.
    let lettered = numbered && {
        let b = rest.as_bytes();
        b.len() >= 3 && b[0] == b'.' && b[1].is_ascii_alphabetic() && b[2] == b':'
    };
    if lettered {
        let n = num.unwrap_or("");
        let title = rest[3..].trim();
        if norm(title).len() < 3 {
            return None;
        }
        let t = format!("{n}.{}: {title}", &rest[1..2]);
        return Some(Entry { level: n.split('.').count() as u8 + 1, key: norm(&t), key_bare: norm(title), title: t, printed: None, link: None });
    }
    let sep = if rest.starts_with([':', '.']) { &rest[..1] } else { "" };
    rest = rest[sep.len()..].trim_start();
    if num.is_some() && sep.is_empty() && !rest.starts_with(char::is_alphabetic) && kw.is_none() {
        return None;
    }
    // Trailing printed page: digits after leaders or a space.
    let trimmed = rest.trim_end();
    let digits = trimmed.chars().rev().take_while(|c| c.is_ascii_digit()).count();
    let mut printed = None;
    let mut title = trimmed;
    if digits > 0 && digits <= 4 && digits < trimmed.len() {
        let before = &trimmed[..trimmed.len() - digits];
        if before.ends_with(|c: char| c.is_whitespace() || matches!(c, '.' | '·' | '…' | '_')) {
            printed = trimmed[trimmed.len() - digits..].parse::<i32>().ok();
            title = before.trim_end_matches(|c: char| c.is_whitespace() || matches!(c, '.' | '·' | '…' | '_'));
        }
    }
    if !title.chars().any(char::is_alphabetic) || norm(title).len() < 3 {
        return None;
    }
    // A numbered entry, a keyword entry, or an unnumbered one with a page number:
    // ordinary prose on a TOC page is none of these.
    if !numbered && kw.is_none() && printed.is_none() {
        return None;
    }
    let level = if kw.is_some() { 1 } else { num.filter(|_| numbered).map(|n| n.split('.').count() as u8).unwrap_or(1) };
    let lead = match (kw_text, num) {
        (Some(k), Some(n)) => format!("{k} {n}{sep} "),
        (Some(k), None) => format!("{k} "),
        (None, Some(n)) if numbered => format!("{n}{sep} "),
        _ => String::new(),
    };
    let printed_title = format!("{lead}{title}");
    Some(Entry {
        level,
        key: norm(&printed_title),
        key_bare: norm(title),
        title: printed_title.trim().to_string(),
        printed,
        link: None,
    })
}

/// The TOC's pages (0-based indexes) and entries, or `None`. An entry under an
/// internal link on its TOC page takes the link's destination; a line holding
/// several entries (run together) takes its links left to right.
fn find_toc(pages: &[ParsedPage], links: &[InternalLink]) -> Option<(usize, usize, Vec<Entry>)> {
    let scan = pages.len().min(SCAN_PAGES);
    let start = (0..scan).find(|&i| pages[i].projected_lines.iter().any(|l| is_toc_title(&l.text)))?;
    let mut entries = Vec::new();
    let mut end = start;
    for (i, page) in pages.iter().enumerate().skip(start) {
        let page_links: Vec<&InternalLink> = links.iter().filter(|l| l.page_number == page.page_number).collect();
        let mut found = Vec::new();
        for line in &page.projected_lines {
            let mut line_entries: Vec<Entry> =
                split_run_together(&line.text).iter().filter_map(|part| parse_entry(part)).collect();
            if line_entries.is_empty() {
                continue;
            }
            let cy = line.bbox.y + line.bbox.height / 2.0;
            let mut on_line: Vec<&&InternalLink> = page_links
                .iter()
                .filter(|l| {
                    cy >= l.rect.y - 2.0
                        && cy <= l.rect.y + l.rect.height + 2.0
                        && l.rect.x < line.bbox.x + line.bbox.width
                        && l.rect.x + l.rect.width > line.bbox.x
                })
                .collect();
            on_line.sort_by(|a, b| a.rect.x.total_cmp(&b.rect.x));
            on_line.dedup_by(|a, b| a.dest_page_index == b.dest_page_index && (a.rect.x - b.rect.x).abs() < 1.0);
            if on_line.len() == line_entries.len() || (line_entries.len() == 1 && !on_line.is_empty()) {
                for (e, l) in line_entries.iter_mut().zip(on_line.iter()) {
                    if l.dest_page_index >= 0 {
                        e.link = Some((l.dest_page_index as usize, l.dest_y_pdf));
                    }
                }
            }
            found.extend(line_entries);
        }
        // The TOC runs while its pages continue it (at least 2 entries, mostly
        // new ones: a chapter's opening page lists entries the TOC already has),
        // across a single page that does not.
        let seen: std::collections::HashSet<&str> = entries.iter().map(|e: &Entry| e.key.as_str()).collect();
        let continues = |_: &ParsedPage, found: &[Entry]| {
            let new = found.iter().filter(|e| !seen.contains(e.key.as_str())).count();
            found.len() >= 2 && new * 2 > found.len()
        };
        if i > start && !continues(page, &found) {
            let next_continues = pages.get(i + 1).is_some_and(|n| {
                let f: Vec<Entry> = n.projected_lines.iter().flat_map(|l| split_run_together(&l.text)).filter_map(|t| parse_entry(&t)).collect();
                continues(n, &f)
            });
            if next_continues {
                continue;
            }
            break;
        }
        entries.extend(found);
        end = i;
    }
    (entries.len() >= MIN_LOCATED).then_some((start, end, entries))
}

/// An outline from the printed TOC, or empty when there is none to trust.
pub(crate) fn outline_from_toc(pages: &[ParsedPage], links: &[InternalLink]) -> Vec<OutlineTarget> {
    let Some((_, toc_end, entries)) = find_toc(pages, links) else {
        return Vec::new();
    };
    // Normalized lines of each page, computed once. The search starts after the
    // TOC region (continuations included); pages after it that list contents
    // (a chapter's or part's opening page) are where entries start, so they count.
    let body: Vec<Vec<(String, f32)>> = pages
        .iter()
        .map(|p| p.projected_lines.iter().map(|l| (norm(&l.text), l.bbox.y)).collect())
        .collect();
    let matches = |line: &str, e: &Entry| {
        let k = if line.len() >= e.key.len() { &e.key } else { &e.key_bare };
        let k = &k[..k.char_indices().nth(40).map_or(k.len(), |(i, _)| i)];
        k.len() >= 4 && (line.starts_with(k) || (line.len() >= 12 && e.key.starts_with(line)))
    };
    // (entry, page, y: top-down viewport, y_pdf: PDF user space)
    let mut located: Vec<(usize, Option<usize>, Option<f32>, Option<f32>)> = Vec::new();
    let mut cursor = toc_end + 1;
    for (k, e) in entries.iter().enumerate() {
        // A link is exact: the PDF says where the entry goes.
        if let Some((p, y_pdf)) = e.link.filter(|(p, _)| *p < pages.len()) {
            located.push((k, Some(p), None, y_pdf.or(Some(pages[p].page_height))));
            cursor = cursor.max(p);
            continue;
        }
        let limit = pages.len().min(cursor + SEARCH_WINDOW);
        let hit = (cursor..limit).find_map(|p| body[p].iter().find(|(t, _)| matches(t, e)).map(|(_, y)| (p, *y)));
        match hit {
            Some((p, y)) => {
                located.push((k, Some(p), Some(y), None));
                cursor = p;
            }
            None => located.push((k, None, None, None)),
        }
    }
    // Unfound entries with a printed page: placed by the offset the found ones agree on.
    let mut offsets: Vec<i32> = located
        .iter()
        .filter_map(|&(k, p, _, _)| Some(p? as i32 + 1 - entries[k].printed?))
        .collect();
    offsets.sort_unstable();
    let offset = (offsets.len() >= MIN_LOCATED).then(|| offsets[offsets.len() / 2]);
    let mut out = Vec::new();
    let mut last_page = 0usize;
    let mut found = 0usize;
    for (k, p, y, y_pdf) in located {
        let e = &entries[k];
        let page = p.or_else(|| {
            let phys = e.printed? + offset? - 1;
            (phys >= 0 && (phys as usize) < pages.len() && phys as usize >= last_page).then_some(phys as usize)
        });
        let Some(page) = page else { continue };
        last_page = page;
        let height = pages[page].page_height;
        if p.is_some() {
            found += 1;
        }
        out.push(OutlineTarget {
            level: e.level,
            title: e.title.clone(),
            page_index: page as i32,
            y_pdf: y_pdf.or(y.map(|y| height - y)),
        });
    }
    if found < MIN_LOCATED || found * 2 < entries.len().min(out.len().max(1)) {
        return Vec::new();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Rect;

    #[test]
    fn parses_entries() {
        let e = parse_entry("3.2 Projectile Motion ........ 158").unwrap();
        assert_eq!((e.level, e.title.as_str(), e.printed), (2, "3.2 Projectile Motion", Some(158)));
        let e = parse_entry("Chapter 4 Newton's Laws 201").unwrap();
        assert_eq!((e.level, e.printed), (1, Some(201)));
        assert_eq!(e.title, "Chapter 4 Newton's Laws");
        let e = parse_entry("1: What Is Marketing?").unwrap();
        assert_eq!((e.level, e.printed, e.key.as_str()), (1, None, "1whatismarketing"));
        let e = parse_entry("Preface ix").map(|e| e.printed);
        assert_eq!(e, None, "roman page numbers are not entries' pages");
        assert!(parse_entry("Introduction 7").is_some());
        let e = parse_entry("1.E: Exercises").unwrap();
        assert_eq!((e.level, e.title.as_str()), (2, "1.E: Exercises"));
        assert!(parse_entry("Some prose on the contents page without a number").is_none());
    }

    #[test]
    fn splits_libretexts_runs() {
        assert_eq!(
            split_run_together("1.1: Self Check- The Concept 1.2: Reading- Customers 1.10: Why It Matters"),
            vec!["1.1: Self Check- The Concept", "1.2: Reading- Customers", "1.10: Why It Matters"]
        );
    }

    fn page(n: usize, lines: &[&str]) -> ParsedPage {
        use crate::markdown_layout::test_helpers as th;
        let mut p = th::page(lines.iter().enumerate().map(|(i, t)| th::line(t, 50.0, 60.0 + 14.0 * i as f32, 12.0, 12.0)).collect());
        p.page_number = n;
        p
    }

    #[test]
    fn locates_entries_without_page_numbers() {
        let mut pages = vec![
            page(1, &["Principles of Marketing"]),
            page(2, &["TABLE OF CONTENTS", "1: What Is Marketing?", "1.1: Self Check- The Concept 1.2: Reading- Customers", "2: Marketing Function", "2.1: Reading- Value"]),
        ];
        let body: &[&[&str]] = &[
            &["1: What Is Marketing?", "Some text."],
            &["1.1: Self Check- The Concept", "text"],
            &["1.2: Reading- Customers", "text"],
            &["more text"],
            &["2: Marketing Function", "text"],
            &["2.1: Reading- Value", "text"],
        ];
        for (i, lines) in body.iter().enumerate() {
            pages.push(page(3 + i, lines));
        }
        let o = outline_from_toc(&pages, &[]);
        let got: Vec<(u8, &str, i32)> = o.iter().map(|t| (t.level, t.title.as_str(), t.page_index)).collect();
        assert_eq!(
            got,
            vec![
                (1, "1: What Is Marketing?", 2),
                (2, "1.1: Self Check- The Concept", 3),
                (2, "1.2: Reading- Customers", 4),
                (1, "2: Marketing Function", 6),
                (2, "2.1: Reading- Value", 7),
            ]
        );
    }

    #[test]
    fn links_win_over_title_search() {
        let mut pages = vec![page(1, &["Contents", "1 Alpha 3", "2 Beta 4", "3 Gamma 5"])];
        // Body headings differ from the TOC's wording: only the links can place them.
        for (i, t) in ["One: the first", "Two: the second", "Three: the third"].iter().enumerate() {
            pages.push(page(2 + i, &[t, "body"]));
        }
        let line_rect = |row: f32| Rect { x: 50.0, y: 60.0 + 14.0 * row, width: 80.0, height: 12.0 };
        let links: Vec<InternalLink> = (0..3)
            .map(|i| InternalLink { page_number: 1, rect: line_rect(1.0 + i as f32), dest_page_index: 1 + i, dest_y_pdf: Some(700.0) })
            .collect();
        let o = outline_from_toc(&pages, &links);
        let got: Vec<(&str, i32, Option<f32>)> = o.iter().map(|t| (t.title.as_str(), t.page_index, t.y_pdf)).collect();
        assert_eq!(got, vec![("1 Alpha", 1, Some(700.0)), ("2 Beta", 2, Some(700.0)), ("3 Gamma", 3, Some(700.0))]);
    }

    #[test]
    fn a_toc_continuation_page_is_not_the_body() {
        // TOC on pages 2–4, with a sparse page between; the entries must be placed in the body (pages 5+).
        let mut pages = vec![
            page(1, &["A Book"]),
            page(2, &["Contents", "1: Alpha", "1.1: One", "1.2: Two", "1.3: Three"]),
            page(3, &["(continued)"]),
            page(4, &["2: Beta", "2.1: Four", "2.2: Five", "2.3: Six"]),
        ];
        for (i, t) in ["1: Alpha", "1.1: One", "1.2: Two", "1.3: Three", "2: Beta", "2.1: Four", "2.2: Five", "2.3: Six"].iter().enumerate() {
            pages.push(page(5 + i, &[t, "body text"]));
        }
        let o = outline_from_toc(&pages, &[]);
        let got: Vec<(&str, i32)> = o.iter().map(|t| (t.title.as_str(), t.page_index)).collect();
        assert_eq!(got.len(), 8);
        assert!(got.iter().all(|(_, p)| *p >= 4), "{got:?}");
        assert_eq!(got[4], ("2: Beta", 8));
    }

    #[test]
    fn a_chapter_opener_after_the_toc_is_not_a_continuation() {
        // Chapter 1 opens right after the TOC with a list of its sections (entries the TOC has).
        let mut pages = vec![
            page(1, &["Contents", "1: Alpha", "1.1: One", "1.2: Two", "2: Beta", "2.1: Three", "2.2: Four"]),
            page(2, &["1: Alpha", "1.1: One", "1.2: Two"]),
        ];
        for t in ["1.1: One", "1.2: Two", "2: Beta", "2.1: Three", "2.2: Four"] {
            let n = pages.len() + 1;
            pages.push(page(n, &[t, "body text"]));
        }
        let o = outline_from_toc(&pages, &[]);
        assert_eq!(o.first().map(|t| (t.title.as_str(), t.page_index)), Some(("1: Alpha", 1)));
        assert_eq!(o.iter().find(|t| t.title == "2: Beta").map(|t| t.page_index), Some(4));
    }

    #[test]
    fn no_toc_no_outline() {
        let pages: Vec<ParsedPage> = (1..20).map(|i| page(i, &["Body text", "more"])).collect();
        assert!(outline_from_toc(&pages, &[]).is_empty());
    }
}

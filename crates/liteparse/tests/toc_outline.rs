//! The outline built from a printed table of contents (talkingtext fork),
//! on synthetic books without bookmarks (integration_tests_data/generate_toc_fixtures.py).

use liteparse::stages::{self, Library};
use liteparse::types::PdfInput;
use liteparse::{LiteParse, LiteParseConfig, OutputFormat};

fn outline_of(bytes: &[u8]) -> Vec<(String, i32)> {
    let lp = LiteParse::new(LiteParseConfig { output_format: OutputFormat::Markdown, quiet: true, ..LiteParseConfig::default() });
    let lib = Library::init();
    let pdf = PdfInput::Bytes(bytes.to_vec());
    let doc = stages::open(&lib, &pdf, None, &[]).expect("open");
    assert!(stages::outline(&doc).is_empty(), "the fixtures have no bookmarks");
    let links = stages::internal_links(&doc, 40);
    let extracted = stages::extract(&doc, &lp.extract_request(None, usize::MAX)).expect("extract");
    let parsed = stages::project_for_markdown(extracted.pages);
    stages::outline_from_toc(&parsed, &links).into_iter().map(|o| (o.title, o.page_index)).collect()
}

#[test]
fn linked_toc_entries_go_where_their_links_point() {
    // The body headings are worded differently from the TOC: only the links place them.
    let got = outline_of(include_bytes!("fixtures/toc/toc_links.pdf"));
    let want: Vec<(String, i32)> = ["1 Measurement", "2 Vectors", "3 Motion", "4 Forces", "5 Energy"]
        .iter()
        .enumerate()
        .map(|(i, t)| (t.to_string(), 2 + 2 * i as i32))
        .collect();
    assert_eq!(got, want);
}

#[test]
fn printed_toc_entries_are_found_in_the_body() {
    // Printed page numbers run 4 behind the physical ones; dot leaders between title and number.
    let got = outline_of(include_bytes!("fixtures/toc/toc_printed.pdf"));
    let want: Vec<(String, i32)> = ["Measurement", "Vectors", "Motion", "Forces", "Energy"]
        .iter()
        .enumerate()
        .map(|(i, t)| (format!("Chapter {} {t}", i + 1), 4 + 3 * i as i32))
        .collect();
    assert_eq!(got, want);
}

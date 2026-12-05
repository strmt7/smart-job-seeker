//! Apply one exact, reviewed text replacement within a DOCX body, header or footer paragraph.
//! Text spanning Word runs is supported. Aligned text keeps its original style.
//! Changed text uses the first affected run's style. Insertions use an adjacent run.
use quick_xml::{events::Event, name::ResolveResult, NsReader};
use std::{
    collections::BTreeMap,
    io::{Cursor, Write},
    ops::Range,
};

struct Node {
    start: usize,
    end: usize,
    tag_start: usize,
    tag_end: usize,
    text: String,
}
fn is_inline_boundary(name: &[u8]) -> bool {
    matches!(
        name,
        b"tab"
            | b"br"
            | b"cr"
            | b"drawing"
            | b"pict"
            | b"object"
            | b"hyperlink"
            | b"fldSimple"
            | b"fldChar"
            | b"instrText"
            | b"footnoteReference"
            | b"endnoteReference"
            | b"commentReference"
            | b"sym"
    )
}
fn parse_blocks(xml: &[u8]) -> Result<Vec<Vec<Node>>, String> {
    let mut reader = NsReader::from_reader(xml);
    let mut stack: Vec<Vec<Node>> = Vec::new();
    let mut blocks = Vec::new();
    let mut active: Option<(usize, usize, usize)> = None;
    let mut removed_revision_depth = 0usize;
    loop {
        let before = reader.buffer_position() as usize;
        let (namespace, event) = reader
            .read_resolved_event()
            .map_err(|_| "Malformed DOCX body")?;
        let word = matches!(namespace, ResolveResult::Bound(ns) if
            ns.as_ref().as_bytes() == b"http://schemas.openxmlformats.org/wordprocessingml/2006/main"
            || ns.as_ref().as_bytes() == b"http://purl.oclc.org/ooxml/wordprocessingml/main");
        let after = reader.buffer_position() as usize;
        if removed_revision_depth > 0 {
            match event {
                Event::Start(_) => removed_revision_depth += 1,
                Event::End(_) => removed_revision_depth -= 1,
                Event::Eof => return Err("Unclosed removed DOCX revision".into()),
                _ => {}
            }
            continue;
        }
        if word
            && matches!(&event, Event::Start(e) if matches!(e.local_name().as_ref().as_bytes(), b"del" | b"moveFrom"))
        {
            if active.is_some() {
                return Err("Invalid DOCX revision inside text".into());
            }
            if let Some(current) = stack.last_mut() {
                if !current.is_empty() {
                    blocks.push(std::mem::take(current));
                }
            }
            removed_revision_depth = 1;
            continue;
        }
        match event {
            Event::DocType(_) => return Err("DOCX document types are unsupported".into()),
            Event::Start(ref e) if word && e.local_name().as_ref().as_bytes() == b"p" => {
                if let Some(parent) = stack.last_mut() {
                    if !parent.is_empty() {
                        blocks.push(std::mem::take(parent));
                    }
                }
                stack.push(Vec::new());
            }
            Event::End(ref e) if word && e.local_name().as_ref().as_bytes() == b"p" => {
                if active.is_some() {
                    return Err("Invalid DOCX text structure".into());
                }
                let group = stack.pop().ok_or("Malformed DOCX paragraph")?;
                if !group.is_empty() {
                    blocks.push(group);
                }
            }
            Event::Start(ref e)
                if word && e.local_name().as_ref().as_bytes() == b"t" && !stack.is_empty() =>
            {
                if active.is_some() {
                    return Err("Nested DOCX text is unsupported".into());
                }
                active = Some((before, after, after));
            }
            Event::End(ref e)
                if word && e.local_name().as_ref().as_bytes() == b"t" && active.is_some() =>
            {
                let (tag_start, tag_end, start) = active.take().ok_or("Invalid DOCX text")?;
                let raw =
                    std::str::from_utf8(&xml[start..before]).map_err(|_| "Invalid DOCX UTF-8")?;
                if raw.contains('<') {
                    return Err("Complex DOCX text is unsupported".into());
                }
                let text = quick_xml::escape::unescape(raw)
                    .map_err(|_| "Unsupported DOCX text entity")?
                    .into_owned();
                stack
                    .last_mut()
                    .ok_or("Text outside paragraph")?
                    .push(Node {
                        start,
                        end: before,
                        tag_start,
                        tag_end,
                        text,
                    });
            }
            Event::Start(ref e) | Event::Empty(ref e)
                if word
                    && is_inline_boundary(e.local_name().as_ref().as_bytes())
                    && !stack.is_empty() =>
            {
                let current = stack.last_mut().unwrap();
                if !current.is_empty() {
                    blocks.push(std::mem::take(current));
                }
            }
            Event::End(ref e)
                if word
                    && is_inline_boundary(e.local_name().as_ref().as_bytes())
                    && !stack.is_empty() =>
            {
                let current = stack.last_mut().unwrap();
                if !current.is_empty() {
                    blocks.push(std::mem::take(current));
                }
            }
            Event::Eof => break,
            _ => (),
        }
    }
    if active.is_some() || !stack.is_empty() {
        return Err("Unclosed DOCX text or paragraph".into());
    }
    Ok(blocks)
}

fn invalid_text_character(ch: char) -> bool {
    ch.is_control() || matches!(ch, '\u{fffe}' | '\u{ffff}')
}

struct TextChange<'a> {
    source: Range<usize>,
    replacement: &'a str,
}

fn word_ranges(text: &str) -> Vec<Range<usize>> {
    let mut cursor = 0;
    text.split_inclusive(char::is_whitespace)
        .filter_map(|part| {
            let start = cursor;
            cursor += part.len();
            let length = part.trim_end_matches(char::is_whitespace).len();
            (length != 0).then_some(start..start + length)
        })
        .collect()
}

fn record_change<'a>(
    changes: &mut Vec<TextChange<'a>>,
    offset: usize,
    before: &str,
    after: &'a str,
) {
    if before == after {
        return;
    }
    let prefix: usize = before
        .chars()
        .zip(after.chars())
        .take_while(|(a, b)| a == b)
        .map(|(ch, _)| ch.len_utf8())
        .sum();
    let suffix: usize = before[prefix..]
        .chars()
        .rev()
        .zip(after[prefix..].chars().rev())
        .take_while(|(a, b)| a == b)
        .map(|(ch, _)| ch.len_utf8())
        .sum();
    changes.push(TextChange {
        source: offset + prefix..offset + before.len() - suffix,
        replacement: &after[prefix..after.len() - suffix],
    });
}

fn paragraph_changes<'a>(offset: usize, before: &str, after: &'a str) -> Vec<TextChange<'a>> {
    let original = word_ranges(before);
    let revised = word_ranges(after);
    let columns = revised.len() + 1;
    // Align exact words in order so untouched text inside a rewrite keeps its
    // original run. The replacement size limits bound this table to about 2 MiB.
    let mut matches = vec![0u16; (original.len() + 1) * columns];
    for (row, left) in original.iter().enumerate().rev() {
        for (column, right) in revised.iter().enumerate().rev() {
            let cell = row * columns + column;
            matches[cell] = if before[left.clone()] == after[right.clone()] {
                matches[cell + columns + 1] + 1
            } else {
                matches[cell + columns].max(matches[cell + 1])
            };
        }
    }
    let (mut left, mut right) = (0, 0);
    let (mut original_end, mut revised_end) = (0, 0);
    let mut changes = Vec::new();
    while let (Some(a), Some(b)) = (original.get(left), revised.get(right)) {
        if before[a.clone()] == after[b.clone()] {
            record_change(
                &mut changes,
                offset + original_end,
                &before[original_end..a.start],
                &after[revised_end..b.start],
            );
            original_end = a.end;
            revised_end = b.end;
            left += 1;
            right += 1;
        } else if matches[(left + 1) * columns + right] >= matches[left * columns + right + 1] {
            left += 1;
        } else {
            right += 1;
        }
    }
    record_change(
        &mut changes,
        offset + original_end,
        &before[original_end..],
        &after[revised_end..],
    );
    changes
}

fn changes_by_run<'a>(
    nodes: &[Node],
    match_start: usize,
    changes: Vec<TextChange<'a>>,
) -> Result<BTreeMap<usize, Vec<TextChange<'a>>>, String> {
    let ends: Vec<usize> = nodes
        .iter()
        .scan(0, |end, node| {
            *end += node.text.len();
            Some(*end)
        })
        .collect();
    let mut runs = BTreeMap::<usize, Vec<TextChange<'a>>>::new();
    for change in changes {
        let start = change.source.start;
        let end = change.source.end;
        // At the start of the selected text an insertion inherits the next
        // run. At an interior boundary it inherits the preceding run.
        let use_previous = change.source.is_empty() && start != match_start;
        let first = ends
            .partition_point(|&boundary| boundary < start || (boundary == start && !use_previous));
        if first == ends.len() {
            return Err("Could not locate the DOCX edit position".into());
        }
        for (index, &node_end) in ends.iter().enumerate().skip(first) {
            let node_start = node_end - nodes[index].text.len();
            runs.entry(index).or_default().push(TextChange {
                source: start.saturating_sub(node_start)..end.min(node_end) - node_start,
                replacement: if index == first {
                    change.replacement
                } else {
                    ""
                },
            });
            if end <= node_end {
                break;
            }
        }
    }
    Ok(runs)
}

/// Returns a rewritten DOCX archive replacing one uniquely matched text passage while retaining
/// other package parts. Does not modify the supplied bytes.
///
/// # Errors
/// Reports unsupported or oversized text or archive, missing or ambiguous passage, or rewriting
/// failure.
pub fn replace(docx: &[u8], before: &str, after: &str) -> Result<Vec<u8>, String> {
    if docx.len() > 10 * 1024 * 1024 {
        return Err("DOCX exceeds 10 MiB".into());
    }
    if before.is_empty()
        || before.len() > 1000
        || after.len() > 4000
        || before.chars().any(invalid_text_character)
        || after.chars().any(invalid_text_character)
    {
        return Err(
            "Use a nonempty single-line original and XML-valid replacement within the size limits"
                .into(),
        );
    }
    let mut archive =
        zip::ZipArchive::new(Cursor::new(docx)).map_err(|_| "Invalid DOCX archive")?;
    let parts = crate::document_extract::docx_text_parts(&mut archive)?;
    let mut total = 0;
    let mut found = None;
    for name in parts {
        let xml = crate::document_extract::read_docx_text_part(&mut archive, &name, &mut total)?;
        let blocks = parse_blocks(&xml)?;
        for (block_index, block) in blocks.iter().enumerate() {
            let text: String = block.iter().map(|node| node.text.as_str()).collect();
            let mut cursor = 0;
            while cursor < text.len() {
                let Some(relative) = text[cursor..].find(before) else {
                    break;
                };
                let at = cursor + relative;
                if found.is_some() {
                    return Err(
                        "Original text appears more than once; select a unique passage".into(),
                    );
                }
                found = Some((name.clone(), xml.clone(), block_index, at));
                cursor = at + text[at..].chars().next().unwrap().len_utf8();
            }
        }
    }
    let (part_name, xml, block_index, match_start) =
        found.ok_or("Original text was not found within one paragraph")?;
    if before == after {
        return Ok(docx.to_vec());
    }
    let blocks = parse_blocks(&xml)?;
    let nodes = &blocks[block_index];
    let changes = paragraph_changes(match_start, before, after);
    let run_changes = changes_by_run(nodes, match_start, changes)?;
    let mut patches: Vec<(usize, usize, Vec<u8>)> = Vec::new();
    for (index, changes) in run_changes {
        let node = &nodes[index];
        let mut replacement = String::new();
        let mut cursor = 0;
        for change in changes {
            let unchanged = node
                .text
                .get(cursor..change.source.start)
                .ok_or("Overlapping or invalid DOCX edits")?;
            replacement.push_str(unchanged);
            replacement.push_str(change.replacement);
            cursor = change.source.end;
        }
        replacement.push_str(
            node.text
                .get(cursor..)
                .ok_or("Invalid DOCX edit boundary")?,
        );
        let tag = std::str::from_utf8(&xml[node.tag_start..node.tag_end])
            .map_err(|_| "Invalid DOCX tag")?;
        if (replacement.starts_with(' ') || replacement.ends_with(' '))
            && !tag.contains("xml:space")
        {
            let mut updated = tag[..tag.len() - 1].to_owned();
            updated.push_str(" xml:space=\"preserve\">");
            patches.push((node.tag_start, node.tag_end, updated.into_bytes()));
        } else if (replacement.starts_with(' ') || replacement.ends_with(' '))
            && tag.contains("xml:space")
            && !(tag.contains("xml:space=\"preserve\"") || tag.contains("xml:space='preserve'"))
        {
            return Err("DOCX whitespace policy needs manual editing".into());
        }
        patches.push((
            node.start,
            node.end,
            quick_xml::escape::escape(&replacement).as_bytes().to_vec(),
        ));
    }
    patches.sort_by_key(|p| p.0);
    let mut out = Vec::with_capacity(xml.len() + after.len());
    let mut cursor = 0;
    for (a, b, data) in patches {
        if a < cursor {
            return Err("Overlapping DOCX edits".into());
        }
        out.extend_from_slice(&xml[cursor..a]);
        out.extend_from_slice(&data);
        cursor = b;
    }
    out.extend_from_slice(&xml[cursor..]);
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let file = archive
            .by_index_raw(index)
            .map_err(|_| "Invalid DOCX entry")?;
        if file.name().map_err(|_| "Invalid DOCX entry name")? == part_name {
            drop(file);
            writer
                .start_file(
                    &part_name,
                    zip::write::SimpleFileOptions::default()
                        .compression_method(zip::CompressionMethod::Deflated),
                )
                .map_err(|_| "Cannot write DOCX body")?;
            writer
                .write_all(&out)
                .map_err(|_| "Cannot write DOCX body")?;
        } else {
            writer
                .raw_copy_file(file)
                .map_err(|_| "Cannot preserve DOCX entry")?;
        }
    }
    let result = writer
        .finish()
        .map_err(|_| "Cannot finish DOCX")?
        .into_inner();
    if result.len() > 10 * 1024 * 1024 {
        return Err("Edited DOCX exceeds 10 MiB".into());
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    #[test]
    fn rejects_xml_invalid_characters_before_opening_the_archive() {
        for ch in ['\u{fffe}', '\u{ffff}'] {
            let invalid = format!("Name{ch}");
            assert!(replace(b"not a DOCX", "Name", &invalid)
                .unwrap_err()
                .contains("XML-valid"));
            assert!(replace(b"not a DOCX", &invalid, "Name")
                .unwrap_err()
                .contains("XML-valid"));
        }
    }
    #[test]
    fn replacement_preserves_unedited_parts_and_handles_split_runs() {
        let xml = r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:rPr><w:b/></w:rPr><w:t>Research </w:t></w:r><w:r><w:t>engineer &amp; scientist</w:t></w:r></w:p></w:body></w:document>"#;
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        writer
            .start_file(
                "word/document.xml",
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
        writer.write_all(xml.as_bytes()).unwrap();
        writer
            .start_file("word/styles.xml", zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(b"styles unchanged").unwrap();
        let doc = writer.finish().unwrap().into_inner();
        let edited = replace(&doc, "Research engineer", "Applied researcher").unwrap();
        let text = crate::document_extract::extract("x.docx", &edited).unwrap();
        assert_eq!(text, "Applied researcher & scientist");
        let mut zip = zip::ZipArchive::new(Cursor::new(edited)).unwrap();
        let mut style = String::new();
        zip.by_name("word/styles.xml")
            .unwrap()
            .read_to_string(&mut style)
            .unwrap();
        assert_eq!(style, "styles unchanged");
        assert!(replace(&doc, "missing", "new").is_err());
        assert!(replace(&doc, "engineer", "a\nb").is_err());
    }

    #[test]
    fn unchanged_prefix_and_suffix_keep_their_run_styles() {
        let xml = r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:rPr><w:b/></w:rPr><w:t xml:space="preserve">Sénior </w:t></w:r><w:r><w:rPr><w:i/></w:rPr><w:t>Software</w:t></w:r><w:r><w:rPr><w:u w:val="single"/></w:rPr><w:t xml:space="preserve"> Engineer</w:t></w:r></w:p></w:body></w:document>"#;
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        writer
            .start_file(
                "word/document.xml",
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
        writer.write_all(xml.as_bytes()).unwrap();
        let doc = writer.finish().unwrap().into_inner();
        let edited = replace(&doc, "Sénior Software Engineer", "Sénior Systems Engineer").unwrap();
        let mut archive = zip::ZipArchive::new(Cursor::new(edited)).unwrap();
        let mut body = String::new();
        archive
            .by_name("word/document.xml")
            .unwrap()
            .read_to_string(&mut body)
            .unwrap();
        assert!(body.contains(
            r#"<w:r><w:rPr><w:b/></w:rPr><w:t xml:space="preserve">Sénior </w:t></w:r>"#
        ));
        assert!(body.contains(r#"<w:r><w:rPr><w:i/></w:rPr><w:t>Systems</w:t></w:r>"#));
        assert!(body.contains(r#"<w:r><w:rPr><w:u w:val="single"/></w:rPr><w:t xml:space="preserve"> Engineer</w:t></w:r>"#));
        assert_eq!(
            replace(&doc, "Sénior Software Engineer", "Sénior Software Engineer").unwrap(),
            doc
        );
        let inserted = replace(
            &doc,
            "Sénior Software Engineer",
            "Sénior Principal Software Engineer",
        )
        .unwrap();
        let mut archive = zip::ZipArchive::new(Cursor::new(&inserted)).unwrap();
        let mut body = String::new();
        archive
            .by_name("word/document.xml")
            .unwrap()
            .read_to_string(&mut body)
            .unwrap();
        assert!(body.contains(
            r#"<w:r><w:rPr><w:b/></w:rPr><w:t xml:space="preserve">Sénior Principal </w:t></w:r>"#
        ));
        assert!(body.contains(r#"<w:r><w:rPr><w:i/></w:rPr><w:t>Software</w:t></w:r>"#));
        assert!(body.contains(r#"<w:r><w:rPr><w:u w:val="single"/></w:rPr><w:t xml:space="preserve"> Engineer</w:t></w:r>"#));
        let prefixed = replace(&doc, "Software", "Senior Software").unwrap();
        let mut archive = zip::ZipArchive::new(Cursor::new(prefixed)).unwrap();
        let mut body = String::new();
        archive
            .by_name("word/document.xml")
            .unwrap()
            .read_to_string(&mut body)
            .unwrap();
        assert!(body.contains(
            r#"<w:r><w:rPr><w:b/></w:rPr><w:t xml:space="preserve">Sénior </w:t></w:r>"#
        ));
        assert!(body.contains(r#"<w:r><w:rPr><w:i/></w:rPr><w:t>Senior Software</w:t></w:r>"#));
        for (before, after) in [
            ("Software", "Senior Software"),
            ("Software", "Software specialist"),
            ("Sénior", "Séniorly"),
        ] {
            let edited = replace(&doc, before, after).unwrap();
            assert!(crate::document_extract::extract("fixture.docx", &edited)
                .unwrap()
                .contains(after));
        }
    }

    #[test]
    fn unchanged_internal_words_keep_their_style_across_a_passage_rewrite() {
        let original = crate::template_plan::fictional_docx();
        let before = "I did work on the building of measurement tools in Rust and I also did the writing of operating guides.";
        let after = "I worked on building measurement tools in Rust and writing operating guides.";
        let edited = replace(&original, before, after).unwrap();
        let text = crate::document_extract::extract("fictional.docx", &edited).unwrap();
        assert!(text.contains(after));
        assert!(!text.contains(before));

        let mut archive = zip::ZipArchive::new(Cursor::new(edited)).unwrap();
        let mut xml = String::new();
        archive
            .by_name("word/document.xml")
            .unwrap()
            .read_to_string(&mut xml)
            .unwrap();
        assert!(
            xml.contains(r#"<w:r><w:rPr><w:b/></w:rPr><w:t>measurement tools in Rust</w:t></w:r>"#)
        );
    }

    #[test]
    #[ignore = "converts a fictional styled DOCX using local LibreOffice and the PDF worker"]
    fn styled_run_edit_converts_to_pdf() {
        let input = std::env::var("WAYPOINT_STYLED_FIXTURE").expect("fixture path");
        let output = std::env::var("WAYPOINT_STYLED_PDF").expect("new PDF output path");
        let original = std::fs::read(input).unwrap();
        let edited = replace(
            &original,
            "Sénior Software Engineer",
            "Sénior Systems Engineer",
        )
        .unwrap();
        assert!(crate::document_extract::extract("fixture.docx", &edited)
            .unwrap()
            .contains("Sénior Systems Engineer"));
        let pdf = crate::document_convert::docx_to_pdf(&edited).unwrap();
        let pdf_text = crate::pdf_extract::extract(&pdf).unwrap();
        assert!(pdf_text.contains("Sénior Systems Engineer"));
        assert!(!pdf_text.contains("Sénior Software Engineer"));
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(output)
            .unwrap();
        file.write_all(&pdf).unwrap();
    }

    #[test]
    #[ignore = "converts a fictional styled DOCX using local LibreOffice"]
    fn styled_run_insertion_converts_to_pdf() {
        let input = std::env::var("WAYPOINT_STYLED_FIXTURE").expect("fixture path");
        let output = std::env::var("WAYPOINT_STYLED_PDF").expect("new PDF output path");
        let original = std::fs::read(input).unwrap();
        let edited = replace(
            &original,
            "Sénior Software Engineer",
            "Sénior Principal Software Engineer",
        )
        .unwrap();
        assert!(crate::document_extract::extract("fixture.docx", &edited)
            .unwrap()
            .contains("Sénior Principal Software Engineer"));
        let pdf = crate::document_convert::docx_to_pdf(&edited).unwrap();
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(output)
            .unwrap();
        file.write_all(&pdf).unwrap();
    }

    #[test]
    fn edits_header_or_footer_and_rejects_cross_part_ambiguity() {
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, text) in [
            ("word/document.xml", "Body sentence"),
            ("word/header1.xml", "Header name"),
            ("word/footer1.xml", "Footer contact"),
        ] {
            writer
                .start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            write!(writer, "<w:p xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:r><w:t>{text}</w:t></w:r></w:p>").unwrap();
        }
        let doc = writer.finish().unwrap().into_inner();
        let extracted = crate::document_extract::extract("sample.docx", &doc).unwrap();
        assert_eq!(extracted, "Header name\nBody sentence\nFooter contact");
        let edited = replace(&doc, "Header name", "New header").unwrap();
        let edited = replace(&edited, "Footer contact", "New contact").unwrap();
        assert_eq!(
            crate::document_extract::extract("sample.docx", &edited).unwrap(),
            "New header\nBody sentence\nNew contact"
        );
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for name in ["word/document.xml", "word/header1.xml"] {
            writer
                .start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            writer
                .write_all(b"<w:p xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:r><w:t>shared phrase</w:t></w:r></w:p>")
                .unwrap();
        }
        let ambiguous = writer.finish().unwrap().into_inner();
        assert!(replace(&ambiguous, "shared phrase", "replacement")
            .unwrap_err()
            .contains("more than once"));
    }
    #[test]
    fn edits_linked_custom_header_and_preserves_other_parts() {
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        for (name, text) in [
            ("word/document.xml", "Body text"),
            ("word/custom/contact.xml", "Header name"),
        ] {
            writer.start_file(name, options).unwrap();
            write!(writer, "<w:p xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:r><w:t>{text}</w:t></w:r></w:p>").unwrap();
        }
        writer
            .start_file("word/_rels/document.xml.rels", options)
            .unwrap();
        let relationships = br#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="h" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/header" Target="custom/contact.xml"/></Relationships>"#;
        writer.write_all(relationships).unwrap();
        let doc = writer.finish().unwrap().into_inner();
        let edited = replace(&doc, "Header name", "Updated name").unwrap();
        assert_eq!(
            crate::document_extract::extract("sample.docx", &edited).unwrap(),
            "Updated name\nBody text"
        );
        let mut archive = zip::ZipArchive::new(Cursor::new(edited)).unwrap();
        let mut preserved = Vec::new();
        archive
            .by_name("word/_rels/document.xml.rels")
            .unwrap()
            .read_to_end(&mut preserved)
            .unwrap();
        assert_eq!(preserved, relationships);
    }

    #[test]
    fn ambiguous_or_cross_paragraph_matches_are_rejected() {
        let xml = r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>Repeated</w:t></w:r></w:p><w:p><w:r><w:t>Repeated</w:t></w:r></w:p></w:body></w:document>"#;
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        writer
            .start_file(
                "word/document.xml",
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
        writer.write_all(xml.as_bytes()).unwrap();
        let doc = writer.finish().unwrap().into_inner();
        assert!(replace(&doc, "Repeated", "Changed").is_err());
        assert!(replace(&doc, "RepeatedRepeated", "Changed").is_err());
    }

    #[test]
    fn edits_current_text_without_matching_removed_revisions() {
        let xml = r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:moveFrom><w:r><w:t>Old qualification</w:t></w:r></w:moveFrom><w:r><w:t>Old qualification</w:t></w:r></w:p><w:p><w:r><w:t>Before</w:t></w:r><w:del><w:r><w:t>Hidden</w:t></w:r></w:del><w:r><w:t>After</w:t></w:r></w:p></w:body></w:document>"#;
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        writer
            .start_file(
                "word/document.xml",
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
        writer.write_all(xml.as_bytes()).unwrap();
        let doc = writer.finish().unwrap().into_inner();
        assert!(replace(&doc, "Hidden", "Changed").is_err());
        assert!(replace(&doc, "BeforeAfter", "Changed").is_err());
        let edited = replace(&doc, "Old qualification", "Current qualification").unwrap();
        assert_eq!(
            crate::document_extract::extract("x.docx", &edited).unwrap(),
            "Current qualification\nBeforeAfter"
        );
        let mut archive = zip::ZipArchive::new(Cursor::new(&edited)).unwrap();
        let mut body = String::new();
        archive
            .by_name("word/document.xml")
            .unwrap()
            .read_to_string(&mut body)
            .unwrap();
        assert!(body.contains("<w:moveFrom><w:r><w:t>Old qualification</w:t></w:r></w:moveFrom>"));
    }

    #[test]
    fn replacement_does_not_cross_inline_images_or_hyperlinks() {
        let xml = r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>Research</w:t><w:drawing/></w:r><w:r><w:t>Engineer</w:t></w:r></w:p><w:p><w:r><w:t>Visit </w:t></w:r><w:hyperlink><w:r><w:t>Example</w:t></w:r><w:r><w:t> Site</w:t></w:r></w:hyperlink><w:r><w:t> today</w:t></w:r></w:p></w:body></w:document>"#;
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        writer
            .start_file(
                "word/document.xml",
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
        writer.write_all(xml.as_bytes()).unwrap();
        let doc = writer.finish().unwrap().into_inner();
        assert!(replace(&doc, "ResearchEngineer", "Changed").is_err());
        assert!(replace(&doc, "Visit Example", "Changed").is_err());
        assert!(replace(&doc, "Site today", "Changed").is_err());
        let edited = replace(&doc, "Example Site", "Portfolio").unwrap();
        let mut archive = zip::ZipArchive::new(Cursor::new(edited)).unwrap();
        let mut body = String::new();
        archive
            .by_name("word/document.xml")
            .unwrap()
            .read_to_string(&mut body)
            .unwrap();
        assert!(body.contains("<w:hyperlink>"));
        assert!(body.contains("Portfolio"));
        assert!(body.contains("<w:drawing/>"));
    }

    #[test]
    fn edits_alternate_namespace_without_changing_other_parts() {
        let xml = r#"<d:document xmlns:d="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><d:body><d:p><d:r><d:t>Data </d:t></d:r><d:r><d:t>analyst</d:t></d:r></d:p></d:body></d:document>"#;
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        writer
            .start_file(
                "word/document.xml",
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
        writer.write_all(xml.as_bytes()).unwrap();
        let doc = writer.finish().unwrap().into_inner();
        let edited = replace(&doc, "Data analyst", "Research analyst").unwrap();
        assert_eq!(
            crate::document_extract::extract("cv.docx", &edited).unwrap(),
            "Research analyst"
        );
    }

    #[test]
    #[ignore = "converts a fictional DOCX with tracked revisions using local LibreOffice"]
    fn tracked_revision_edit_converts_to_verified_pdf() {
        let input = std::env::var("WAYPOINT_TRACKED_FIXTURE").expect("fixture path");
        let original = std::fs::read(input).unwrap();
        let old = "Fictional experience and qualifications for local rendering checks.";
        let replacement = "Fictional engineering experience.";
        let edited = replace(&original, old, replacement).unwrap();
        let (pdf, accepted_view) =
            crate::document_convert::docx_to_pdf_with_revision_info(&edited).unwrap();
        assert!(accepted_view);
        let check = crate::convert_task::compare_docx_to_pdf(&edited, &pdf);
        assert_eq!(check["status"], "matches");
        let text = crate::pdf_extract::extract(&pdf).unwrap();
        assert!(!text.contains(old));
        assert!(text
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .contains(replacement));
        if let Some(output) = std::env::var_os("WAYPOINT_TRACKED_PDF") {
            std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(output)
                .unwrap()
                .write_all(&pdf)
                .unwrap();
        }
    }

    #[test]
    #[ignore = "converts a fictional DOCX with custom header and footer parts using local LibreOffice and PDF tools"]
    fn edited_custom_parts_convert_to_extractable_pdf() {
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        let parts: [(&str, &[u8]); 6] = [
            ("[Content_Types].xml", br#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/custom/top.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml"/><Override PartName="/word/custom/bottom.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml"/></Types>"#),
            ("_rels/.rels", br#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="root" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#),
            ("word/_rels/document.xml.rels", br#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="header" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/header" Target="custom/top.xml"/><Relationship Id="footer" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer" Target="custom/bottom.xml"/></Relationships>"#),
            ("word/document.xml", br#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><w:body><w:p><w:r><w:t>Fictional experience</w:t></w:r></w:p><w:sectPr><w:headerReference w:type="default" r:id="header"/><w:footerReference w:type="default" r:id="footer"/></w:sectPr></w:body></w:document>"#),
            ("word/custom/top.xml", br#"<w:hdr xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:p><w:r><w:t>Synthetic Header Name</w:t></w:r></w:p></w:hdr>"#),
            ("word/custom/bottom.xml", br#"<w:ftr xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:p><w:r><w:t>Synthetic Footer Contact</w:t></w:r></w:p></w:ftr>"#),
        ];
        for (name, content) in parts {
            writer.start_file(name, options).unwrap();
            writer.write_all(content).unwrap();
        }
        let doc = writer.finish().unwrap().into_inner();
        let edited = replace(&doc, "Synthetic Header Name", "Fictional Header Name").unwrap();
        let edited = replace(
            &edited,
            "Synthetic Footer Contact",
            "Fictional Footer Contact",
        )
        .unwrap();
        let pdf = crate::document_convert::docx_to_pdf(&edited).unwrap();
        let text = crate::pdf_extract::extract(&pdf).unwrap();
        for value in [
            "Fictional Header Name",
            "Fictional experience",
            "Fictional Footer Contact",
        ] {
            assert!(
                text.contains(value),
                "missing expected text {value:?}: {text:?}"
            );
        }
        if let Ok(path) = std::env::var("WAYPOINT_CUSTOM_PARTS_PDF") {
            std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(path)
                .unwrap()
                .write_all(&pdf)
                .unwrap();
        }
    }

    #[test]
    #[ignore = "converts a fictional DOCX header and footer with local LibreOffice"]
    fn edited_header_and_footer_convert_to_pdf() {
        let source = std::env::var("WAYPOINT_HEADER_FIXTURE").expect("fixture path");
        let output = std::env::var("WAYPOINT_HEADER_PDF").expect("new PDF output path");
        let original = std::fs::read(source).unwrap();
        let edited = replace(&original, "Synthetic Header Name", "Fictional Header Name").unwrap();
        let edited = replace(
            &edited,
            "Synthetic Footer Contact",
            "Fictional Footer Contact",
        )
        .unwrap();
        let pdf = crate::document_convert::docx_to_pdf(&edited).unwrap();
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(output)
            .unwrap();
        file.write_all(&pdf).unwrap();
    }
    #[test]
    #[ignore = "converts a fictional DOCX with local LibreOffice"]
    fn edited_fictional_template_converts_to_pdf() {
        let source = std::env::var("WAYPOINT_EDIT_FIXTURE").expect("fixture path");
        let output = std::env::var("WAYPOINT_EDIT_PDF").expect("new PDF output path");
        let docx = std::fs::read(source).unwrap();
        let edited = replace(
            &docx,
            "Synthetic experience and qualifications.",
            "Fictional research and qualifications.",
        )
        .unwrap();
        let text = crate::document_extract::extract("edited.docx", &edited).unwrap();
        assert!(text.contains("Fictional research and qualifications."));
        let pdf = crate::document_convert::docx_to_pdf(&edited).unwrap();
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(output)
            .unwrap();
        file.write_all(&pdf).unwrap();
    }
}

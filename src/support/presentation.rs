use std::collections::HashMap;
use std::io::{Read, Seek};

use quick_xml::events::{BytesStart, Event};
use quick_xml::reader::Reader;

pub const MAX_PRESENTATION_BYTES: u64 = 40 * 1024 * 1024;
pub const MAX_SLIDES: usize = 300;
const MAX_XML_BYTES: u64 = 4 * 1024 * 1024;
const MAX_IMAGE_BYTES: u64 = 3 * 1024 * 1024;
const MAX_IMAGES_PER_SLIDE: usize = 6;
const MAX_TITLE_CHARS: usize = 120;

/// One slide turned into lesson material.
#[derive(Debug, Clone, PartialEq)]
pub struct SlideDraft {
    pub title: String,
    pub body: Vec<TextBlock>,
    pub notes: Vec<String>,
    pub images: Vec<SlideImage>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TextBlock {
    pub text: String,
    pub bullet: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SlideImage {
    pub extension: &'static str,
    pub bytes: Vec<u8>,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

/// Reads a .pptx and returns its slides in presentation order. `deck_title` is dropped from
/// slide text so a title repeated on every slide doesn't become content.
pub fn parse<R: Read + Seek>(archive: R, deck_title: &str) -> Result<Vec<SlideDraft>, String> {
    let mut zip =
        zip::ZipArchive::new(archive).map_err(|_| "This does not look like a PowerPoint .pptx file.".to_string())?;

    let presentation = read_xml(&mut zip, "ppt/presentation.xml")?
        .ok_or_else(|| "This does not look like a PowerPoint .pptx file.".to_string())?;
    let relationships = read_relationships(&mut zip, "ppt/_rels/presentation.xml.rels")?;
    let slide_ids = attribute_values(&presentation, "sldId", "id")?;

    let slide_paths: Vec<String> = slide_ids
        .iter()
        .filter_map(|id| relationships.get(id))
        .map(|rel| resolve_path("ppt/presentation.xml", &rel.target))
        .filter(|path| zip.index_for_name(path).is_some())
        .collect();

    if slide_paths.is_empty() {
        return Err("No slides were found in this presentation.".into());
    }
    if slide_paths.len() > MAX_SLIDES {
        return Err(format!("Presentations can have at most {MAX_SLIDES} slides."));
    }

    slide_paths
        .iter()
        .enumerate()
        .map(|(index, path)| slide(&mut zip, path, index, deck_title))
        .collect()
}

fn slide<R: Read + Seek>(
    zip: &mut zip::ZipArchive<R>,
    path: &str,
    index: usize,
    deck_title: &str,
) -> Result<SlideDraft, String> {
    let xml = read_xml(zip, path)?.ok_or_else(|| format!("Slide {} could not be read.", index + 1))?;
    let relationships = read_relationships(zip, &relationships_path(path))?;

    let mut blocks = text_blocks(&xml)?;
    blocks.retain(|block| is_meaningful(&block.text, deck_title));
    blocks.dedup_by(|a, b| a.text == b.text);

    let title = match blocks.first() {
        Some(block) => truncate(&block.text),
        None => format!("Slide {}", index + 1),
    };
    let body = blocks.into_iter().skip(1).collect();

    let notes = match relationships.values().find(|rel| rel.kind.ends_with("/notesSlide")) {
        Some(rel) => match read_xml(zip, &resolve_path(path, &rel.target))? {
            Some(notes) => text_blocks(&notes)?
                .into_iter()
                .map(|block| block.text)
                .filter(|text| is_meaningful(text, "") && !text.chars().all(|c| c.is_ascii_digit()))
                .collect(),
            None => Vec::new(),
        },
        None => Vec::new(),
    };

    let images = images(zip, path, &xml, &relationships)?;

    Ok(SlideDraft {
        title,
        body,
        notes,
        images,
    })
}

fn images<R: Read + Seek>(
    zip: &mut zip::ZipArchive<R>,
    slide_path: &str,
    xml: &str,
    relationships: &HashMap<String, Relationship>,
) -> Result<Vec<SlideImage>, String> {
    let pictures = picture_refs(xml)?;
    let mut ordered: Vec<PictureRef> = pictures
        .iter()
        .filter(|picture| {
            picture
                .id
                .as_ref()
                .and_then(|id| relationships.get(id))
                .is_some_and(Relationship::is_image)
        })
        .cloned()
        .collect();
    let mut extra: Vec<&String> = relationships
        .iter()
        .filter(|(id, rel)| rel.is_image() && !pictures.iter().any(|picture| picture.id.as_ref() == Some(*id)))
        .map(|(id, _)| id)
        .collect();
    extra.sort();
    ordered.extend(extra.into_iter().map(|id| PictureRef {
        id: Some(id.clone()),
        ..PictureRef::default()
    }));

    let mut images = Vec::new();
    for PictureRef { id, width, height } in ordered.into_iter().take(MAX_IMAGES_PER_SLIDE) {
        let Some(rel) = id.and_then(|id| relationships.get(&id)) else {
            continue;
        };
        let path = resolve_path(slide_path, &rel.target);
        let Some(bytes) = read_entry(zip, &path, MAX_IMAGE_BYTES)? else {
            continue;
        };
        let Some(extension) = image_extension(&bytes) else {
            continue;
        };

        images.push(SlideImage {
            extension,
            bytes,
            width,
            height,
        });
    }

    Ok(images)
}

/// Raster formats identified by their magic bytes; SVG and other formats are skipped.
fn image_extension(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("gif")
    } else if bytes.len() > 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("webp")
    } else {
        None
    }
}

/// Renders a slide as lesson Markdown. `image_urls` are the stored URLs of `slide.images`.
pub fn to_markdown(slide: &SlideDraft, image_urls: &[String]) -> String {
    let mut parts = vec![format!("## {}", escape_markdown(&slide.title))];

    let mut list: Vec<String> = Vec::new();
    for block in &slide.body {
        if block.bullet {
            list.push(format!("- {}", escape_markdown(&block.text)));
        } else {
            if !list.is_empty() {
                parts.push(list.join("\n"));
                list.clear();
            }
            parts.push(escape_markdown(&block.text));
        }
    }
    if !list.is_empty() {
        parts.push(list.join("\n"));
    }

    for (index, url) in image_urls.iter().enumerate() {
        parts.push(format!("![Slide image {}]({url})", index + 1));
    }

    if !slide.notes.is_empty() {
        let notes: Vec<String> = slide.notes.iter().map(|note| escape_markdown(note)).collect();
        parts.push(format!("### Speaker notes\n\n{}", notes.join("\n\n")));
    }

    parts.join("\n\n")
}

/// Slide text is literal: escape characters Markdown would treat as syntax or raw HTML.
fn escape_markdown(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for c in text.chars() {
        if matches!(
            c,
            '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '>' | '#' | '|' | '!' | '~'
        ) {
            escaped.push('\\');
        }
        escaped.push(c);
    }
    escaped
}

struct Relationship {
    kind: String,
    target: String,
    external: bool,
}

impl Relationship {
    fn is_image(&self) -> bool {
        !self.external && self.kind.ends_with("/image")
    }
}

fn read_relationships<R: Read + Seek>(
    zip: &mut zip::ZipArchive<R>,
    path: &str,
) -> Result<HashMap<String, Relationship>, String> {
    let Some(xml) = read_xml(zip, path)? else {
        return Ok(HashMap::new());
    };

    let mut relationships = HashMap::new();
    for_each_element(&xml, |element| {
        if local_name(element) == "Relationship" {
            let id = attribute(element, "Id")?;
            let kind = attribute(element, "Type")?;
            let target = attribute(element, "Target")?;
            let mode = attribute(element, "TargetMode")?;
            if let (Some(id), Some(kind), Some(target)) = (id, kind, target) {
                relationships.insert(
                    id,
                    Relationship {
                        kind,
                        target,
                        external: mode.is_some_and(|mode| mode.eq_ignore_ascii_case("External")),
                    },
                );
            }
        }
        Ok(())
    })?;

    Ok(relationships)
}

/// Paragraphs (`a:p`) in document order, their runs (`a:t`) joined, with bullet detection from
/// `a:pPr` (`a:buChar`/`a:buAutoNum`/`a:buBlip`, unless `a:buNone`).
fn text_blocks(xml: &str) -> Result<Vec<TextBlock>, String> {
    let mut reader = Reader::from_str(xml);
    let mut blocks = Vec::new();
    let mut fragments: Vec<String> = Vec::new();
    let mut in_paragraph = 0usize;
    let mut in_text = false;
    let mut in_properties = false;
    let mut bullet: Option<bool> = None;

    loop {
        match reader.read_event().map_err(|_| invalid_xml())? {
            Event::DocType(_) => return Err(invalid_xml()),
            Event::Start(element) => match element.local_name().as_ref() {
                b"p" if is_drawing(&element) => {
                    in_paragraph += 1;
                    fragments.clear();
                    bullet = None;
                }
                b"t" if in_paragraph > 0 => in_text = true,
                b"pPr" if in_paragraph > 0 => in_properties = true,
                name if in_properties => bullet = bullet.or(bullet_marker(name)),
                _ => {}
            },
            Event::Empty(element) => {
                if in_properties || in_paragraph > 0 {
                    bullet = bullet.or(bullet_marker(element.local_name().as_ref()));
                }
            }
            Event::Text(text) if in_text => {
                fragments.push(text.decode().map_err(|_| invalid_xml())?.into_owned());
            }
            Event::GeneralRef(reference) if in_text => {
                fragments.push(resolve_reference(&reference)?.to_string());
            }
            Event::End(element) => match element.local_name().as_ref() {
                b"t" => in_text = false,
                b"pPr" => in_properties = false,
                b"p" if in_paragraph > 0 => {
                    in_paragraph -= 1;
                    let text = join_fragments(&fragments);
                    if !text.is_empty() {
                        blocks.push(TextBlock {
                            text,
                            bullet: bullet.unwrap_or(false),
                        });
                    }
                    fragments.clear();
                }
                _ => {}
            },
            Event::Eof => break,
            _ => {}
        }
    }

    Ok(blocks)
}

fn is_drawing(element: &BytesStart<'_>) -> bool {
    element.name().as_ref() == b"a:p" || element.name().prefix().is_none_or(|prefix| prefix.as_ref() == b"a")
}

fn bullet_marker(name: &[u8]) -> Option<bool> {
    match name {
        b"buNone" => Some(false),
        b"buChar" | b"buAutoNum" | b"buBlip" => Some(true),
        _ => None,
    }
}

/// A `p:pic` element: its image relationship id and displayed size in pixels.
#[derive(Clone, Default)]
struct PictureRef {
    id: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
}

/// `p:pic` elements' `a:blip r:embed` ids with their `a:ext` size converted from EMU to pixels.
fn picture_refs(xml: &str) -> Result<Vec<PictureRef>, String> {
    let mut reader = Reader::from_str(xml);
    let mut pictures = Vec::new();
    let mut depth = 0usize;
    let mut current: Option<PictureRef> = None;

    loop {
        match reader.read_event().map_err(|_| invalid_xml())? {
            Event::DocType(_) => return Err(invalid_xml()),
            Event::Start(element) => {
                if element.local_name().as_ref() == b"pic" && current.is_none() {
                    current = Some(PictureRef::default());
                    depth = 0;
                } else if current.is_some() {
                    depth += 1;
                }
                if let Some(picture) = current.as_mut() {
                    read_picture_attributes(&element, picture)?;
                }
            }
            Event::Empty(element) => {
                if let Some(picture) = current.as_mut() {
                    read_picture_attributes(&element, picture)?;
                }
            }
            Event::End(element) => {
                if current.is_some() {
                    if element.local_name().as_ref() == b"pic" && depth == 0 {
                        if let Some(picture) = current.take().filter(|picture| picture.id.is_some()) {
                            pictures.push(picture);
                        }
                        current = None;
                    } else {
                        depth = depth.saturating_sub(1);
                    }
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }

    Ok(pictures)
}

fn read_picture_attributes(element: &BytesStart<'_>, picture: &mut PictureRef) -> Result<(), String> {
    match element.local_name().as_ref() {
        b"blip" if picture.id.is_none() => picture.id = attribute(element, "r:embed")?,
        b"ext" if picture.width.is_none() => {
            picture.width = attribute(element, "cx")?.and_then(|value| emu_to_pixels(&value));
            picture.height = attribute(element, "cy")?.and_then(|value| emu_to_pixels(&value));
        }
        _ => {}
    }
    Ok(())
}

fn emu_to_pixels(value: &str) -> Option<u32> {
    let emu: u64 = value.parse().ok()?;
    (emu > 0).then(|| (emu as f64 / 9525.0).round().min(10_000.0) as u32)
}

/// Joins text runs like the old importer: runs with their own leading or trailing space are
/// spaced, punctuation stays tight against the previous word, and other runs join directly
/// (PowerPoint splits single words into runs when formatting changes mid-word).
fn join_fragments(fragments: &[String]) -> String {
    let mut text = String::new();

    for raw in fragments {
        let trimmed = raw.split_whitespace().collect::<Vec<_>>().join(" ");
        if trimmed.is_empty() {
            if !text.is_empty() && !text.ends_with(' ') {
                text.push(' ');
            }
            continue;
        }

        let tight = trimmed.starts_with([',', '.', ';', ':', '!', '?', '%', ')']);
        if !text.is_empty() && !text.ends_with(' ') && !tight && raw.starts_with(char::is_whitespace) {
            text.push(' ');
        }
        text.push_str(&trimmed);
        if raw.ends_with(char::is_whitespace) {
            text.push(' ');
        }
    }

    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn is_meaningful(text: &str, deck_title: &str) -> bool {
    let text = text.trim();
    if text.is_empty() || text == "#" {
        return false;
    }
    let page_number = text.split_once('/').is_some_and(|(a, b)| {
        a.trim().chars().all(|c| c.is_ascii_digit())
            && b.trim().chars().all(|c| c.is_ascii_digit())
            && !a.trim().is_empty()
            && !b.trim().is_empty()
    });

    !page_number && (deck_title.is_empty() || !text.eq_ignore_ascii_case(deck_title))
}

fn truncate(title: &str) -> String {
    if title.chars().count() <= MAX_TITLE_CHARS {
        return title.to_owned();
    }
    let cut: String = title.chars().take(MAX_TITLE_CHARS - 3).collect();
    format!("{}...", cut.trim_end())
}

/// A deck title from the uploaded file's name.
pub fn title_from_file_name(name: &str) -> String {
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    let cleaned = stem.replace(['_', '-'], " ");
    let cleaned = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");

    if cleaned.chars().count() < 3 {
        "Imported presentation".to_owned()
    } else {
        truncate(&cleaned)
    }
}

fn read_xml<R: Read + Seek>(zip: &mut zip::ZipArchive<R>, path: &str) -> Result<Option<String>, String> {
    let Some(bytes) = read_entry(zip, path, MAX_XML_BYTES)? else {
        return Ok(None);
    };

    String::from_utf8(bytes).map(Some).map_err(|_| invalid_xml())
}

/// Reads one archive entry, refusing anything larger than `limit` once decompressed.
fn read_entry<R: Read + Seek>(zip: &mut zip::ZipArchive<R>, path: &str, limit: u64) -> Result<Option<Vec<u8>>, String> {
    let Some(index) = zip.index_for_name(path) else {
        return Ok(None);
    };
    let entry = zip
        .by_index(index)
        .map_err(|_| "The presentation contains an unreadable file.".to_string())?;
    if entry.is_dir() || entry.is_symlink() {
        return Ok(None);
    }

    let mut bytes = Vec::new();
    entry
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "The presentation contains a corrupt file.".to_string())?;

    if bytes.len() as u64 > limit {
        return Ok(None);
    }

    Ok(Some(bytes))
}

/// Resolves a relationship target against the part that references it, staying inside the archive.
fn resolve_path(source: &str, target: &str) -> String {
    if let Some(absolute) = target.strip_prefix('/') {
        return absolute.to_owned();
    }

    let mut parts: Vec<&str> = source.split('/').collect();
    parts.pop();
    for part in target.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }

    parts.join("/")
}

fn relationships_path(part: &str) -> String {
    match part.rsplit_once('/') {
        Some((directory, file)) => format!("{directory}/_rels/{file}.rels"),
        None => format!("_rels/{part}.rels"),
    }
}

fn attribute_values(xml: &str, element: &str, attribute_name: &str) -> Result<Vec<String>, String> {
    let mut values = Vec::new();
    for_each_element(xml, |start| {
        if local_name(start) == element
            && let Some(value) = relationship_id(start, attribute_name)?
        {
            values.push(value);
        }
        Ok(())
    })?;

    Ok(values)
}

/// `r:id` and friends: the relationship-namespace attribute with this local name.
fn relationship_id(element: &BytesStart<'_>, name: &str) -> Result<Option<String>, String> {
    for attribute in element.attributes() {
        let attribute = attribute.map_err(|_| invalid_xml())?;
        let key = attribute.key;
        if key.local_name().as_ref() == name.as_bytes() && key.prefix().is_some_and(|prefix| prefix.as_ref() == b"r") {
            return Ok(Some(
                attribute.unescape_value().map_err(|_| invalid_xml())?.into_owned(),
            ));
        }
    }
    Ok(None)
}

fn for_each_element(xml: &str, mut visit: impl FnMut(&BytesStart<'_>) -> Result<(), String>) -> Result<(), String> {
    let mut reader = Reader::from_str(xml);

    loop {
        match reader.read_event().map_err(|_| invalid_xml())? {
            Event::DocType(_) => return Err(invalid_xml()),
            Event::Start(element) | Event::Empty(element) => visit(&element)?,
            Event::Eof => return Ok(()),
            _ => {}
        }
    }
}

fn local_name(element: &BytesStart<'_>) -> String {
    String::from_utf8_lossy(element.local_name().as_ref()).into_owned()
}

fn attribute(element: &BytesStart<'_>, name: &str) -> Result<Option<String>, String> {
    element
        .try_get_attribute(name)
        .map_err(|_| invalid_xml())?
        .map(|attribute| {
            attribute
                .unescape_value()
                .map(|value| value.into_owned())
                .map_err(|_| invalid_xml())
        })
        .transpose()
}

fn resolve_reference(reference: &quick_xml::events::BytesRef<'_>) -> Result<char, String> {
    if let Some(character) = reference.resolve_char_ref().map_err(|_| invalid_xml())? {
        return Ok(character);
    }

    match reference.decode().map_err(|_| invalid_xml())?.as_ref() {
        "amp" => Ok('&'),
        "lt" => Ok('<'),
        "gt" => Ok('>'),
        "quot" => Ok('"'),
        "apos" => Ok('\''),
        _ => Err(invalid_xml()),
    }
}

fn invalid_xml() -> String {
    "The presentation contains invalid XML.".to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Vec<SlideDraft> {
        let bytes = std::fs::read("tests/fixtures/presentations/photosynthesis.pptx").unwrap();
        parse(std::io::Cursor::new(bytes), "photosynthesis").unwrap()
    }

    #[test]
    fn slides_come_out_in_presentation_order_with_titles_bullets_and_notes() {
        let slides = fixture();

        assert_eq!(slides.len(), 2);
        assert_eq!(slides[0].title, "Welcome to Photosynthesis");
        assert_eq!(slides[1].title, "Key equation");
        assert_eq!(
            slides[0].body,
            vec![
                TextBlock {
                    text: "Plants turn light into energy.".into(),
                    bullet: false
                },
                TextBlock {
                    text: "Chlorophyll".into(),
                    bullet: true
                },
                TextBlock {
                    text: "Carbon dioxide".into(),
                    bullet: false
                },
                TextBlock {
                    text: "Water & light".into(),
                    bullet: true
                },
            ]
        );
        assert_eq!(slides[0].notes, vec!["Ask learners what plants eat."]);
    }

    #[test]
    fn embedded_images_are_kept_and_external_ones_skipped() {
        let slides = fixture();

        assert_eq!(slides[0].images.len(), 1);
        assert_eq!(slides[0].images[0].extension, "png");
        assert_eq!(
            (slides[0].images[0].width, slides[0].images[0].height),
            (Some(200), Some(100))
        );
        assert!(slides[1].images.is_empty());
    }

    #[test]
    fn markdown_escapes_slide_text() {
        let slides = fixture();
        let markdown = to_markdown(&slides[1], &[]);

        assert!(markdown.starts_with("## Key equation"));
        assert!(markdown.contains("\\<script\\>alert(1)\\</script\\>"), "{markdown}");

        let first = to_markdown(&slides[0], &["https://cdn.test/a.png".into()]);
        assert!(first.contains("- Chlorophyll\n"), "{first}");
        assert!(first.contains("![Slide image 1](https://cdn.test/a.png)"), "{first}");
        assert!(
            first.contains("### Speaker notes\n\nAsk learners what plants eat."),
            "{first}"
        );
    }

    #[test]
    fn non_presentations_are_rejected() {
        assert!(parse(std::io::Cursor::new(b"not a zip".to_vec()), "").is_err());

        let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        writer
            .start_file("word/document.xml", zip::write::SimpleFileOptions::default())
            .unwrap();
        let docx = writer.finish().unwrap().into_inner();
        assert!(
            parse(std::io::Cursor::new(docx), "")
                .unwrap_err()
                .contains("PowerPoint")
        );
    }

    #[test]
    fn paths_resolve_within_the_archive() {
        assert_eq!(
            resolve_path("ppt/slides/slide1.xml", "../media/a.png"),
            "ppt/media/a.png"
        );
        assert_eq!(
            resolve_path("ppt/presentation.xml", "slides/slide1.xml"),
            "ppt/slides/slide1.xml"
        );
        assert_eq!(
            resolve_path("ppt/slides/slide1.xml", "../../../../etc/passwd"),
            "etc/passwd"
        );
        assert_eq!(
            relationships_path("ppt/slides/slide1.xml"),
            "ppt/slides/_rels/slide1.xml.rels"
        );
        assert_eq!(title_from_file_name("intro_to-biology.pptx"), "intro to biology");
    }
}

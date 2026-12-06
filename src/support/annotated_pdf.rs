//! Burns marker annotations into a submitted PDF: highlights, freehand ink, stamps, and numbered
//! comment markers drawn as vector overlays on each page, plus an appendix listing every comment.
//!
//! Annotation coordinates are fractions of the page (0–1, origin top-left) so they survive any
//! zoom level in the browser grader.

use lopdf::content::{Content, Operation};
use lopdf::{Dictionary, Document, Object, ObjectId, Stream, dictionary};
use serde_json::Value;

const MARKER: (f32, f32, f32) = (0.83, 0.69, 0.22);
const INK: (f32, f32, f32) = (0.80, 0.11, 0.11);

pub struct PageAnnotations {
    pub page: u32,
    pub items: Value,
}

#[derive(Debug)]
pub struct RenderError(pub String);

/// Returns the annotated PDF, or an error when the source can't be parsed (for example an
/// encrypted file).
pub fn render(source: &[u8], pages: &[PageAnnotations], title: &str) -> Result<Vec<u8>, RenderError> {
    let mut doc = Document::load_mem(source).map_err(|error| RenderError(error.to_string()))?;
    if doc.is_encrypted() {
        return Err(RenderError("encrypted PDF".into()));
    }

    let font_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
        "Encoding" => "WinAnsiEncoding",
    });
    let page_ids = doc.get_pages();
    let mut comments: Vec<(u32, usize, String)> = Vec::new();
    let mut number = 0;

    for annotations in pages {
        let Some(page_id) = page_ids.get(&annotations.page).copied() else {
            continue;
        };
        let (x0, y0, width, height) = media_box(&doc, page_id);
        let mut ops = vec![Operation::new("q", vec![])];

        for item in annotations.items.as_array().into_iter().flatten() {
            let kind = item.get("type").and_then(Value::as_str).unwrap_or_default();
            let at = |key: &str, size: f32, origin: f32, flip: bool| {
                let fraction = item.get(key).and_then(Value::as_f64).unwrap_or(0.0).clamp(0.0, 1.0) as f32;
                if flip {
                    origin + size * (1.0 - fraction)
                } else {
                    origin + size * fraction
                }
            };
            match kind {
                "highlight" => {
                    let x = at("x", width, x0, false);
                    let w = item.get("w").and_then(Value::as_f64).unwrap_or(0.0).clamp(0.0, 1.0) as f32 * width;
                    let h = item.get("h").and_then(Value::as_f64).unwrap_or(0.0).clamp(0.0, 1.0) as f32 * height;
                    let top = at("y", height, y0, true);
                    ops.extend(fill_rect(x, top - h, w, h, MARKER, true));
                }
                "draw" => {
                    let points: Vec<(f32, f32)> = item
                        .get("points")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .take(2000)
                        .filter_map(|point| {
                            let pair = point.as_array()?;
                            let px = pair.first()?.as_f64()?.clamp(0.0, 1.0) as f32;
                            let py = pair.get(1)?.as_f64()?.clamp(0.0, 1.0) as f32;
                            Some((x0 + px * width, y0 + height * (1.0 - py)))
                        })
                        .collect();
                    ops.extend(polyline(&points, INK));
                }
                "stamp" => {
                    let x = at("x", width, x0, false);
                    let y = at("y", height, y0, true);
                    let label = match item.get("stamp").and_then(Value::as_str).unwrap_or("tick") {
                        "cross" => "X",
                        "question" => "?",
                        "star" => "*",
                        _ => "OK",
                    };
                    ops.extend(text(x, y - 6.0, 16.0, label, INK));
                }
                "comment" => {
                    number += 1;
                    let x = at("x", width, x0, false);
                    let y = at("y", height, y0, true);
                    ops.extend(fill_rect(x - 2.0, y - 12.0, 18.0, 14.0, MARKER, false));
                    ops.extend(text(x + 1.0, y - 9.0, 9.0, &number.to_string(), (0.03, 0.10, 0.24)));
                    let body = item.get("text").and_then(Value::as_str).unwrap_or_default();
                    comments.push((annotations.page, number, body.to_owned()));
                }
                _ => {}
            }
        }

        ops.push(Operation::new("Q", vec![]));
        let content = Content { operations: ops }
            .encode()
            .map_err(|error| RenderError(error.to_string()))?;
        wrap_existing_content(&mut doc, page_id)?;
        doc.add_page_contents(page_id, content)
            .map_err(|error| RenderError(error.to_string()))?;
        add_font(&mut doc, page_id, font_id)?;
    }

    append_comments(&mut doc, font_id, title, &comments)?;

    let mut out = Vec::new();
    doc.save_to(&mut out).map_err(|error| RenderError(error.to_string()))?;
    Ok(out)
}

/// Saves and restores graphics state around the original content so its transforms can't skew
/// the overlay.
fn wrap_existing_content(doc: &mut Document, page_id: ObjectId) -> Result<(), RenderError> {
    let before = doc.add_object(Stream::new(dictionary! {}, b"q\n".to_vec()));
    let after = doc.add_object(Stream::new(dictionary! {}, b"\nQ\n".to_vec()));
    let page = doc
        .get_object_mut(page_id)
        .and_then(Object::as_dict_mut)
        .map_err(|error| RenderError(error.to_string()))?;
    let mut contents: Vec<Object> = match page.get(b"Contents") {
        Ok(Object::Reference(id)) => vec![Object::Reference(*id)],
        Ok(Object::Array(items)) => items.clone(),
        _ => Vec::new(),
    };
    contents.insert(0, Object::Reference(before));
    contents.push(Object::Reference(after));
    page.set("Contents", contents);
    Ok(())
}

fn add_font(doc: &mut Document, page_id: ObjectId, font_id: ObjectId) -> Result<(), RenderError> {
    let inherited = doc
        .get_page_resources(page_id)
        .ok()
        .and_then(|(own, ids)| match own {
            Some(dict) => Some(dict.clone()),
            None => ids.first().and_then(|id| doc.get_dictionary(*id).ok()).cloned(),
        })
        .unwrap_or_default();

    let page = doc
        .get_object_mut(page_id)
        .and_then(Object::as_dict_mut)
        .map_err(|error| RenderError(error.to_string()))?;
    let mut resources = match page.get(b"Resources") {
        Ok(Object::Dictionary(dict)) => dict.clone(),
        _ => inherited,
    };
    let mut fonts = match resources.get(b"Font") {
        Ok(Object::Dictionary(dict)) => dict.clone(),
        _ => Dictionary::new(),
    };
    fonts.set("AthAnnot", font_id);
    resources.set("Font", fonts);
    page.set("Resources", resources);
    Ok(())
}

/// Adds a page listing each numbered comment, wrapped to fit A4.
fn append_comments(
    doc: &mut Document,
    font_id: ObjectId,
    title: &str,
    comments: &[(u32, usize, String)],
) -> Result<(), RenderError> {
    let pages_id = doc
        .catalog()
        .and_then(|catalog| catalog.get(b"Pages"))
        .and_then(Object::as_reference)
        .map_err(|error| RenderError(error.to_string()))?;

    let mut lines: Vec<(f32, String)> = vec![(14.0, format!("Feedback: {title}")), (10.0, String::new())];
    if comments.is_empty() {
        lines.push((10.0, "No comments were added to this submission.".into()));
    }
    for (page, number, body) in comments {
        let mut first = true;
        for line in wrap(&format!("{number}. (page {page}) {body}"), 90) {
            lines.push((10.0, if first { line } else { format!("    {line}") }));
            first = false;
        }
    }

    for chunk in lines.chunks(60) {
        let mut ops = Vec::new();
        let mut y = 800.0;
        for (size, line) in chunk {
            ops.extend(text(50.0, y, *size, line, (0.03, 0.10, 0.24)));
            y -= size + 4.0;
        }
        let content = Content { operations: ops }
            .encode()
            .map_err(|error| RenderError(error.to_string()))?;
        let content_id = doc.add_object(Stream::new(dictionary! {}, content));
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
            "Contents" => content_id,
            "Resources" => dictionary! { "Font" => dictionary! { "AthAnnot" => font_id } },
        });
        let pages = doc
            .get_object_mut(pages_id)
            .and_then(Object::as_dict_mut)
            .map_err(|error| RenderError(error.to_string()))?;
        let mut kids = pages
            .get(b"Kids")
            .and_then(Object::as_array)
            .cloned()
            .unwrap_or_default();
        kids.push(Object::Reference(page_id));
        let count = pages.get(b"Count").and_then(Object::as_i64).unwrap_or(0) + 1;
        pages.set("Kids", kids);
        pages.set("Count", count);
    }

    Ok(())
}

fn media_box(doc: &Document, page_id: ObjectId) -> (f32, f32, f32, f32) {
    let mut current = Some(page_id);
    for _ in 0..16 {
        let Some(id) = current else { break };
        let Ok(dict) = doc.get_dictionary(id) else { break };
        if let Ok(values) = dict.get(b"MediaBox").and_then(Object::as_array) {
            let n: Vec<f32> = values
                .iter()
                .filter_map(|value| match value {
                    Object::Integer(i) => Some(*i as f32),
                    Object::Real(r) => Some(*r),
                    _ => None,
                })
                .collect();
            if n.len() == 4 {
                return (n[0], n[1], (n[2] - n[0]).abs(), (n[3] - n[1]).abs());
            }
        }
        current = dict.get(b"Parent").and_then(Object::as_reference).ok();
    }
    (0.0, 0.0, 595.0, 842.0)
}

fn fill_rect(x: f32, y: f32, w: f32, h: f32, (r, g, b): (f32, f32, f32), translucent: bool) -> Vec<Operation> {
    let colour = if translucent {
        // Without transparency groups a light tint keeps text legible underneath...
        (1.0 - (1.0 - r) * 0.45, 1.0 - (1.0 - g) * 0.45, 1.0 - (1.0 - b) * 0.45)
    } else {
        (r, g, b)
    };
    vec![
        Operation::new("rg", vec![colour.0.into(), colour.1.into(), colour.2.into()]),
        Operation::new("re", vec![x.into(), y.into(), w.into(), h.into()]),
        Operation::new("f", vec![]),
    ]
}

fn polyline(points: &[(f32, f32)], (r, g, b): (f32, f32, f32)) -> Vec<Operation> {
    let Some((first, rest)) = points.split_first() else {
        return Vec::new();
    };
    let mut ops = vec![
        Operation::new("RG", vec![r.into(), g.into(), b.into()]),
        Operation::new("w", vec![1.5.into()]),
        Operation::new("J", vec![1.into()]),
        Operation::new("m", vec![first.0.into(), first.1.into()]),
    ];
    ops.extend(
        rest.iter()
            .map(|(x, y)| Operation::new("l", vec![(*x).into(), (*y).into()])),
    );
    ops.push(Operation::new("S", vec![]));
    ops
}

fn text(x: f32, y: f32, size: f32, body: &str, (r, g, b): (f32, f32, f32)) -> Vec<Operation> {
    vec![
        Operation::new("rg", vec![r.into(), g.into(), b.into()]),
        Operation::new("BT", vec![]),
        Operation::new("Tf", vec!["AthAnnot".into(), size.into()]),
        Operation::new("Td", vec![x.into(), y.into()]),
        Operation::new("Tj", vec![Object::string_literal(win_ansi(body))]),
        Operation::new("ET", vec![]),
    ]
}

/// Helvetica's standard encoding covers Latin-1; anything else becomes `?`.
fn win_ansi(text: &str) -> Vec<u8> {
    text.chars()
        .map(|character| match character {
            '\u{2018}' | '\u{2019}' => b'\'',
            '\u{201C}' | '\u{201D}' => b'"',
            '\u{2013}' | '\u{2014}' => b'-',
            c if (c as u32) < 256 && !c.is_control() => c as u8,
            _ => b'?',
        })
        .collect()
}

fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.lines() {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            if !line.is_empty() && line.chars().count() + word.chars().count() + 1 > width {
                lines.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
        lines.push(line);
    }
    lines
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn blank_pdf() -> Vec<u8> {
        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let content_id = doc.add_object(Stream::new(dictionary! {}, b"0 0 m 10 10 l S".to_vec()));
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "Contents" => content_id,
        });
        doc.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => vec![page_id.into()],
                "Count" => 1,
                "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
            }),
        );
        let catalog_id = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
        doc.trailer.set("Root", catalog_id);
        let mut out = Vec::new();
        doc.save_to(&mut out).expect("saves");
        out
    }

    #[test]
    fn burns_annotations_and_appends_comments() {
        let annotated = render(
            &blank_pdf(),
            &[PageAnnotations {
                page: 1,
                items: json!([
                    { "type": "comment", "x": 0.1, "y": 0.1, "text": "Strong opening" },
                    { "type": "highlight", "x": 0.2, "y": 0.3, "w": 0.4, "h": 0.05 },
                    { "type": "draw", "points": [[0.1, 0.5], [0.2, 0.55], [0.3, 0.5]] },
                    { "type": "stamp", "x": 0.8, "y": 0.1, "stamp": "tick" },
                ]),
            }],
            "Essay",
        )
        .expect("renders");

        let doc = Document::load_mem(&annotated).expect("valid pdf");
        assert_eq!(doc.get_pages().len(), 2);
        let appendix = doc.get_page_content(doc.get_pages()[&2]).expect("content");
        assert!(String::from_utf8_lossy(&appendix).contains("Strong opening"));
    }
}

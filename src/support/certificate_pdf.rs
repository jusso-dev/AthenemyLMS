use std::collections::HashMap;
use std::sync::OnceLock;

use printpdf::{
    BuiltinFont, Color, Line, LinePoint, Op, PaintMode, ParsedFont, PdfDocument, PdfPage, PdfSaveOptions, Point,
    Polygon, PolygonRing, Pt, Rgb, TextItem, WindingOrder,
};

pub struct CertificateDocument<'a> {
    pub number: &'a str,
    pub recipient: &'a str,
    pub course: &'a str,
    pub issuer: &'a str,
    pub issued_on: &'a str,
    pub verify_url: &'a str,
}

const WIDTH: f32 = 842.0;
const HEIGHT: f32 = 595.0;
const MARGIN: f32 = 40.0;

/// Renders an A4 landscape certificate with the PDF base-14 fonts, so no font files ship with
/// the app.
pub fn render(certificate: &CertificateDocument<'_>) -> Vec<u8> {
    let navy = rgb(7, 26, 61);
    let gold = rgb(212, 175, 55);
    let muted = rgb(92, 106, 132);

    let mut ops = vec![
        Op::SetFillColor {
            col: rgb(251, 250, 245),
        },
        rectangle(0.0, 0.0, WIDTH, HEIGHT, PaintMode::Fill),
        Op::SetFillColor { col: navy.clone() },
        rectangle(0.0, HEIGHT - 18.0, WIDTH, 18.0, PaintMode::Fill),
        rectangle(0.0, 0.0, WIDTH, 18.0, PaintMode::Fill),
        Op::SetOutlineColor { col: gold.clone() },
        Op::SetOutlineThickness { pt: Pt(2.0) },
        rectangle(
            MARGIN,
            MARGIN,
            WIDTH - MARGIN * 2.0,
            HEIGHT - MARGIN * 2.0,
            PaintMode::Stroke,
        ),
        Op::SetOutlineThickness { pt: Pt(0.75) },
        rectangle(
            MARGIN + 8.0,
            MARGIN + 8.0,
            WIDTH - MARGIN * 2.0 - 16.0,
            HEIGHT - MARGIN * 2.0 - 16.0,
            PaintMode::Stroke,
        ),
    ];

    centered(&mut ops, "ATHENEMY", BuiltinFont::HelveticaBold, 14.0, 488.0, &navy);
    centered(
        &mut ops,
        "Certificate of Completion",
        BuiltinFont::TimesBold,
        36.0,
        440.0,
        &navy,
    );
    centered(
        &mut ops,
        "This certifies that",
        BuiltinFont::Helvetica,
        13.0,
        395.0,
        &muted,
    );
    centered(
        &mut ops,
        certificate.recipient,
        BuiltinFont::TimesBold,
        30.0,
        350.0,
        &navy,
    );
    ops.push(Op::SetOutlineColor { col: gold.clone() });
    ops.push(Op::SetOutlineThickness { pt: Pt(1.0) });
    ops.push(line(WIDTH / 2.0 - 160.0, 338.0, WIDTH / 2.0 + 160.0, 338.0));
    centered(
        &mut ops,
        "has successfully completed",
        BuiltinFont::Helvetica,
        13.0,
        305.0,
        &muted,
    );

    let course_size = if certificate.course.chars().count() > 48 {
        20.0
    } else {
        24.0
    };
    centered(
        &mut ops,
        certificate.course,
        BuiltinFont::TimesBold,
        course_size,
        268.0,
        &navy,
    );

    let left = 170.0;
    let right = WIDTH - 170.0;
    ops.push(line(left - 100.0, 160.0, left + 100.0, 160.0));
    ops.push(line(right - 100.0, 160.0, right + 100.0, 160.0));
    centered_at(
        &mut ops,
        certificate.issued_on,
        BuiltinFont::HelveticaBold,
        12.0,
        left,
        168.0,
        &navy,
    );
    centered_at(
        &mut ops,
        "Date issued",
        BuiltinFont::Helvetica,
        10.0,
        left,
        145.0,
        &muted,
    );
    centered_at(
        &mut ops,
        certificate.issuer,
        BuiltinFont::HelveticaBold,
        12.0,
        right,
        168.0,
        &navy,
    );
    centered_at(
        &mut ops,
        "Instructor",
        BuiltinFont::Helvetica,
        10.0,
        right,
        145.0,
        &muted,
    );

    centered(
        &mut ops,
        &format!("Certificate no. {}", certificate.number),
        BuiltinFont::HelveticaBold,
        10.0,
        92.0,
        &gold,
    );
    centered(
        &mut ops,
        &format!("Verify at {}", certificate.verify_url),
        BuiltinFont::Helvetica,
        9.0,
        76.0,
        &muted,
    );

    let page = PdfPage::new(Pt(WIDTH).into(), Pt(HEIGHT).into(), ops);
    let mut warnings = Vec::new();

    PdfDocument::new(&format!("Certificate {}", certificate.number))
        .with_pages(vec![page])
        .save(&PdfSaveOptions::default(), &mut warnings)
}

fn centered(ops: &mut Vec<Op>, text: &str, font: BuiltinFont, size: f32, y: f32, color: &Color) {
    centered_at(ops, text, font, size, WIDTH / 2.0, y, color);
}

fn centered_at(ops: &mut Vec<Op>, text: &str, font: BuiltinFont, size: f32, center: f32, y: f32, color: &Color) {
    let text = win_ansi(text);
    let x = center - text_width(&text, font, size) / 2.0;

    ops.extend([
        Op::StartTextSection,
        Op::SetFillColor { col: color.clone() },
        Op::SetFontSizeBuiltinFont { size: Pt(size), font },
        Op::SetTextCursor {
            pos: Point { x: Pt(x), y: Pt(y) },
        },
        Op::WriteTextBuiltinFont {
            items: vec![TextItem::Text(text)],
            font,
        },
        Op::EndTextSection,
    ]);
}

/// Base-14 fonts only cover Windows-1252, so anything outside Latin-1 is replaced...
fn win_ansi(text: &str) -> String {
    text.chars().map(|c| if (c as u32) < 256 { c } else { '?' }).collect()
}

fn text_width(text: &str, font: BuiltinFont, size: f32) -> f32 {
    let metrics = font_metrics(font);
    let units: f32 = text
        .chars()
        .map(|c| metrics.advances.get(&c).copied().unwrap_or(metrics.fallback))
        .sum();

    units / metrics.units_per_em * size
}

struct FontMetrics {
    advances: HashMap<char, f32>,
    units_per_em: f32,
    fallback: f32,
}

fn font_metrics(font: BuiltinFont) -> &'static FontMetrics {
    static CACHE: OnceLock<Vec<(BuiltinFont, FontMetrics)>> = OnceLock::new();

    let cache = CACHE.get_or_init(|| {
        [
            BuiltinFont::Helvetica,
            BuiltinFont::HelveticaBold,
            BuiltinFont::TimesBold,
        ]
        .into_iter()
        .map(|font| (font, parse_metrics(font)))
        .collect()
    });

    cache
        .iter()
        .find(|(cached, _)| cached.get_id() == font.get_id())
        .map(|(_, metrics)| metrics)
        .unwrap_or(&cache[0].1)
}

fn parse_metrics(font: BuiltinFont) -> FontMetrics {
    let bytes = font.get_subset_font().bytes;
    let mut warnings = Vec::new();
    let Some(parsed) = ParsedFont::from_bytes(&bytes, 0, &mut warnings) else {
        return FontMetrics {
            advances: HashMap::new(),
            units_per_em: 1000.0,
            fallback: 520.0,
        };
    };

    let units_per_em = f32::from(parsed.font_metrics.units_per_em.max(1));
    let advances: HashMap<char, f32> = (32u8..=255)
        .map(char::from)
        .filter_map(|c| {
            let glyph = parsed.lookup_glyph_index(c as u32)?;
            let advance = parsed.get_horizontal_advance(glyph);
            (advance > 0).then_some((c, f32::from(advance)))
        })
        .collect();
    let fallback = advances.get(&'n').copied().unwrap_or(units_per_em * 0.52);

    FontMetrics {
        advances,
        units_per_em,
        fallback,
    }
}

fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::Rgb(Rgb::new(
        f32::from(r) / 255.0,
        f32::from(g) / 255.0,
        f32::from(b) / 255.0,
        None,
    ))
}

fn point(x: f32, y: f32) -> LinePoint {
    LinePoint {
        p: Point { x: Pt(x), y: Pt(y) },
        bezier: false,
    }
}

fn rectangle(x: f32, y: f32, width: f32, height: f32, mode: PaintMode) -> Op {
    Op::DrawPolygon {
        polygon: Polygon {
            rings: vec![PolygonRing {
                points: vec![
                    point(x, y),
                    point(x + width, y),
                    point(x + width, y + height),
                    point(x, y + height),
                ],
            }],
            mode,
            winding_order: WindingOrder::NonZero,
        },
    }
}

fn line(x1: f32, y1: f32, x2: f32, y2: f32) -> Op {
    Op::DrawLine {
        line: Line {
            points: vec![point(x1, y1), point(x2, y2)],
            is_closed: false,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_a_pdf_document() {
        let bytes = render(&CertificateDocument {
            number: "ATH-2026-ABCDEFGHJK",
            recipient: "Sam Student",
            course: "Foundations of Learning Design",
            issuer: "Iris Instructor",
            issued_on: "December 6, 2026",
            verify_url: "http://localhost/certificates/ATH-2026-ABCDEFGHJK",
        });

        assert!(bytes.starts_with(b"%PDF"));
        assert!(text_width("Athenemy", BuiltinFont::Helvetica, 12.0) > 20.0);
    }
}

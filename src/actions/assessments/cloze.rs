//! Simplified Moodle cloze ("embedded answers") syntax:
//! `{1:SHORTANSWER:=Paris~%50%paris}`, `{2:MULTICHOICE:wrong~=right}`, `{1:NUMERICAL:=3.14:0.01}`.
//! The leading number is the gap's weight, `=` marks a fully correct answer, `%n%` gives partial
//! credit, and `#text` after an answer is per-answer feedback (ignored here).

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PartKind {
    ShortAnswer,
    MultiChoice,
    Numerical,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub text: String,
    pub fraction: f64,
    pub tolerance: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub kind: PartKind,
    pub weight: u32,
    pub answers: Vec<Answer>,
}

pub struct Parsed {
    /// The prompt with each gap replaced by a `{#n}` marker.
    pub text: String,
    pub parts: Vec<Part>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct SyntaxError;

impl Part {
    /// What learners may know about a gap: its kind, weight, and (for multiple choice) the choices.
    pub fn public(&self) -> Value {
        json!({
            "type": self.kind,
            "weight": self.weight,
            "choices": (self.kind == PartKind::MultiChoice)
                .then(|| self.answers.iter().map(|answer| answer.text.clone()).collect::<Vec<_>>()),
        })
    }

    /// The marking key for a gap.
    pub fn key(&self) -> Value {
        json!({
            "type": self.kind,
            "weight": self.weight,
            "answers": self.answers.iter().map(|answer| json!({
                "text": answer.text, "fraction": answer.fraction, "tolerance": answer.tolerance,
            })).collect::<Vec<_>>(),
        })
    }

    pub fn from_key(key: &Value) -> Option<Self> {
        Some(Self {
            kind: serde_json::from_value(key.get("type")?.clone()).ok()?,
            weight: key.get("weight").and_then(Value::as_u64).unwrap_or(1) as u32,
            answers: key
                .get("answers")?
                .as_array()?
                .iter()
                .map(|answer| Answer {
                    text: answer
                        .get("text")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned(),
                    fraction: answer.get("fraction").and_then(Value::as_f64).unwrap_or(0.0),
                    tolerance: answer.get("tolerance").and_then(Value::as_f64).unwrap_or(0.0),
                })
                .collect(),
        })
    }

    /// The fraction (0–1) a learner's response earns on this gap.
    pub fn grade(&self, response: &Value) -> f64 {
        match self.kind {
            PartKind::MultiChoice => response
                .as_i64()
                .or_else(|| response.as_str().and_then(|text| text.trim().parse().ok()))
                .and_then(|index| usize::try_from(index).ok())
                .and_then(|index| self.answers.get(index))
                .map_or(0.0, |answer| answer.fraction),
            PartKind::ShortAnswer => {
                let given = normalize(response.as_str().unwrap_or_default());
                if given.is_empty() {
                    return 0.0;
                }
                self.answers
                    .iter()
                    .filter(|answer| answer.text == "*" || normalize(&answer.text) == given)
                    .map(|answer| answer.fraction)
                    .fold(0.0, f64::max)
            }
            PartKind::Numerical => {
                let Some(given) = response
                    .as_f64()
                    .or_else(|| response.as_str().and_then(|text| text.trim().parse().ok()))
                else {
                    return 0.0;
                };
                self.answers
                    .iter()
                    .filter(|answer| {
                        answer
                            .text
                            .parse::<f64>()
                            .is_ok_and(|value| (given - value).abs() <= answer.tolerance + 1e-9)
                    })
                    .map(|answer| answer.fraction)
                    .fold(0.0, f64::max)
            }
        }
    }

    /// The fully correct answer as a learner would give it, for review screens.
    pub fn best(&self) -> Value {
        let best = self
            .answers
            .iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| a.fraction.total_cmp(&b.fraction));
        match (self.kind, best) {
            (PartKind::MultiChoice, Some((index, _))) => json!(index),
            (_, Some((_, answer))) => json!(answer.text),
            _ => Value::Null,
        }
    }
}

pub fn parse(source: &str) -> Result<Parsed, SyntaxError> {
    let mut text = String::with_capacity(source.len());
    let mut parts = Vec::new();
    let mut rest = source;

    while let Some(start) = find_gap(rest) {
        text.push_str(&rest[..start]);
        let body_start = start + 1;
        let end = closing_brace(&rest[body_start..]).ok_or(SyntaxError)?;
        let body = &rest[body_start..body_start + end];
        parts.push(parse_part(body)?);
        text.push_str(&format!("{{#{}}}", parts.len()));
        rest = &rest[body_start + end + 1..];
    }
    text.push_str(rest);

    Ok(Parsed { text, parts })
}

/// Rebuilds cloze source from its parsed gaps, for export.
pub fn to_source(text: &str, parts: &[Part]) -> String {
    let mut out = text.to_owned();
    for (index, part) in parts.iter().enumerate() {
        let kind = match part.kind {
            PartKind::ShortAnswer => "SHORTANSWER",
            PartKind::MultiChoice => "MULTICHOICE",
            PartKind::Numerical => "NUMERICAL",
        };
        let answers: Vec<String> = part
            .answers
            .iter()
            .map(|answer| {
                let prefix = if (answer.fraction - 1.0).abs() < 1e-9 {
                    "=".to_owned()
                } else if answer.fraction > 0.0 {
                    format!("%{}%", (answer.fraction * 100.0).round())
                } else {
                    String::new()
                };
                let tolerance = if part.kind == PartKind::Numerical && answer.tolerance > 0.0 {
                    format!(":{}", answer.tolerance)
                } else {
                    String::new()
                };
                format!("{prefix}{}{tolerance}", escape(&answer.text))
            })
            .collect();
        out = out.replacen(
            &format!("{{#{}}}", index + 1),
            &format!("{{{}:{kind}:{}}}", part.weight, answers.join("~")),
            1,
        );
    }
    out
}

/// A gap starts at `{` followed by a weight digit and `:`; anything else is literal text.
fn find_gap(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'\\' {
            index += 2;
            continue;
        }
        if bytes[index] == b'{' {
            let digits = bytes[index + 1..].iter().take_while(|b| b.is_ascii_digit()).count();
            let after = index + 1 + digits;
            if bytes.get(after) == Some(&b':') {
                return Some(index);
            }
        }
        index += 1;
    }
    None
}

fn closing_brace(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'\\' => index += 2,
            b'}' => return Some(index),
            _ => index += 1,
        }
    }
    None
}

fn parse_part(body: &str) -> Result<Part, SyntaxError> {
    let (weight, rest) = body.split_once(':').ok_or(SyntaxError)?;
    let weight: u32 = if weight.is_empty() {
        1
    } else {
        weight.parse().map_err(|_| SyntaxError)?
    };
    let (kind, answers) = rest.split_once(':').ok_or(SyntaxError)?;
    let kind = match kind.to_ascii_uppercase().as_str() {
        "SHORTANSWER" | "SA" | "MW" | "SHORTANSWER_C" | "SAC" | "MWC" => PartKind::ShortAnswer,
        "MULTICHOICE" | "MC" | "MULTICHOICE_V" | "MCV" | "MULTICHOICE_H" | "MCH" | "MULTICHOICE_S" | "MCS" => {
            PartKind::MultiChoice
        }
        "NUMERICAL" | "NM" => PartKind::Numerical,
        _ => return Err(SyntaxError),
    };

    let mut parsed = Vec::new();
    for raw in split_unescaped(answers, '~') {
        let raw = split_unescaped(&raw, '#').into_iter().next().unwrap_or_default();
        let (fraction, rest) = if let Some(rest) = raw.strip_prefix('=') {
            (1.0, rest.to_owned())
        } else if let Some(rest) = raw.strip_prefix('%') {
            let (percent, rest) = rest.split_once('%').ok_or(SyntaxError)?;
            (
                percent.trim().parse::<f64>().map_err(|_| SyntaxError)? / 100.0,
                rest.to_owned(),
            )
        } else {
            (0.0, raw.clone())
        };
        let (text, tolerance) = match kind {
            PartKind::Numerical => match rest.split_once(':') {
                Some((value, tolerance)) => (value.to_owned(), tolerance.trim().parse().map_err(|_| SyntaxError)?),
                None => (rest, 0.0),
            },
            _ => (rest, 0.0),
        };
        let text = unescape(text.trim());
        if kind == PartKind::Numerical && text != "*" && text.parse::<f64>().is_err() {
            return Err(SyntaxError);
        }
        parsed.push(Answer {
            text,
            fraction: fraction.clamp(0.0, 1.0),
            tolerance,
        });
    }
    if parsed.is_empty() || !parsed.iter().any(|answer| answer.fraction > 0.0) {
        return Err(SyntaxError);
    }

    Ok(Part {
        kind,
        weight: weight.max(1),
        answers: parsed,
    })
}

fn split_unescaped(text: &str, separator: char) -> Vec<String> {
    let mut parts = vec![String::new()];
    let mut chars = text.chars();
    while let Some(character) = chars.next() {
        if character == '\\' {
            parts.last_mut().expect("non-empty").push(character);
            if let Some(next) = chars.next() {
                parts.last_mut().expect("non-empty").push(next);
            }
        } else if character == separator {
            parts.push(String::new());
        } else {
            parts.last_mut().expect("non-empty").push(character);
        }
    }
    parts
}

fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(character) = chars.next() {
        if character == '\\' {
            if let Some(next) = chars.next() {
                out.push(next);
            }
        } else {
            out.push(character);
        }
    }
    out
}

fn escape(text: &str) -> String {
    text.chars()
        .flat_map(|character| match character {
            '}' | '~' | '#' | '\\' | '=' | ':' | '%' => vec!['\\', character],
            other => vec![other],
        })
        .collect()
}

fn normalize(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_gaps_and_grades_partial_credit() {
        let parsed = parse("Capital of France: {1:SHORTANSWER:=Paris~%50%paris city}. Pi is {2:NUMERICAL:=3.14:0.01}. Pick {1:MC:wrong~=right}.")
            .expect("valid cloze");

        assert_eq!(parsed.text, "Capital of France: {#1}. Pi is {#2}. Pick {#3}.");
        assert_eq!(parsed.parts.len(), 3);
        assert_eq!(parsed.parts[0].grade(&json!("  PARIS ")), 1.0);
        assert_eq!(parsed.parts[0].grade(&json!("paris city")), 0.5);
        assert_eq!(parsed.parts[1].weight, 2);
        assert_eq!(parsed.parts[1].grade(&json!("3.145")), 1.0);
        assert_eq!(parsed.parts[1].grade(&json!("3.2")), 0.0);
        assert_eq!(parsed.parts[2].grade(&json!(1)), 1.0);
        assert_eq!(parsed.parts[2].best(), json!(1));
    }

    #[test]
    fn round_trips_through_source() {
        let source = "A {1:SHORTANSWER:=cat~%50%kitten} and {2:NUMERICAL:=2:0.5}.";
        let parsed = parse(source).expect("valid");
        let rebuilt = to_source(&parsed.text, &parsed.parts);
        let again = parse(&rebuilt).expect("still valid");

        assert_eq!(again.parts, parsed.parts);
    }

    #[test]
    fn rejects_gaps_without_a_correct_answer() {
        assert!(parse("{1:SHORTANSWER:cat~dog}").is_err());
        assert!(parse("{1:NUMERICAL:=abc}").is_err());
        assert!(parse("{1:SHORTANSWER:=cat").is_err());
    }
}

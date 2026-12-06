//! Moodle XML and GIFT import/export for question banks. Both map onto the app's question types;
//! anything a format can't express is skipped on import and reported back.

use quick_xml::events::Event;
use quick_xml::reader::Reader;
use serde_json::{Value, json};

use crate::actions::assessments::questions::{self, Draft};
use crate::models::QuestionType;

/// A question ready to store: the same shape the bank editor produces.
#[derive(Clone, Debug, PartialEq)]
pub struct Portable {
    pub kind: QuestionType,
    pub name: Option<String>,
    pub prompt: String,
    pub options: Value,
    pub correct_answers: Value,
    pub explanation: Option<String>,
    pub points: i32,
}

pub struct Imported {
    pub questions: Vec<Portable>,
    pub skipped: Vec<String>,
}

// ---------------------------------------------------------------------------------------------
// Moodle XML
// ---------------------------------------------------------------------------------------------

#[derive(Default, Debug)]
struct Node {
    name: String,
    attrs: Vec<(String, String)>,
    text: String,
    children: Vec<Node>,
}

impl Node {
    fn child(&self, name: &str) -> Option<&Node> {
        self.children.iter().find(|child| child.name == name)
    }

    fn children<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Node> {
        self.children.iter().filter(move |child| child.name == name)
    }

    fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }

    /// The `<text>` inside a Moodle field like `<questiontext><text>…</text></questiontext>`.
    fn field(&self, name: &str) -> Option<String> {
        let node = self.child(name)?;
        let text = node.child("text").map_or(node.text.as_str(), |text| text.text.as_str());
        Some(strip_html(text.trim()))
    }
}

fn parse_xml(source: &str) -> Result<Node, String> {
    let mut reader = Reader::from_str(source);
    let mut stack: Vec<Node> = vec![Node::default()];
    let invalid = || "The file isn't valid Moodle XML.".to_owned();

    loop {
        match reader.read_event().map_err(|_| invalid())? {
            Event::DocType(_) => return Err(invalid()),
            Event::Start(element) => {
                let mut node = Node {
                    name: String::from_utf8_lossy(element.local_name().as_ref()).into_owned(),
                    ..Node::default()
                };
                for attribute in element.attributes().flatten() {
                    node.attrs.push((
                        String::from_utf8_lossy(attribute.key.local_name().as_ref()).into_owned(),
                        attribute.unescape_value().map_err(|_| invalid())?.into_owned(),
                    ));
                }
                stack.push(node);
                if stack.len() > 64 {
                    return Err(invalid());
                }
            }
            Event::Empty(element) => {
                let mut node = Node {
                    name: String::from_utf8_lossy(element.local_name().as_ref()).into_owned(),
                    ..Node::default()
                };
                for attribute in element.attributes().flatten() {
                    node.attrs.push((
                        String::from_utf8_lossy(attribute.key.local_name().as_ref()).into_owned(),
                        attribute.unescape_value().map_err(|_| invalid())?.into_owned(),
                    ));
                }
                stack.last_mut().ok_or_else(invalid)?.children.push(node);
            }
            Event::Text(text) => {
                stack
                    .last_mut()
                    .ok_or_else(invalid)?
                    .text
                    .push_str(&text.decode().map_err(|_| invalid())?);
            }
            Event::CData(data) => {
                stack
                    .last_mut()
                    .ok_or_else(invalid)?
                    .text
                    .push_str(&String::from_utf8_lossy(&data.into_inner()));
            }
            Event::GeneralRef(reference) => {
                let character = match reference.resolve_char_ref().map_err(|_| invalid())? {
                    Some(character) => character,
                    None => match reference.decode().map_err(|_| invalid())?.as_ref() {
                        "amp" => '&',
                        "lt" => '<',
                        "gt" => '>',
                        "quot" => '"',
                        "apos" => '\'',
                        _ => return Err(invalid()),
                    },
                };
                stack.last_mut().ok_or_else(invalid)?.text.push(character);
            }
            Event::End(_) => {
                let node = stack.pop().ok_or_else(invalid)?;
                stack.last_mut().ok_or_else(invalid)?.children.push(node);
            }
            Event::Eof => break,
            _ => {}
        }
    }

    stack.pop().ok_or_else(invalid)
}

pub fn import_moodle_xml(source: &str) -> Result<Imported, String> {
    let root = parse_xml(source)?;
    let quiz = root.child("quiz").ok_or("The file has no <quiz> element.")?;
    let mut imported = Imported {
        questions: Vec::new(),
        skipped: Vec::new(),
    };

    for (index, node) in quiz.children("question").enumerate() {
        let kind = node.attr("type").unwrap_or_default();
        if kind == "category" {
            continue;
        }
        let name = node
            .child("name")
            .and_then(|name| name.field("text").or_else(|| Some(name.text.trim().to_owned())));
        let label = name.clone().unwrap_or_else(|| format!("question {}", index + 1));
        match moodle_question(kind, node, name) {
            Ok(question) => imported.questions.push(question),
            Err(reason) => imported.skipped.push(format!("{label}: {reason}")),
        }
    }

    Ok(imported)
}

fn moodle_question(kind: &str, node: &Node, name: Option<String>) -> Result<Portable, String> {
    let prompt = node.field("questiontext").unwrap_or_default();
    let explanation = node.field("generalfeedback").filter(|text| !text.is_empty());
    let points = node
        .child("defaultgrade")
        .and_then(|grade| grade.text.trim().parse::<f64>().ok())
        .map_or(1, |grade| grade.round().clamp(0.0, 1000.0) as i32);
    let answers: Vec<(String, f64, &Node)> = node
        .children("answer")
        .map(|answer| {
            let fraction = answer
                .attr("fraction")
                .and_then(|f| f.parse::<f64>().ok())
                .unwrap_or(0.0)
                / 100.0;
            (
                answer.field("text").unwrap_or_else(|| answer.text.trim().to_owned()),
                fraction,
                answer,
            )
        })
        .collect();

    let mut draft = Draft {
        prompt: prompt.clone(),
        ..Draft::default()
    };
    let kind = match kind {
        "multichoice" => {
            let single = node.child("single").is_none_or(|single| single.text.trim() != "false");
            draft.options = answers.iter().map(|(text, _, _)| text.clone()).collect();
            if single {
                draft.correct = best_index(&answers).into_iter().collect();
                QuestionType::MultipleChoice
            } else {
                draft.correct = answers
                    .iter()
                    .enumerate()
                    .filter(|(_, (_, fraction, _))| *fraction > 0.0)
                    .map(|(index, _)| index as i64)
                    .collect();
                QuestionType::MultipleSelect
            }
        }
        "truefalse" => {
            let true_right = answers
                .iter()
                .find(|(text, _, _)| text.eq_ignore_ascii_case("true"))
                .is_some_and(|(_, fraction, _)| *fraction > 0.0);
            draft.correct = vec![if true_right { 0 } else { 1 }];
            QuestionType::TrueFalse
        }
        "shortanswer" => {
            draft.accepted = answers
                .iter()
                .filter(|(_, fraction, _)| *fraction >= 1.0)
                .map(|(text, _, _)| text.clone())
                .collect();
            QuestionType::ShortAnswer
        }
        "essay" => QuestionType::LongAnswer,
        "numerical" => {
            let (text, _, answer) = answers
                .iter()
                .find(|(_, fraction, _)| *fraction >= 1.0)
                .ok_or("no fully correct answer")?;
            draft.numeric_answer = text.parse().ok();
            draft.tolerance = answer.child("tolerance").and_then(|t| t.text.trim().parse().ok());
            draft.units = node
                .child("units")
                .map(|units| {
                    units
                        .children("unit")
                        .filter_map(|unit| {
                            Some((
                                unit.child("unit_name")?.text.trim().to_owned(),
                                unit.child("multiplier")?.text.trim().parse().ok()?,
                            ))
                        })
                        .collect()
                })
                .unwrap_or_default();
            QuestionType::Numerical
        }
        "matching" => {
            for pair in node.children("subquestion") {
                let stem = pair.field("text").unwrap_or_else(|| pair.text.trim().to_owned());
                let answer = pair
                    .child("answer")
                    .and_then(|answer| answer.field("text"))
                    .unwrap_or_default();
                let index = match draft.options.iter().position(|option| *option == answer) {
                    Some(index) => index,
                    None => {
                        draft.options.push(answer);
                        draft.options.len() - 1
                    }
                };
                if stem.is_empty() {
                    continue;
                }
                draft.stems.push(stem);
                draft.correct.push(index as i64);
            }
            QuestionType::Matching
        }
        "ordering" => {
            draft.options = answers.iter().map(|(text, _, _)| text.clone()).collect();
            QuestionType::Ordering
        }
        "cloze" => QuestionType::Cloze,
        "ddwtos" | "gapselect" => {
            draft.options = node
                .children("dragbox")
                .chain(node.children("selectoption"))
                .filter_map(|choice| choice.field("text"))
                .collect();
            draft.prompt = prompt.clone();
            QuestionType::DragDropText
        }
        other => return Err(format!("type \"{other}\" isn't supported")),
    };

    let normalized = questions::normalize(kind, &draft).map_err(|(_, message)| message.to_owned())?;
    Ok(Portable {
        kind,
        name,
        prompt: draft.prompt,
        options: normalized.options,
        correct_answers: normalized.correct_answers,
        explanation,
        points,
    })
}

pub fn export_moodle_xml(questions: &[Portable]) -> String {
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<quiz>\n");
    for (index, question) in questions.iter().enumerate() {
        let name = question
            .name
            .clone()
            .unwrap_or_else(|| format!("Question {}", index + 1));
        let kind = match question.kind {
            QuestionType::MultipleChoice | QuestionType::MultipleSelect => "multichoice",
            QuestionType::TrueFalse => "truefalse",
            QuestionType::ShortAnswer => "shortanswer",
            QuestionType::LongAnswer => "essay",
            QuestionType::Numerical => "numerical",
            QuestionType::Matching => "matching",
            QuestionType::Ordering => "ordering",
            QuestionType::Cloze => "cloze",
            QuestionType::DragDropText => "ddwtos",
        };
        out.push_str(&format!("  <question type=\"{kind}\">\n"));
        out.push_str(&format!("    <name><text>{}</text></name>\n", xml(&name)));
        out.push_str(&format!(
            "    <questiontext format=\"plain_text\"><text>{}</text></questiontext>\n",
            xml(&question.prompt)
        ));
        if let Some(explanation) = &question.explanation {
            out.push_str(&format!(
                "    <generalfeedback format=\"plain_text\"><text>{}</text></generalfeedback>\n",
                xml(explanation)
            ));
        }
        out.push_str(&format!("    <defaultgrade>{}</defaultgrade>\n", question.points));

        let options = questions::strings(Some(&question.options));
        let correct = questions::indexes(&question.correct_answers);
        match question.kind {
            QuestionType::MultipleChoice | QuestionType::MultipleSelect => {
                let single = question.kind == QuestionType::MultipleChoice;
                out.push_str(&format!("    <single>{single}</single>\n"));
                let share = if correct.is_empty() {
                    0.0
                } else {
                    100.0 / correct.len() as f64
                };
                for (index, option) in options.iter().enumerate() {
                    let fraction = if correct.contains(&(index as i64)) {
                        if single { 100.0 } else { share }
                    } else {
                        0.0
                    };
                    out.push_str(&answer_xml(option, fraction, ""));
                }
            }
            QuestionType::TrueFalse => {
                let truth = correct.first().copied() == Some(0);
                out.push_str(&answer_xml("true", if truth { 100.0 } else { 0.0 }, ""));
                out.push_str(&answer_xml("false", if truth { 0.0 } else { 100.0 }, ""));
            }
            QuestionType::ShortAnswer => {
                for accepted in questions::strings(Some(&question.correct_answers)) {
                    out.push_str(&answer_xml(&accepted, 100.0, ""));
                }
            }
            QuestionType::Numerical => {
                for key in question.correct_answers.as_array().into_iter().flatten() {
                    let value = key.get("value").and_then(Value::as_f64).unwrap_or(0.0);
                    let tolerance = key.get("tolerance").and_then(Value::as_f64).unwrap_or(0.0);
                    out.push_str(&answer_xml(
                        &value.to_string(),
                        100.0,
                        &format!("<tolerance>{tolerance}</tolerance>"),
                    ));
                }
                let units = question
                    .options
                    .get("units")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                if !units.is_empty() {
                    out.push_str("    <units>\n");
                    for unit in units {
                        out.push_str(&format!(
                            "      <unit><multiplier>{}</multiplier><unit_name>{}</unit_name></unit>\n",
                            unit.get("multiplier").and_then(Value::as_f64).unwrap_or(1.0),
                            xml(unit.get("unit").and_then(Value::as_str).unwrap_or_default())
                        ));
                    }
                    out.push_str("    </units>\n");
                }
            }
            QuestionType::Matching => {
                let stems = questions::strings(question.options.get("stems"));
                let choices = questions::strings(question.options.get("choices"));
                for (stem, answer) in stems.iter().zip(&correct) {
                    let answer = choices.get(*answer as usize).cloned().unwrap_or_default();
                    out.push_str(&format!(
                        "    <subquestion format=\"plain_text\"><text>{}</text><answer><text>{}</text></answer></subquestion>\n",
                        xml(stem),
                        xml(&answer)
                    ));
                }
                for (index, choice) in choices.iter().enumerate() {
                    if !correct.contains(&(index as i64)) {
                        out.push_str(&format!(
                            "    <subquestion format=\"plain_text\"><text></text><answer><text>{}</text></answer></subquestion>\n",
                            xml(choice)
                        ));
                    }
                }
            }
            QuestionType::Ordering => {
                for (index, item) in questions::strings(question.options.get("items")).iter().enumerate() {
                    out.push_str(&answer_xml(item, (index + 1) as f64, ""));
                }
            }
            QuestionType::DragDropText => {
                for choice in questions::strings(question.options.get("choices")) {
                    out.push_str(&format!(
                        "    <dragbox><text>{}</text><group>1</group></dragbox>\n",
                        xml(&choice)
                    ));
                }
            }
            QuestionType::Cloze | QuestionType::LongAnswer => {}
        }
        out.push_str("  </question>\n");
    }
    out.push_str("</quiz>\n");
    out
}

fn answer_xml(text: &str, fraction: f64, extra: &str) -> String {
    format!(
        "    <answer fraction=\"{}\" format=\"plain_text\"><text>{}</text>{extra}</answer>\n",
        trim_float(fraction),
        xml(text)
    )
}

fn best_index(answers: &[(String, f64, &Node)]) -> Option<i64> {
    answers
        .iter()
        .enumerate()
        .filter(|(_, (_, fraction, _))| *fraction > 0.0)
        .max_by(|(_, a), (_, b)| a.1.total_cmp(&b.1))
        .map(|(index, _)| index as i64)
}

// ---------------------------------------------------------------------------------------------
// GIFT
// ---------------------------------------------------------------------------------------------

pub fn import_gift(source: &str) -> Imported {
    let mut imported = Imported {
        questions: Vec::new(),
        skipped: Vec::new(),
    };

    for (index, block) in gift_blocks(source).into_iter().enumerate() {
        let label = format!("question {}", index + 1);
        match gift_question(&block) {
            Ok(Some(question)) => imported.questions.push(question),
            Ok(None) => {}
            Err(reason) => imported.skipped.push(format!("{label}: {reason}")),
        }
    }

    imported
}

fn gift_blocks(source: &str) -> Vec<String> {
    let mut blocks = Vec::new();
    let mut current = String::new();
    for line in source.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("//") {
            continue;
        }
        if trimmed.is_empty() {
            if !current.trim().is_empty() {
                blocks.push(std::mem::take(&mut current));
            }
            continue;
        }
        current.push_str(line);
        current.push('\n');
    }
    if !current.trim().is_empty() {
        blocks.push(current);
    }
    blocks
}

fn gift_question(block: &str) -> Result<Option<Portable>, String> {
    let block = block.trim();
    if block.starts_with("$CATEGORY") {
        return Ok(None);
    }

    let (name, body) = match block.strip_prefix("::").and_then(|rest| rest.split_once("::")) {
        Some((name, body)) => (Some(gift_unescape(name.trim())), body.trim()),
        None => (None, block),
    };
    let open = find_unescaped(body, '{').ok_or("no answer block")?;
    let close = rfind_unescaped(body, '}').ok_or("unclosed answer block")?;
    if close < open {
        return Err("unclosed answer block".into());
    }
    let before = body[..open].trim();
    let after = body[close + 1..].trim();
    let prompt = gift_unescape(strip_format(&format!("{before} {after}")).trim());
    let answer = body[open + 1..close].trim();

    let (answer, explanation) = match answer.split_once("####") {
        Some((answer, feedback)) => (
            answer.trim(),
            Some(gift_unescape(feedback.trim())).filter(|text| !text.is_empty()),
        ),
        None => (answer, None),
    };

    let mut draft = Draft {
        prompt: prompt.clone(),
        ..Draft::default()
    };

    let kind = if answer.is_empty() {
        QuestionType::LongAnswer
    } else if matches!(answer.to_ascii_uppercase().as_str(), "T" | "TRUE" | "F" | "FALSE")
        || answer.to_ascii_uppercase().starts_with("T#")
        || answer.to_ascii_uppercase().starts_with("F#")
        || answer.to_ascii_uppercase().starts_with("TRUE#")
        || answer.to_ascii_uppercase().starts_with("FALSE#")
    {
        let truth = answer.to_ascii_uppercase().starts_with('T');
        draft.correct = vec![if truth { 0 } else { 1 }];
        QuestionType::TrueFalse
    } else if let Some(numeric) = answer.strip_prefix('#') {
        let first = split_choices(numeric)
            .into_iter()
            .map(|(marker, text)| (marker, text.trim_start_matches('=').to_owned()))
            .find(|(_, text)| !text.is_empty())
            .map(|(_, text)| text)
            .unwrap_or_else(|| numeric.trim().to_owned());
        let first = first.split('#').next().unwrap_or_default().trim().to_owned();
        let (value, tolerance) = match first.split_once(':') {
            Some((value, tolerance)) => (value.trim().parse().ok(), tolerance.trim().parse().ok()),
            None => match first.split_once("..") {
                Some((low, high)) => {
                    let (low, high): (f64, f64) = (
                        low.trim().parse().map_err(|_| "bad range")?,
                        high.trim().parse().map_err(|_| "bad range")?,
                    );
                    (Some((low + high) / 2.0), Some((high - low).abs() / 2.0))
                }
                None => (first.parse().ok(), Some(0.0)),
            },
        };
        draft.numeric_answer = value;
        draft.tolerance = tolerance;
        QuestionType::Numerical
    } else {
        let choices = split_choices(answer);
        if choices.iter().any(|(_, text)| text.contains("->")) {
            for (_, text) in &choices {
                let (stem, match_to) = text.split_once("->").ok_or("matching pairs need ->")?;
                let match_to = gift_unescape(match_to.trim());
                let index = match draft.options.iter().position(|option| *option == match_to) {
                    Some(index) => index,
                    None => {
                        draft.options.push(match_to);
                        draft.options.len() - 1
                    }
                };
                let stem = gift_unescape(stem.trim());
                if !stem.is_empty() {
                    draft.stems.push(stem);
                    draft.correct.push(index as i64);
                }
            }
            QuestionType::Matching
        } else if choices.iter().all(|(marker, _)| *marker == '=') {
            draft.accepted = choices
                .iter()
                .map(|(_, text)| gift_unescape(&strip_feedback(text)))
                .collect();
            QuestionType::ShortAnswer
        } else {
            let weighted: Vec<(String, f64)> = choices
                .iter()
                .map(|(marker, text)| {
                    let text = strip_feedback(text);
                    match (marker, text.strip_prefix('%')) {
                        (_, Some(rest)) => {
                            let (percent, text) = rest.split_once('%').unwrap_or(("0", rest));
                            (
                                gift_unescape(text.trim()),
                                percent.trim().parse::<f64>().unwrap_or(0.0) / 100.0,
                            )
                        }
                        ('=', None) => (gift_unescape(&text), 1.0),
                        _ => (gift_unescape(&text), 0.0),
                    }
                })
                .collect();
            draft.options = weighted.iter().map(|(text, _)| text.clone()).collect();
            let right: Vec<i64> = weighted
                .iter()
                .enumerate()
                .filter(|(_, (_, fraction))| *fraction > 0.0)
                .map(|(index, _)| index as i64)
                .collect();
            draft.correct = right.clone();
            if right.len() > 1 || choices.iter().any(|(_, text)| text.starts_with('%')) {
                QuestionType::MultipleSelect
            } else {
                QuestionType::MultipleChoice
            }
        }
    };

    let normalized = questions::normalize(kind, &draft).map_err(|(_, message)| message.to_owned())?;
    Ok(Some(Portable {
        kind,
        name,
        prompt: draft.prompt,
        options: normalized.options,
        correct_answers: normalized.correct_answers,
        explanation,
        points: 1,
    }))
}

pub fn export_gift(questions: &[Portable]) -> (String, usize) {
    let mut out = String::new();
    let mut skipped = 0;
    for (index, question) in questions.iter().enumerate() {
        let options = questions::strings(Some(&question.options));
        let correct = questions::indexes(&question.correct_answers);
        let body = match question.kind {
            QuestionType::MultipleChoice => options
                .iter()
                .enumerate()
                .map(|(i, option)| {
                    format!(
                        "{}{}",
                        if correct.contains(&(i as i64)) { "=" } else { "~" },
                        gift(option)
                    )
                })
                .collect::<Vec<_>>()
                .join(" "),
            QuestionType::MultipleSelect => {
                let share = 100.0 / correct.len().max(1) as f64;
                let penalty = 100.0 / (options.len() - correct.len()).max(1) as f64;
                options
                    .iter()
                    .enumerate()
                    .map(|(i, option)| {
                        let percent = if correct.contains(&(i as i64)) { share } else { -penalty };
                        format!("~%{}%{}", trim_float(percent), gift(option))
                    })
                    .collect::<Vec<_>>()
                    .join(" ")
            }
            QuestionType::TrueFalse => (if correct.first().copied() == Some(0) {
                "TRUE"
            } else {
                "FALSE"
            })
            .to_owned(),
            QuestionType::ShortAnswer => questions::strings(Some(&question.correct_answers))
                .iter()
                .map(|answer| format!("={}", gift(answer)))
                .collect::<Vec<_>>()
                .join(" "),
            QuestionType::LongAnswer => String::new(),
            QuestionType::Numerical => {
                let key = question.correct_answers.get(0).cloned().unwrap_or(json!({}));
                format!(
                    "#{}:{}",
                    key.get("value").and_then(Value::as_f64).unwrap_or(0.0),
                    key.get("tolerance").and_then(Value::as_f64).unwrap_or(0.0)
                )
            }
            QuestionType::Matching => {
                let stems = questions::strings(question.options.get("stems"));
                let choices = questions::strings(question.options.get("choices"));
                stems
                    .iter()
                    .zip(&correct)
                    .map(|(stem, answer)| {
                        format!(
                            "={} -> {}",
                            gift(stem),
                            gift(choices.get(*answer as usize).map_or("", String::as_str))
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(" ")
            }
            QuestionType::Ordering | QuestionType::Cloze | QuestionType::DragDropText => {
                skipped += 1;
                continue;
            }
        };
        let name = question.name.clone().unwrap_or_else(|| format!("Q{}", index + 1));
        let feedback = question
            .explanation
            .as_ref()
            .map(|text| format!(" ####{}", gift(text)))
            .unwrap_or_default();
        out.push_str(&format!(
            "::{}::{} {{{body}{feedback}}}\n\n",
            gift(&name),
            gift(&question.prompt)
        ));
    }
    (out, skipped)
}

fn split_choices(answer: &str) -> Vec<(char, String)> {
    let mut choices: Vec<(char, String)> = Vec::new();
    let mut escaped = false;
    for character in answer.chars() {
        if escaped {
            if let Some((_, text)) = choices.last_mut() {
                text.push('\\');
                text.push(character);
            }
            escaped = false;
            continue;
        }
        match character {
            '\\' => escaped = true,
            '=' | '~' => choices.push((character, String::new())),
            other => {
                if let Some((_, text)) = choices.last_mut() {
                    text.push(other);
                }
            }
        }
    }
    choices
        .into_iter()
        .map(|(marker, text)| (marker, text.trim().to_owned()))
        .collect()
}

fn strip_feedback(text: &str) -> String {
    match find_unescaped(text, '#') {
        Some(index) => text[..index].trim().to_owned(),
        None => text.trim().to_owned(),
    }
}

fn strip_format(text: &str) -> String {
    let trimmed = text.trim_start();
    if trimmed.starts_with('[')
        && let Some(end) = trimmed.find(']')
    {
        return trimmed[end + 1..].to_owned();
    }
    text.to_owned()
}

fn find_unescaped(text: &str, needle: char) -> Option<usize> {
    let mut escaped = false;
    for (index, character) in text.char_indices() {
        if escaped {
            escaped = false;
        } else if character == '\\' {
            escaped = true;
        } else if character == needle {
            return Some(index);
        }
    }
    None
}

fn rfind_unescaped(text: &str, needle: char) -> Option<usize> {
    let mut found = None;
    let mut escaped = false;
    for (index, character) in text.char_indices() {
        if escaped {
            escaped = false;
        } else if character == '\\' {
            escaped = true;
        } else if character == needle {
            found = Some(index);
        }
    }
    found
}

fn gift(text: &str) -> String {
    text.chars()
        .flat_map(|character| match character {
            '~' | '=' | '#' | '{' | '}' | ':' => vec!['\\', character],
            '\n' => vec!['\\', 'n'],
            other => vec![other],
        })
        .collect()
}

fn gift_unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(character) = chars.next() {
        if character == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some(next) => out.push(next),
                None => {}
            }
        } else {
            out.push(character);
        }
    }
    out
}

fn xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn strip_html(text: &str) -> String {
    if !text.contains('<') {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len());
    let mut in_tag = false;
    for character in text.chars() {
        match character {
            '<' => in_tag = true,
            '>' => in_tag = false,
            c if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&nbsp;", " ").trim().to_owned()
}

fn trim_float(value: f64) -> String {
    let text = format!("{value:.5}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<Portable> {
        let make = |kind, draft: Draft, name: &str| {
            let normalized = questions::normalize(kind, &draft).expect("valid");
            Portable {
                kind,
                name: Some(name.to_owned()),
                prompt: draft.prompt.clone(),
                options: normalized.options,
                correct_answers: normalized.correct_answers,
                explanation: Some("Because.".into()),
                points: 2,
            }
        };
        vec![
            make(
                QuestionType::MultipleChoice,
                Draft {
                    prompt: "Pick gold".into(),
                    options: vec!["Gold".into(), "Navy & white".into()],
                    correct: vec![0],
                    ..Draft::default()
                },
                "mc",
            ),
            make(
                QuestionType::MultipleSelect,
                Draft {
                    prompt: "Primes?".into(),
                    options: vec!["2".into(), "3".into(), "4".into()],
                    correct: vec![0, 1],
                    ..Draft::default()
                },
                "ms",
            ),
            make(
                QuestionType::TrueFalse,
                Draft {
                    prompt: "Sky is blue".into(),
                    correct: vec![0],
                    ..Draft::default()
                },
                "tf",
            ),
            make(
                QuestionType::ShortAnswer,
                Draft {
                    prompt: "Capital of France".into(),
                    accepted: vec!["Paris".into()],
                    ..Draft::default()
                },
                "sa",
            ),
            make(
                QuestionType::Numerical,
                Draft {
                    prompt: "Pi".into(),
                    numeric_answer: Some(2.75),
                    tolerance: Some(0.01),
                    ..Draft::default()
                },
                "num",
            ),
            make(
                QuestionType::Matching,
                Draft {
                    prompt: "Match capitals".into(),
                    stems: vec!["France".into(), "Japan".into()],
                    options: vec!["Paris".into(), "Tokyo".into()],
                    correct: vec![0, 1],
                    ..Draft::default()
                },
                "match",
            ),
            make(
                QuestionType::LongAnswer,
                Draft {
                    prompt: "Discuss".into(),
                    ..Draft::default()
                },
                "essay",
            ),
        ]
    }

    #[test]
    fn moodle_xml_round_trips() {
        let mut questions = sample();
        questions.push({
            let draft = Draft {
                prompt: "Order".into(),
                options: vec!["a".into(), "b".into(), "c".into()],
                ..Draft::default()
            };
            let normalized = questions::normalize(QuestionType::Ordering, &draft).expect("valid");
            Portable {
                kind: QuestionType::Ordering,
                name: Some("ord".into()),
                prompt: draft.prompt,
                options: normalized.options,
                correct_answers: normalized.correct_answers,
                explanation: None,
                points: 1,
            }
        });
        questions.push({
            let draft = Draft {
                prompt: "Paris is in {1:SHORTANSWER:=France~%50%france city}.".into(),
                ..Draft::default()
            };
            let normalized = questions::normalize(QuestionType::Cloze, &draft).expect("valid");
            Portable {
                kind: QuestionType::Cloze,
                name: Some("cloze".into()),
                prompt: draft.prompt,
                options: normalized.options,
                correct_answers: normalized.correct_answers,
                explanation: None,
                points: 1,
            }
        });

        let xml = export_moodle_xml(&questions);
        let imported = import_moodle_xml(&xml).expect("parses");

        assert!(imported.skipped.is_empty(), "{:?}", imported.skipped);
        assert_eq!(imported.questions, questions);
    }

    #[test]
    fn gift_round_trips_supported_types() {
        let questions = sample();
        let (gift, skipped) = export_gift(&questions);
        let imported = import_gift(&gift);

        assert_eq!(skipped, 0);
        assert!(imported.skipped.is_empty(), "{:?}", imported.skipped);
        let expected: Vec<Portable> = questions.into_iter().map(|q| Portable { points: 1, ..q }).collect();
        assert_eq!(imported.questions, expected);
    }

    #[test]
    fn gift_reads_hand_written_questions() {
        let imported = import_gift(
            "// comment\n::Q1:: What is 2+2? {=4 ~3 ~5}\n\n::Q2:: Grass is green {T}\n\nWho wrote Hamlet? {=Shakespeare =William Shakespeare}\n\n::bad:: missing brace",
        );
        assert_eq!(imported.questions.len(), 3);
        assert_eq!(imported.questions[0].kind, QuestionType::MultipleChoice);
        assert_eq!(imported.questions[1].kind, QuestionType::TrueFalse);
        assert_eq!(
            imported.questions[2].correct_answers,
            json!(["Shakespeare", "William Shakespeare"])
        );
        assert_eq!(imported.skipped.len(), 1);
    }

    #[test]
    fn rejects_doctype_entities() {
        assert!(import_moodle_xml("<!DOCTYPE x [<!ENTITY a \"b\">]><quiz></quiz>").is_err());
    }
}

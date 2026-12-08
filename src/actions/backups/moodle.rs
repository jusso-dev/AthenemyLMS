//! Best-effort import of Moodle `.mbz` course backups (Moodle 2.x – 4.x). Sections, pages, labels,
//! books, lessons (content pages), URLs, files and quizzes (multichoice, true/false, short
//! answer, essay) come across; everything else is listed in the report as skipped.

use std::collections::{BTreeMap, HashMap};
use std::io::Read;

use quick_xml::events::Event;
use quick_xml::reader::Reader;
use serde_json::json;

use super::{
    AssessmentData, CourseData, LessonData, QuestionData, Report, ResourceData, SectionData, Target, apply, invalid,
};
use crate::models::{AssessmentType, QuestionType, User};

const MAX_ENTRY_BYTES: u64 = 100 * 1024 * 1024;
const MAX_TOTAL_BYTES: u64 = 512 * 1024 * 1024;

/// A parsed XML element tree, enough to walk Moodle's backup files.
#[derive(Debug, Default, Clone)]
pub struct Node {
    pub name: String,
    pub attributes: BTreeMap<String, String>,
    pub text: String,
    pub children: Vec<Node>,
}

impl Node {
    pub fn child(&self, name: &str) -> Option<&Node> {
        self.children.iter().find(|child| child.name == name)
    }

    pub fn children_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Node> {
        self.children.iter().filter(move |child| child.name == name)
    }

    pub fn text_of(&self, name: &str) -> Option<String> {
        self.child(name)
            .map(|child| child.text.trim().to_owned())
            .filter(|text| !text.is_empty() && text != "$@NULL@$")
    }

    pub fn find<'a>(&'a self, path: &[&str]) -> Option<&'a Node> {
        path.iter().try_fold(self, |node, name| node.child(name))
    }

    fn descendants<'a>(&'a self, name: &'a str, out: &mut Vec<&'a Node>) {
        for child in &self.children {
            if child.name == name {
                out.push(child);
            }
            child.descendants(name, out);
        }
    }
}

pub fn parse_xml(xml: &[u8]) -> Result<Node, String> {
    let mut reader = Reader::from_reader(xml);
    reader.config_mut().trim_text(false);
    let mut stack: Vec<Node> = vec![Node::default()];
    let mut buffer = Vec::new();

    loop {
        match reader
            .read_event_into(&mut buffer)
            .map_err(|error| format!("invalid XML: {error}"))?
        {
            Event::DocType(_) => return Err("XML with document type declarations isn't accepted".into()),
            Event::Start(element) => {
                stack.push(element_node(&element)?);
                if stack.len() > 128 {
                    return Err("XML is nested too deeply".into());
                }
            }
            Event::Empty(element) => {
                let node = element_node(&element)?;
                stack.last_mut().expect("root").children.push(node);
            }
            Event::End(_) => {
                let node = stack.pop().ok_or("unbalanced XML")?;
                stack.last_mut().ok_or("unbalanced XML")?.children.push(node);
            }
            Event::Text(text) => {
                let decoded = text.decode().map_err(|error| error.to_string())?;
                stack.last_mut().expect("root").text.push_str(&decoded);
            }
            Event::CData(text) => {
                let decoded = text.decode().map_err(|error| error.to_string())?;
                stack.last_mut().expect("root").text.push_str(&decoded);
            }
            Event::GeneralRef(reference) => {
                let resolved = match reference.resolve_char_ref().ok().flatten() {
                    Some(character) => character.to_string(),
                    None => match reference.decode().map_err(|error| error.to_string())?.as_ref() {
                        "amp" => "&".into(),
                        "lt" => "<".into(),
                        "gt" => ">".into(),
                        "quot" => "\"".into(),
                        "apos" => "'".into(),
                        _ => String::new(),
                    },
                };
                stack.last_mut().expect("root").text.push_str(&resolved);
            }
            Event::Eof => break,
            _ => {}
        }
        buffer.clear();
    }

    let mut root = stack.pop().ok_or("empty XML")?;
    root.children.pop().ok_or_else(|| "empty XML".to_owned())
}

fn element_node(element: &quick_xml::events::BytesStart<'_>) -> Result<Node, String> {
    let mut node = Node {
        name: String::from_utf8_lossy(element.local_name().as_ref()).into_owned(),
        ..Node::default()
    };
    for attribute in element.attributes().flatten() {
        let key = String::from_utf8_lossy(attribute.key.local_name().as_ref()).into_owned();
        let value = attribute
            .unescape_value()
            .map_err(|_| "malformed XML attribute")?
            .into_owned();
        node.attributes.insert(key, value);
    }
    Ok(node)
}

/// Unpacks an `.mbz` (gzip tarball, or ZIP from older Moodles) into memory.
pub fn unpack(bytes: &[u8]) -> Result<HashMap<String, Vec<u8>>, String> {
    if bytes.starts_with(b"PK") {
        return super::read_zip(std::io::Cursor::new(bytes));
    }
    if !bytes.starts_with(&[0x1f, 0x8b]) {
        return Err("the file isn't a Moodle backup (.mbz)".into());
    }

    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(bytes));
    let mut files = HashMap::new();
    let mut total = 0u64;
    for entry in archive.entries().map_err(|_| "the .mbz archive is unreadable")? {
        let mut entry = entry.map_err(|_| "the .mbz archive is unreadable")?;
        if !entry.header().entry_type().is_file() {
            continue;
        }
        let path = entry.path().map_err(|_| "unreadable path in archive")?.into_owned();
        if path
            .components()
            .any(|part| !matches!(part, std::path::Component::Normal(_) | std::path::Component::CurDir))
        {
            return Err("the archive contains an unsafe path".into());
        }
        let size = entry.header().size().unwrap_or(0);
        total += size;
        if size > MAX_ENTRY_BYTES || total > MAX_TOTAL_BYTES {
            return Err("the backup is too large to import".into());
        }
        let mut contents = Vec::with_capacity(size as usize);
        entry
            .read_to_end(&mut contents)
            .map_err(|_| "the .mbz archive is unreadable")?;
        let name = path.to_string_lossy().trim_start_matches("./").replace('\\', "/");
        files.insert(name, contents);
    }

    Ok(files)
}

pub async fn import(bytes: &[u8], actor: &User, target: Target) -> laravel::Result<Report> {
    let bytes = bytes.to_vec();
    let (data, files, mut skipped) = laravel::task::spawn_blocking(move || -> Result<_, String> {
        let files = unpack(&bytes)?;
        let (data, skipped, attachments) = convert(&files)?;
        Ok((data, attachments, skipped))
    })
    .await?
    .map_err(|message| invalid(&message))?;

    let mut report = apply(data, None, &files, actor, target).await?;
    skipped.append(&mut report.skipped);
    report.skipped = skipped;

    Ok(report)
}

type Converted = (CourseData, Vec<String>, HashMap<String, Vec<u8>>);

/// Turns the unpacked backup into Athenemy's course data, collecting what couldn't be imported.
pub fn convert(files: &HashMap<String, Vec<u8>>) -> Result<Converted, String> {
    let manifest = parse_xml(
        files
            .get("moodle_backup.xml")
            .ok_or("moodle_backup.xml is missing — is this a Moodle course backup?")?,
    )?;
    let information = manifest
        .child("information")
        .ok_or("moodle_backup.xml has no information block")?;
    let course_xml = files
        .get("course/course.xml")
        .map(|bytes| parse_xml(bytes))
        .transpose()?;

    let title = course_xml
        .as_ref()
        .and_then(|course| course.text_of("fullname"))
        .or_else(|| information.text_of("original_course_fullname"))
        .unwrap_or_else(|| "Imported Moodle course".into());
    let short_name = course_xml
        .as_ref()
        .and_then(|course| course.text_of("shortname"))
        .or_else(|| information.text_of("original_course_shortname"));
    let summary = course_xml
        .as_ref()
        .and_then(|course| course.text_of("summary"))
        .map(|html| html_to_markdown(&html));

    let contents = information
        .child("contents")
        .ok_or("moodle_backup.xml lists no contents")?;
    let mut skipped = Vec::new();
    let mut attachments: HashMap<String, Vec<u8>> = HashMap::new();
    let file_index = file_index(files)?;
    let question_bank = question_bank(files)?;

    let mut sections: Vec<SectionData> = Vec::new();
    let mut section_keys: HashMap<String, usize> = HashMap::new();
    if let Some(list) = contents.child("sections") {
        for section in list.children_named("section") {
            let id = section.text_of("sectionid").unwrap_or_default();
            let directory = section
                .text_of("directory")
                .unwrap_or_else(|| format!("sections/section_{id}"));
            let detail = files
                .get(&format!("{directory}/section.xml"))
                .map(|bytes| parse_xml(bytes))
                .transpose()?;
            let number = detail
                .as_ref()
                .and_then(|detail| detail.text_of("number"))
                .unwrap_or_default();
            let title = detail
                .as_ref()
                .and_then(|detail| detail.text_of("name"))
                .or_else(|| section.text_of("title").filter(|title| title != &id))
                .unwrap_or_else(|| {
                    if number == "0" {
                        "General".into()
                    } else {
                        format!("Topic {number}")
                    }
                });
            section_keys.insert(id.clone(), sections.len());
            sections.push(SectionData {
                key: format!("m{id}"),
                title,
                summary: detail
                    .as_ref()
                    .and_then(|detail| detail.text_of("summary"))
                    .map(|html| html_to_markdown(&html)),
                visible: detail
                    .as_ref()
                    .and_then(|detail| detail.text_of("visible"))
                    .is_none_or(|visible| visible != "0"),
                lessons: Vec::new(),
            });
        }
    }
    if sections.is_empty() {
        section_keys.insert(String::new(), 0);
        sections.push(SectionData {
            key: "m0".into(),
            title: "General".into(),
            visible: true,
            ..SectionData::default()
        });
    }

    let mut assessments = Vec::new();
    if let Some(list) = contents.child("activities") {
        for activity in list.children_named("activity") {
            let module = activity.text_of("modulename").unwrap_or_default();
            let title = activity.text_of("title").unwrap_or_else(|| module.clone());
            let section_index = activity
                .text_of("sectionid")
                .and_then(|id| section_keys.get(&id).copied())
                .unwrap_or(0);
            let directory = activity.text_of("directory").unwrap_or_default();
            let Some(xml) = files.get(&format!("{directory}/{module}.xml")) else {
                skipped.push(format!("{module} \"{title}\": activity file missing from the backup."));
                continue;
            };
            let activity_xml = parse_xml(xml)?;
            let Some(body) = activity_xml.child(&module) else {
                skipped.push(format!("{module} \"{title}\": unreadable activity."));
                continue;
            };
            let context_id = activity_xml.attributes.get("contextid").cloned().unwrap_or_default();
            let section_key = sections[section_index].key.clone();
            let key = format!("m{}", activity.text_of("moduleid").unwrap_or_default());

            match module.as_str() {
                "page" => {
                    let content = [body.text_of("intro"), body.text_of("content")]
                        .into_iter()
                        .flatten()
                        .map(|html| html_to_markdown(&html))
                        .collect::<Vec<_>>()
                        .join("\n\n");
                    sections[section_index].lessons.push(lesson(&key, &title, content));
                }
                "label" => {
                    let content = body
                        .text_of("intro")
                        .map(|html| html_to_markdown(&html))
                        .unwrap_or_default();
                    let title = body.text_of("name").unwrap_or(title);
                    sections[section_index].lessons.push(lesson(&key, &title, content));
                }
                "book" => {
                    let mut content = body
                        .text_of("intro")
                        .map(|html| html_to_markdown(&html))
                        .unwrap_or_default();
                    if let Some(chapters) = body.child("chapters") {
                        for chapter in chapters.children_named("chapter") {
                            let heading = chapter.text_of("title").unwrap_or_default();
                            let text = chapter
                                .text_of("content")
                                .map(|html| html_to_markdown(&html))
                                .unwrap_or_default();
                            content.push_str(&format!("\n\n## {heading}\n\n{text}"));
                        }
                    }
                    sections[section_index]
                        .lessons
                        .push(lesson(&key, &title, content.trim().to_owned()));
                }
                "lesson" => {
                    let mut content = body
                        .text_of("intro")
                        .map(|html| html_to_markdown(&html))
                        .unwrap_or_default();
                    let mut dropped_questions = 0;
                    if let Some(pages) = body.child("pages") {
                        for page in pages.children_named("page") {
                            let kind = page.text_of("qtype").unwrap_or_default();
                            if kind == "20" {
                                let heading = page.text_of("title").unwrap_or_default();
                                let text = page
                                    .text_of("contents")
                                    .map(|html| html_to_markdown(&html))
                                    .unwrap_or_default();
                                content.push_str(&format!("\n\n## {heading}\n\n{text}"));
                            } else {
                                dropped_questions += 1;
                            }
                        }
                    }
                    if dropped_questions > 0 {
                        skipped.push(format!(
                            "lesson \"{title}\": {dropped_questions} question page(s) kept out; content pages imported."
                        ));
                    }
                    sections[section_index]
                        .lessons
                        .push(lesson(&key, &title, content.trim().to_owned()));
                }
                "url" => {
                    let url = body.text_of("externalurl").unwrap_or_default();
                    let mut item = lesson(
                        &key,
                        &title,
                        body.text_of("intro")
                            .map(|html| html_to_markdown(&html))
                            .unwrap_or_default(),
                    );
                    if url.starts_with("http://") || url.starts_with("https://") {
                        item.resources.push(ResourceData {
                            title: title.clone(),
                            file_url: Some(url),
                            file_type: Some("link".into()),
                            ..ResourceData::default()
                        });
                    } else {
                        skipped.push(format!("url \"{title}\": not an http(s) link."));
                    }
                    sections[section_index].lessons.push(item);
                }
                "resource" | "folder" => {
                    let mut item = lesson(
                        &key,
                        &title,
                        body.text_of("intro")
                            .map(|html| html_to_markdown(&html))
                            .unwrap_or_default(),
                    );
                    let mut attached = 0;
                    for file in file_index.iter().filter(|file| {
                        file.context_id == context_id
                            && file.component == format!("mod_{module}")
                            && file.area == "content"
                    }) {
                        let Some(contents) = files.get(&format!("files/{}/{}", &file.hash[..2], file.hash)) else {
                            continue;
                        };
                        let name = format!("moodle/{}-{}", &file.hash[..8], file.filename);
                        attachments.insert(format!("files/{name}"), contents.clone());
                        item.resources.push(ResourceData {
                            title: file.filename.clone(),
                            file: Some(name),
                            file_type: file.mimetype.clone(),
                            file_size: Some(contents.len() as i64),
                            ..ResourceData::default()
                        });
                        attached += 1;
                    }
                    if attached == 0 {
                        skipped.push(format!("{module} \"{title}\": no files found in the backup."));
                    }
                    sections[section_index].lessons.push(item);
                }
                "quiz" => {
                    let (assessment, notes) = quiz(&key, &section_key, &title, body, &question_bank);
                    skipped.extend(notes);
                    assessments.push(assessment);
                }
                "assign" => {
                    assessments.push(AssessmentData {
                        key,
                        section_key: Some(section_key),
                        title: title.clone(),
                        description: body.text_of("intro").map(|html| html_to_markdown(&html)),
                        kind: AssessmentType::Assignment,
                        passing_score: 50,
                        ..assessment_defaults()
                    });
                    skipped.push(format!(
                        "assign \"{title}\": imported as an assignment; submission settings and rubrics not imported."
                    ));
                }
                other => skipped.push(format!("{other} \"{title}\": this activity type isn't supported yet.")),
            }
        }
    }

    for (index, section) in sections.iter_mut().enumerate() {
        for (position, lesson) in section.lessons.iter_mut().enumerate() {
            lesson.slug = format!(
                "{}-{}",
                crate::actions::authoring::slugify(&lesson.title, "lesson"),
                index * 1000 + position
            );
        }
    }
    if information.text_of("include_files") != Some("1".into()) && attachments.is_empty() {
        skipped.push("This backup was made without files.".into());
    }
    if information.child("settings").is_some_and(|settings| {
        settings.children_named("setting").any(|setting| {
            setting.text_of("name").as_deref() == Some("users") && setting.text_of("value").as_deref() == Some("1")
        })
    }) {
        skipped.push(
            "User data (enrolments, grades) in Moodle backups isn't imported; re-enrol learners after import.".into(),
        );
    }

    Ok((
        CourseData {
            title,
            slug: short_name.clone().unwrap_or_else(|| "moodle-course".into()),
            short_name,
            description: summary,
            sections,
            assessments,
            ..CourseData::default()
        },
        skipped,
        attachments,
    ))
}

fn lesson(key: &str, title: &str, content: String) -> LessonData {
    LessonData {
        key: key.to_owned(),
        title: title.to_owned(),
        slug: String::new(),
        content: Some(content).filter(|content| !content.trim().is_empty()),
        visible: true,
        ..LessonData::default()
    }
}

struct FileRecord {
    hash: String,
    context_id: String,
    component: String,
    area: String,
    filename: String,
    mimetype: Option<String>,
}

fn file_index(files: &HashMap<String, Vec<u8>>) -> Result<Vec<FileRecord>, String> {
    let Some(xml) = files.get("files.xml") else {
        return Ok(Vec::new());
    };
    let root = parse_xml(xml)?;

    Ok(root
        .children_named("file")
        .filter_map(|file| {
            let filename = file.text_of("filename")?;
            let hash = file.text_of("contenthash")?;
            (filename != "." && hash.len() >= 8).then(|| FileRecord {
                hash,
                context_id: file.text_of("contextid").unwrap_or_default(),
                component: file.text_of("component").unwrap_or_default(),
                area: file.text_of("filearea").unwrap_or_default(),
                filename,
                mimetype: file.text_of("mimetype"),
            })
        })
        .collect())
}

/// Moodle question id → (type, question node), from `questions.xml`.
fn question_bank(files: &HashMap<String, Vec<u8>>) -> Result<HashMap<String, Node>, String> {
    let Some(xml) = files.get("questions.xml") else {
        return Ok(HashMap::new());
    };
    let root = parse_xml(xml)?;
    let mut found = Vec::new();
    root.descendants("question", &mut found);

    Ok(found
        .into_iter()
        .filter_map(|question| question.attributes.get("id").map(|id| (id.clone(), question.clone())))
        .collect())
}

fn quiz(
    key: &str,
    section_key: &str,
    title: &str,
    body: &Node,
    bank: &HashMap<String, Node>,
) -> (AssessmentData, Vec<String>) {
    let mut notes = Vec::new();
    let mut questions = Vec::new();
    let mut references = Vec::new();
    body.descendants("question_instance", &mut references);

    for reference in references {
        let question_id = reference.text_of("questionid").or_else(|| {
            reference
                .find(&["question_reference", "questionbankentryid"])
                .map(|node| node.text.trim().to_owned())
        });
        let Some(question) = question_id.as_ref().and_then(|id| bank.get(id)) else {
            notes.push(format!(
                "quiz \"{title}\": a question couldn't be found in the backup's question bank."
            ));
            continue;
        };
        match convert_question(question) {
            Ok(converted) => questions.push(converted),
            Err(kind) => notes.push(format!("quiz \"{title}\": {kind} question skipped (unsupported type).")),
        }
    }

    let passing = 50;
    (
        AssessmentData {
            key: key.to_owned(),
            section_key: Some(section_key.to_owned()),
            title: title.to_owned(),
            description: body.text_of("intro").map(|html| html_to_markdown(&html)),
            kind: AssessmentType::Quiz,
            passing_score: passing,
            max_attempts: body
                .text_of("attempts")
                .and_then(|attempts| attempts.parse().ok())
                .filter(|attempts: &i32| *attempts > 0),
            time_limit_minutes: body
                .text_of("timelimit")
                .and_then(|seconds| seconds.parse::<i32>().ok())
                .filter(|seconds| *seconds > 0)
                .map(|seconds| (seconds + 59) / 60),
            questions,
            ..assessment_defaults()
        },
        notes,
    )
}

fn convert_question(question: &Node) -> Result<QuestionData, String> {
    let kind = question.text_of("qtype").unwrap_or_default();
    let prompt = question
        .text_of("questiontext")
        .map(|html| html_to_markdown(&html))
        .unwrap_or_default();
    let explanation = question.text_of("generalfeedback").map(|html| html_to_markdown(&html));
    let mut answers = Vec::new();
    question.descendants("answer", &mut answers);
    let answers: Vec<(String, f64)> = answers
        .iter()
        .filter_map(|answer| {
            let text = answer.text_of("answertext")?;
            let fraction = answer
                .text_of("fraction")
                .and_then(|fraction| fraction.parse().ok())
                .unwrap_or(0.0);
            Some((html_to_markdown(&text), fraction))
        })
        .collect();

    match kind.as_str() {
        "multichoice" => {
            let single = {
                let mut options = Vec::new();
                question.descendants("multichoice", &mut options);
                options
                    .iter()
                    .any(|options| options.text_of("single").as_deref() == Some("1"))
            };
            let options: Vec<String> = answers.iter().map(|(text, _)| text.clone()).collect();
            let correct: Vec<usize> = answers
                .iter()
                .enumerate()
                .filter(|(_, (_, fraction))| *fraction > 0.0)
                .map(|(index, _)| index)
                .collect();
            if options.len() < 2 || correct.is_empty() {
                return Err("multichoice".into());
            }
            Ok(QuestionData {
                kind: if single {
                    QuestionType::MultipleChoice
                } else {
                    QuestionType::MultipleSelect
                },
                prompt,
                options: json!(options),
                correct_answers: if single { json!([correct[0]]) } else { json!(correct) },
                explanation,
                points: 1,
            })
        }
        "truefalse" => {
            let true_is_correct = answers
                .iter()
                .find(|(text, _)| text.trim().eq_ignore_ascii_case("true"))
                .is_some_and(|(_, fraction)| *fraction > 0.0);
            Ok(QuestionData {
                kind: QuestionType::TrueFalse,
                prompt,
                options: json!(["True", "False"]),
                correct_answers: json!([if true_is_correct { 0 } else { 1 }]),
                explanation,
                points: 1,
            })
        }
        "shortanswer" => {
            let accepted: Vec<String> = answers
                .iter()
                .filter(|(_, fraction)| *fraction >= 1.0)
                .map(|(text, _)| text.clone())
                .collect();
            if accepted.is_empty() {
                return Err("shortanswer".into());
            }
            Ok(QuestionData {
                kind: QuestionType::ShortAnswer,
                prompt,
                options: json!([]),
                correct_answers: json!(accepted),
                explanation,
                points: 1,
            })
        }
        "essay" => Ok(QuestionData {
            kind: QuestionType::LongAnswer,
            prompt,
            options: json!([]),
            correct_answers: json!([]),
            explanation,
            points: 1,
        }),
        other => Err(if other.is_empty() {
            "unknown".into()
        } else {
            other.to_owned()
        }),
    }
}

/// Moodle stores rich text as HTML; lessons use Markdown, so keep the text and basic structure
/// and drop the markup (the sanitizer would strip unsafe parts anyway).
pub fn html_to_markdown(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut chars = html.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '<' {
            out.push(c);
            continue;
        }
        let mut tag = String::new();
        for next in chars.by_ref() {
            if next == '>' {
                break;
            }
            tag.push(next);
        }
        let name = tag
            .trim_start_matches('/')
            .split(|c: char| c.is_whitespace() || c == '/')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        let closing = tag.starts_with('/');
        match (name.as_str(), closing) {
            ("p" | "div" | "br" | "tr", _) => out.push('\n'),
            ("li", false) => out.push_str("\n- "),
            ("h1" | "h2" | "h3", false) => out.push_str("\n\n### "),
            ("h1" | "h2" | "h3", true) => out.push('\n'),
            ("strong" | "b", _) => out.push_str("**"),
            ("em" | "i", _) => out.push('*'),
            _ => {}
        }
    }

    let decoded = out
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'");
    let mut cleaned = String::new();
    let mut blank = 0;
    for line in decoded.lines().map(str::trim_end) {
        if line.trim().is_empty() {
            blank += 1;
            if blank > 1 {
                continue;
            }
        } else {
            blank = 0;
        }
        cleaned.push_str(line.trim_start_matches(' '));
        cleaned.push('\n');
    }
    cleaned.trim().to_owned()
}

fn assessment_defaults() -> AssessmentData {
    AssessmentData {
        key: String::new(),
        section_key: None,
        title: String::new(),
        description: None,
        kind: AssessmentType::Quiz,
        passing_score: 0,
        required_for_completion: false,
        max_attempts: None,
        time_limit_minutes: None,
        questions: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn html_becomes_readable_markdown() {
        assert_eq!(
            html_to_markdown("<p>Hello <strong>world</strong></p><ul><li>One</li><li>Two</li></ul>"),
            "Hello **world**\n\n- One\n- Two"
        );
    }

    #[test]
    fn xml_parses_into_a_tree() {
        let node = parse_xml(
            br#"<?xml version="1.0"?><activity id="3"><page><name>Intro &amp; more</name></page></activity>"#,
        )
        .unwrap();
        assert_eq!(node.attributes["id"], "3");
        assert_eq!(node.find(&["page"]).unwrap().text_of("name").unwrap(), "Intro & more");
    }
}

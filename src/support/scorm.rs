use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use quick_xml::events::{BytesStart, Event};
use quick_xml::reader::Reader;
use serde::Serialize;
use sha2::{Digest, Sha256};

pub const MAX_ZIP_BYTES: u64 = 20 * 1024 * 1024;
pub const MAX_EXPANDED_BYTES: u64 = 80 * 1024 * 1024;
pub const MAX_ENTRY_BYTES: u64 = 16 * 1024 * 1024;
pub const MAX_MANIFEST_BYTES: u64 = 1024 * 1024;
pub const MAX_ENTRIES: usize = 1500;
pub const SESSION_HOURS: i64 = 8;

/// A validated single-SCO SCORM 1.2 package, extracted to a staging directory.
#[derive(Debug)]
pub struct PreparedPackage {
    pub manifest: Manifest,
    /// Package-relative paths of every extracted file.
    pub assets: BTreeSet<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Manifest {
    pub identifier: String,
    pub title: String,
    pub version: String,
    pub launch_path: String,
    pub resources: Vec<Resource>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Resource {
    pub identifier: String,
    pub href: Option<String>,
}

/// Validates a SCORM ZIP and extracts it into `staging`, one entry at a time, so the archive is
/// never held in memory. Every path, size, and entry-count limit is checked before a byte lands
/// outside its own entry, and `staging` must be a fresh, empty directory the caller removes.
pub fn prepare<R: Read + Seek>(mut archive: R, staging: &Path) -> Result<PreparedPackage, String> {
    let size = archive
        .seek(SeekFrom::End(0))
        .and_then(|size| archive.seek(SeekFrom::Start(0)).map(|_| size))
        .map_err(|_| "The upload is not a readable ZIP archive.".to_string())?;
    if size > MAX_ZIP_BYTES {
        return Err("SCORM ZIP files must be 20 MB or smaller.".into());
    }

    let mut archive =
        zip::ZipArchive::new(archive).map_err(|_| "The upload is not a readable ZIP archive.".to_string())?;

    if archive.len() > MAX_ENTRIES {
        return Err("SCORM package contains too many files.".into());
    }

    let write_failed = |_| "The SCORM package couldn't be extracted. Try again.".to_string();
    let mut assets = BTreeSet::new();
    let mut expanded: u64 = 0;

    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|_| "SCORM package contains an unreadable entry.".to_string())?;
        let raw_name = entry
            .name()
            .map_err(|_| "SCORM package contains an unsupported asset path.".to_string())?
            .to_string();

        if entry.is_symlink() {
            return Err("SCORM package must not contain symbolic links.".into());
        }

        if entry.is_dir() {
            asset_path(raw_name.trim_end_matches('/'))?;
            continue;
        }

        let path = asset_path(&raw_name)?;
        if !assets.insert(path.clone()) {
            return Err("SCORM package contains duplicate asset paths.".into());
        }

        let target = staging.join(&path);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(write_failed)?;
        }
        let mut file = std::fs::File::create_new(&target).map_err(write_failed)?;

        let limit = MAX_ENTRY_BYTES.min(MAX_EXPANDED_BYTES - expanded);
        let written = std::io::copy(&mut entry.by_ref().take(limit + 1), &mut file)
            .map_err(|_| "SCORM package contains a corrupt file.".to_string())?;

        if written > limit {
            return Err("SCORM package exceeds the extracted size limit.".into());
        }

        expanded += written;
    }

    if !assets.contains("imsmanifest.xml") {
        return Err("SCORM package is missing imsmanifest.xml.".into());
    }

    let manifest_bytes = std::fs::read(staging.join("imsmanifest.xml")).map_err(write_failed)?;
    if manifest_bytes.len() as u64 > MAX_MANIFEST_BYTES {
        return Err("SCORM manifest must be 1 MB or smaller.".into());
    }

    let xml = std::str::from_utf8(&manifest_bytes).map_err(|_| "SCORM manifest must be UTF-8 encoded.".to_string())?;
    let mut manifest = parse_manifest(xml)?;

    let (file, suffix) = split_suffix(&manifest.launch_path);
    let launch_file = asset_path(file)?;
    let is_html =
        launch_file.to_ascii_lowercase().ends_with(".html") || launch_file.to_ascii_lowercase().ends_with(".htm");

    if !is_html || !assets.contains(&launch_file) {
        return Err("The SCORM launch file must be an HTML file included in the ZIP.".into());
    }

    manifest.launch_path = format!("{launch_file}{suffix}");

    Ok(PreparedPackage { manifest, assets })
}

/// Normalises a package-relative asset path, rejecting URLs, absolute paths, and traversal.
pub fn asset_path(value: &str) -> Result<String, String> {
    let unsupported = || "SCORM package contains an unsupported asset path.".to_string();

    if value.is_empty()
        || value.len() > 1024
        || value.starts_with('/')
        || value
            .chars()
            .any(|c| matches!(c, '\\' | '%' | '?' | '#' | ':') || c.is_control())
    {
        return Err(unsupported());
    }

    let parts: Vec<&str> = value.split('/').filter(|part| *part != ".").collect();

    if parts.is_empty() || parts.iter().any(|part| part.is_empty() || *part == "..") {
        return Err(unsupported());
    }

    Ok(parts.join("/"))
}

fn split_suffix(path: &str) -> (&str, &str) {
    match path.find(['?', '#']) {
        Some(index) => path.split_at(index),
        None => (path, ""),
    }
}

#[derive(Default)]
struct Organization {
    identifier: String,
    title: String,
    item_refs: Vec<String>,
}

#[derive(Default)]
struct ManifestDraft {
    identifier: String,
    schema: String,
    schema_version: String,
    default_organization: String,
    organizations: Vec<Organization>,
    resources: Vec<Resource>,
}

pub fn parse_manifest(xml: &str) -> Result<Manifest, String> {
    let invalid = |detail: &str| format!("SCORM manifest is invalid: {detail}");
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    let mut draft = ManifestDraft::default();
    let mut stack: Vec<String> = Vec::new();
    let mut text = String::new();
    let mut saw_root = false;

    loop {
        let event = reader.read_event().map_err(|error| invalid(&error.to_string()))?;

        match event {
            Event::DocType(_) => {
                return Err("SCORM manifests must not contain document type or entity declarations.".into());
            }
            Event::Start(element) => {
                let name = local_name(&element);
                if stack.is_empty() {
                    saw_root = true;
                }
                open_element(&name, &element, &stack, &mut draft)?;
                stack.push(name);
                text.clear();

                if stack.len() > 64 {
                    return Err(invalid("elements are nested too deeply"));
                }
            }
            Event::Empty(element) => {
                let name = local_name(&element);
                if stack.is_empty() {
                    saw_root = true;
                }
                open_element(&name, &element, &stack, &mut draft)?;
            }
            Event::End(_) => {
                close_element(&stack, std::mem::take(&mut text), &mut draft);
                stack.pop();
            }
            Event::Text(content) => {
                text.push_str(&content.decode().map_err(|error| invalid(&error.to_string()))?);
            }
            Event::CData(content) => {
                text.push_str(&content.decode().map_err(|error| invalid(&error.to_string()))?);
            }
            Event::GeneralRef(reference) => {
                text.push(resolve_reference(&reference)?);
            }
            Event::Eof => break,
            _ => {}
        }
    }

    if !saw_root {
        return Err(invalid("the manifest element is missing"));
    }

    finish_manifest(draft)
}

fn local_name(element: &BytesStart<'_>) -> String {
    String::from_utf8_lossy(element.local_name().as_ref()).into_owned()
}

fn attribute(element: &BytesStart<'_>, name: &str) -> Result<Option<String>, String> {
    let attribute = element
        .try_get_attribute(name)
        .map_err(|_| "SCORM manifest has a malformed attribute.".to_string())?;

    attribute
        .map(|attribute| {
            attribute
                .unescape_value()
                .map(|value| value.trim().to_string())
                .map_err(|_| "SCORM manifests must not contain document type or entity declarations.".to_string())
        })
        .transpose()
}

fn resolve_reference(reference: &quick_xml::events::BytesRef<'_>) -> Result<char, String> {
    let unsupported = || "SCORM manifests must not contain document type or entity declarations.".to_string();

    if let Some(character) = reference.resolve_char_ref().map_err(|_| unsupported())? {
        return Ok(character);
    }

    match reference.decode().map_err(|_| unsupported())?.as_ref() {
        "amp" => Ok('&'),
        "lt" => Ok('<'),
        "gt" => Ok('>'),
        "quot" => Ok('"'),
        "apos" => Ok('\''),
        _ => Err(unsupported()),
    }
}

fn open_element(
    name: &str,
    element: &BytesStart<'_>,
    stack: &[String],
    draft: &mut ManifestDraft,
) -> Result<(), String> {
    let parent = stack.last().map(String::as_str);

    match (name, parent) {
        ("manifest", None) => {
            draft.identifier = attribute(element, "identifier")?.unwrap_or_default();
        }
        (_, None) => return Err("SCORM manifest root element must be <manifest>.".into()),
        ("organizations", Some("manifest")) => {
            draft.default_organization = attribute(element, "default")?.unwrap_or_default();
        }
        ("organization", Some("organizations")) => {
            draft.organizations.push(Organization {
                identifier: attribute(element, "identifier")?.unwrap_or_default(),
                ..Organization::default()
            });
        }
        ("item", _) if stack.iter().any(|ancestor| ancestor == "organization") => {
            if let (Some(reference), Some(organization)) =
                (attribute(element, "identifierref")?, draft.organizations.last_mut())
            {
                organization.item_refs.push(reference);
            }
        }
        ("resource", Some("resources")) => {
            draft.resources.push(Resource {
                identifier: attribute(element, "identifier")?.unwrap_or_default(),
                href: attribute(element, "href")?.filter(|href| !href.is_empty()),
            });
        }
        _ => {}
    }

    Ok(())
}

fn close_element(stack: &[String], text: String, draft: &mut ManifestDraft) {
    let path: Vec<&str> = stack.iter().map(String::as_str).collect();
    let text = text.trim().to_string();

    match path.as_slice() {
        ["manifest", "metadata", "schema"] => draft.schema = text,
        ["manifest", "metadata", "schemaversion"] => draft.schema_version = text,
        ["manifest", "organizations", "organization", "title"] => {
            if let Some(organization) = draft.organizations.last_mut() {
                organization.title = text;
            }
        }
        _ => {}
    }
}

fn finish_manifest(draft: ManifestDraft) -> Result<Manifest, String> {
    if !draft.schema.is_empty() && !draft.schema.eq_ignore_ascii_case("ADL SCORM") {
        return Err("Only SCORM 1.2 packages are supported.".into());
    }

    if !draft.schema_version.is_empty() && draft.schema_version != "1.2" {
        return Err("Only SCORM 1.2 packages are supported.".into());
    }

    let organization = draft
        .organizations
        .iter()
        .find(|organization| {
            !draft.default_organization.is_empty() && organization.identifier == draft.default_organization
        })
        .or_else(|| draft.organizations.first())
        .ok_or_else(|| "SCORM manifest does not define an organization.".to_string())?;

    let hrefs: HashMap<&str, &str> = draft
        .resources
        .iter()
        .filter_map(|resource| {
            resource
                .href
                .as_deref()
                .map(|href| (resource.identifier.as_str(), href))
        })
        .collect();

    let launches: Vec<&str> = organization
        .item_refs
        .iter()
        .filter_map(|reference| hrefs.get(reference.as_str()).copied())
        .collect();

    if launches.len() > 1 {
        return Err("This player supports single-SCO packages. Export one SCO per package.".into());
    }

    let launch_path = launches
        .first()
        .ok_or_else(|| "SCORM package does not define a launch file.".to_string())?
        .to_string();

    let identifier = [draft.identifier.as_str(), organization.identifier.as_str()]
        .into_iter()
        .find(|value| !value.is_empty())
        .unwrap_or("scorm-package")
        .to_string();

    Ok(Manifest {
        identifier,
        title: if organization.title.is_empty() {
            "SCORM package".into()
        } else {
            organization.title.clone()
        },
        version: if draft.schema_version.is_empty() {
            "1.2".into()
        } else {
            draft.schema_version
        },
        launch_path,
        resources: draft.resources,
    })
}

pub const WRITABLE_KEYS: [&str; 8] = [
    "cmi.core.lesson_status",
    "cmi.core.lesson_location",
    "cmi.core.score.raw",
    "cmi.core.score.min",
    "cmi.core.score.max",
    "cmi.core.session_time",
    "cmi.core.exit",
    "cmi.suspend_data",
];

pub const LESSON_STATUSES: [&str; 6] = [
    "passed",
    "completed",
    "failed",
    "incomplete",
    "browsed",
    "not attempted",
];

/// Validates a CMI snapshot against the supported SCORM 1.2 writable subset.
pub fn validate_cmi(cmi: &BTreeMap<String, String>) -> Result<(), String> {
    for (key, value) in cmi {
        let valid = match key.as_str() {
            "cmi.core.lesson_status" => LESSON_STATUSES.contains(&value.as_str()),
            "cmi.core.lesson_location" => value.chars().count() <= 255,
            "cmi.core.score.raw" | "cmi.core.score.min" | "cmi.core.score.max" => is_score(value),
            "cmi.core.session_time" => time_seconds(value).is_some_and(|seconds| seconds <= 8 * 3600),
            "cmi.core.exit" => matches!(value.as_str(), "" | "time-out" | "suspend" | "logout"),
            "cmi.suspend_data" => value.chars().count() <= 4096,
            _ => return Err(format!("Unsupported SCORM element {key}.")),
        };

        if !valid {
            return Err(format!("Invalid value for {key}."));
        }
    }

    let number = |key: &str, default: f64| {
        cmi.get(key)
            .filter(|value| !value.is_empty())
            .and_then(|value| value.parse::<f64>().ok())
            .unwrap_or(default)
    };
    let (min, max) = (number("cmi.core.score.min", 0.0), number("cmi.core.score.max", 100.0));

    if min > max {
        return Err("Minimum score must not exceed maximum score.".into());
    }

    if let Some(raw) = cmi.get("cmi.core.score.raw").filter(|value| !value.is_empty()) {
        let raw: f64 = raw.parse().unwrap_or(f64::NAN);
        if !(min..=max).contains(&raw) {
            return Err("Score is outside the declared range.".into());
        }
    }

    Ok(())
}

fn is_score(value: &str) -> bool {
    if value.is_empty() {
        return true;
    }

    let digits = value.strip_prefix('-').unwrap_or(value);
    let (whole, fraction) = match digits.split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (digits, None),
    };
    let numeric = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());

    value.len() <= 24
        && numeric(whole)
        && fraction.is_none_or(numeric)
        && value.parse::<f64>().is_ok_and(|number| number.abs() <= 1_000_000.0)
}

/// Parses a SCORM 1.2 `CMITimespan` (`HHHH:MM:SS.SS`) into whole seconds.
pub fn time_seconds(value: &str) -> Option<i32> {
    let mut parts = value.split(':');
    let (hours, minutes, seconds) = (parts.next()?, parts.next()?, parts.next()?);

    if parts.next().is_some() || !(2..=4).contains(&hours.len()) || minutes.len() != 2 {
        return None;
    }

    let (whole_seconds, fraction) = match seconds.split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (seconds, None),
    };

    if whole_seconds.len() != 2
        || fraction.is_some_and(|f| f.is_empty() || f.len() > 2 || !f.bytes().all(|b| b.is_ascii_digit()))
    {
        return None;
    }

    let hours: i32 = hours
        .parse()
        .ok()
        .filter(|_| hours.bytes().all(|b| b.is_ascii_digit()))?;
    let minutes: i32 = minutes
        .parse()
        .ok()
        .filter(|m| *m < 60 && minutes.bytes().all(|b| b.is_ascii_digit()))?;
    let seconds: i32 = whole_seconds
        .parse()
        .ok()
        .filter(|s| *s < 60 && whole_seconds.bytes().all(|b| b.is_ascii_digit()))?;

    Some(hours * 3600 + minutes * 60 + seconds)
}

pub fn time_string(seconds: i32) -> String {
    let seconds = seconds.max(0);
    format!("{:04}:{:02}:{:02}", seconds / 3600, (seconds % 3600) / 60, seconds % 60)
}

pub fn hash_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

pub fn is_token(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_alphanumeric())
}

pub fn content_type(path: &str) -> String {
    let mime = mime_guess::from_path(path).first_or_octet_stream();
    let essence = mime.essence_str();

    if mime.type_() == mime_guess::mime::TEXT || matches!(essence, "application/javascript" | "application/json") {
        format!("{essence}; charset=utf-8")
    } else {
        essence.to_string()
    }
}

/// Builds the content security policy for package assets served from `base`.
pub fn content_security_policy(base: &str) -> String {
    format!(
        "sandbox allow-scripts allow-forms; default-src 'none'; script-src 'unsafe-inline' 'unsafe-eval' {base}; \
         style-src 'unsafe-inline' {base}; img-src data: blob: {base}; media-src blob: {base}; font-src data: {base}; \
         connect-src {base}; frame-src {base}; object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'self'"
    )
}

/// Injects the in-frame SCORM 1.2 API shim before any publisher script runs.
pub fn inject_bootstrap(html: &str, config: &serde_json::Value) -> String {
    let script = BOOTSTRAP.replace(
        "__CONFIG__",
        &config
            .to_string()
            .replace('<', "\\u003c")
            .replace('\u{2028}', "\\u2028")
            .replace('\u{2029}', "\\u2029"),
    );
    let lowered = html.trim_start_matches('\u{feff}').trim_start().to_ascii_lowercase();

    if lowered.starts_with("<!doctype")
        && let Some(end) = html.find('>')
    {
        let (doctype, rest) = html.split_at(end + 1);
        return format!("{doctype}{script}{rest}");
    }

    format!("{script}{html}")
}

const BOOTSTRAP: &str = r#"<script>(function(){"use strict";
var config=__CONFIG__,data=config.cmi,initialized=false,finished=false,error="0",sequence=config.sequence;
var writable=["cmi.core.lesson_status","cmi.core.lesson_location","cmi.core.score.raw","cmi.core.score.min","cmi.core.score.max","cmi.core.session_time","cmi.core.exit","cmi.suspend_data"];
var statuses=["passed","completed","failed","incomplete","browsed","not attempted"];
function fail(code){error=code;return "false";}
function send(type,extra){var message={type:type,channel:config.channel};for(var key in extra){message[key]=extra[key];}parent.postMessage(message,config.parentOrigin);}
function commit(finish){var state={};writable.forEach(function(key){if(data[key]!==undefined)state[key]=data[key];});sequence+=1;send("athenemy:scorm:commit",{sequence:sequence,cmi:state,finish:finish});error="0";return "true";}
window.API={
LMSInitialize:function(arg){if(arg!=="")return fail("201");if(initialized||finished)return fail("101");initialized=true;error="0";return "true";},
LMSFinish:function(arg){if(arg!=="")return fail("201");if(!initialized||finished)return fail("301");commit(true);finished=true;return "true";},
LMSGetValue:function(key){if(!initialized||finished){error="301";return "";}if(!(key in data)){error="401";return "";}error="0";return String(data[key]);},
LMSSetValue:function(key,value){
if(!initialized||finished)return fail("301");
if(writable.indexOf(key)===-1)return fail(key in data?"403":"401");
value=String(value);
if(key==="cmi.core.lesson_status"&&statuses.indexOf(value)===-1)return fail("405");
if(key==="cmi.core.exit"&&["","time-out","suspend","logout"].indexOf(value)===-1)return fail("405");
if((key==="cmi.suspend_data"&&value.length>4096)||(key==="cmi.core.lesson_location"&&value.length>255))return fail("405");
if(key.indexOf("cmi.core.score.")===0&&value!==""&&(!/^-?\d+(?:\.\d+)?$/.test(value)||Math.abs(Number(value))>1000000))return fail("405");
if(key==="cmi.core.session_time"&&!/^\d{2,4}:[0-5]\d:[0-5]\d(?:\.\d{1,2})?$/.test(value))return fail("405");
data[key]=value;send("athenemy:scorm:dirty",{});error="0";return "true";},
LMSCommit:function(arg){if(arg!=="")return fail("201");if(!initialized||finished)return fail("301");return commit(false);},
LMSGetLastError:function(){return error;},
LMSGetErrorString:function(code){return {"0":"No error","101":"General exception","201":"Invalid argument","301":"Not initialized","401":"Not implemented","403":"Element is read only","405":"Incorrect data type"}[code]||"Unknown error";},
LMSGetDiagnostic:function(code){return this.LMSGetErrorString(code||error);}
};
window.addEventListener("message",function(event){if(event.source===parent&&event.data&&event.data.type==="athenemy:scorm:saved"&&event.data.channel===config.channel&&!event.data.ok){error="101";}});
window.addEventListener("pagehide",function(){if(initialized&&!finished)commit(false);});
setInterval(function(){if(initialized&&!finished)commit(false);},30000);
})();</script>"#;

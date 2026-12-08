//! Validating and extracting `.h5p` packages, and the sandboxed player document that runs them.

use std::collections::BTreeSet;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::support::scorm::asset_path;

pub const MAX_ZIP_BYTES: u64 = 40 * 1024 * 1024;
pub const MAX_EXPANDED_BYTES: u64 = 160 * 1024 * 1024;
pub const MAX_ENTRY_BYTES: u64 = 32 * 1024 * 1024;
pub const MAX_ENTRIES: usize = 4000;
pub const SESSION_HOURS: i64 = 8;
/// Where the vendored h5p-standalone player lives under `public/`.
pub const PLAYER_DIR: &str = "vendor/h5p-standalone-3.8.2";

/// File types H5P itself allows in packages; anything else in the archive is skipped.
const ALLOWED_EXTENSIONS: &[&str] = &[
    "json", "js", "css", "png", "jpg", "jpeg", "gif", "bmp", "tif", "tiff", "svg", "webp", "eot", "ttf", "woff",
    "woff2", "otf", "webm", "mp4", "ogg", "oga", "ogv", "mp3", "m4a", "wav", "txt", "pdf", "vtt", "webvtt", "xml",
    "csv", "md", "gltf", "glb",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Dependency {
    #[serde(rename = "machineName")]
    pub machine_name: String,
    #[serde(rename = "majorVersion")]
    pub major_version: Value,
    #[serde(rename = "minorVersion")]
    pub minor_version: Value,
}

impl Dependency {
    pub fn folder(&self) -> String {
        format!(
            "{}-{}.{}",
            self.machine_name,
            version(&self.major_version),
            version(&self.minor_version)
        )
    }
}

fn version(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Manifest {
    pub title: String,
    pub main_library: String,
    pub dependencies: Vec<Dependency>,
}

#[derive(Debug)]
pub struct PreparedPackage {
    pub manifest: Manifest,
    pub assets: BTreeSet<String>,
    pub skipped: usize,
}

/// Validates an `.h5p` archive and extracts the files the player needs into `staging`, entry by
/// entry. Checks: a readable ZIP within the size and entry limits, safe paths, `h5p.json` naming a
/// main library, a JSON `content/content.json`, and the libraries bundled in the package.
pub fn prepare<R: Read + Seek>(mut archive: R, staging: &Path) -> Result<PreparedPackage, String> {
    let size = archive
        .seek(SeekFrom::End(0))
        .and_then(|size| archive.seek(SeekFrom::Start(0)).map(|_| size))
        .map_err(|_| "The upload is not a readable .h5p (ZIP) file.".to_string())?;
    if size > MAX_ZIP_BYTES {
        return Err("H5P packages must be 40 MB or smaller.".into());
    }
    let mut archive =
        zip::ZipArchive::new(archive).map_err(|_| "The upload is not a readable .h5p (ZIP) file.".to_string())?;
    if archive.len() > MAX_ENTRIES {
        return Err("The H5P package contains too many files.".into());
    }

    let write_failed = |_| "The H5P package couldn't be extracted. Try again.".to_string();
    let mut assets = BTreeSet::new();
    let mut expanded: u64 = 0;
    let mut skipped = 0;

    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|_| "The H5P package contains an unreadable entry.".to_string())?;
        let raw_name = entry
            .name()
            .map_err(|_| "The H5P package contains an unsupported file path.".to_string())?
            .to_string();
        if entry.is_symlink() {
            return Err("H5P packages must not contain symbolic links.".into());
        }
        if entry.is_dir() {
            continue;
        }
        let path =
            asset_path(&raw_name).map_err(|_| "The H5P package contains an unsupported file path.".to_string())?;
        let file_name = path.rsplit('/').next().unwrap_or_default();
        let extension = file_name.rsplit_once('.').map(|(_, ext)| ext.to_ascii_lowercase());
        let hidden = path.split('/').any(|part| part.starts_with('.') || part == "__MACOSX");
        if hidden
            || extension
                .as_deref()
                .is_none_or(|ext| !ALLOWED_EXTENSIONS.contains(&ext))
        {
            skipped += 1;
            continue;
        }
        if !assets.insert(path.clone()) {
            return Err("The H5P package contains duplicate file paths.".into());
        }

        let target = staging.join(&path);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(write_failed)?;
        }
        let mut file = std::fs::File::create_new(&target).map_err(write_failed)?;
        let limit = MAX_ENTRY_BYTES.min(MAX_EXPANDED_BYTES - expanded);
        let written = std::io::copy(&mut entry.by_ref().take(limit + 1), &mut file)
            .map_err(|_| "The H5P package contains a corrupt file.".to_string())?;
        if written > limit {
            return Err("The H5P package is too large once extracted.".into());
        }
        expanded += written;
    }

    let read_json = |path: &str, missing: &str| -> Result<Value, String> {
        if !assets.contains(path) {
            return Err(missing.to_owned());
        }
        let bytes = std::fs::read(staging.join(path)).map_err(write_failed)?;
        serde_json::from_slice(&bytes).map_err(|_| format!("{path} isn't valid JSON."))
    };

    let h5p = read_json("h5p.json", "This isn't an H5P package: h5p.json is missing.")?;
    let content = read_json("content/content.json", "The H5P package has no content/content.json.")?;
    if !content.is_object() {
        return Err("content/content.json must be a JSON object.".into());
    }
    let main_library = h5p["mainLibrary"]
        .as_str()
        .filter(|name| !name.is_empty() && name.len() <= 255)
        .ok_or_else(|| "h5p.json doesn't name a main library.".to_string())?
        .to_owned();
    let dependencies: Vec<Dependency> = serde_json::from_value(h5p["preloadedDependencies"].clone())
        .map_err(|_| "h5p.json lists no preloaded dependencies.".to_string())?;
    let main = dependencies
        .iter()
        .find(|dependency| dependency.machine_name == main_library)
        .ok_or_else(|| "h5p.json doesn't list its main library as a dependency.".to_string())?;

    for dependency in &dependencies {
        let versioned = format!("{}/library.json", dependency.folder());
        let plain = format!("{}/library.json", dependency.machine_name);
        if !assets.contains(&versioned) && !assets.contains(&plain) {
            return Err(format!(
                "The package doesn't include the {} library. Export it with its libraries (for example from Lumi, or an H5P site with “include libraries” on).",
                if dependency.machine_name == main.machine_name {
                    "main"
                } else {
                    dependency.machine_name.as_str()
                }
            ));
        }
    }

    let title = h5p["title"]
        .as_str()
        .unwrap_or_default()
        .trim()
        .chars()
        .take(255)
        .collect();
    Ok(PreparedPackage {
        manifest: Manifest {
            title,
            main_library,
            dependencies,
        },
        assets,
        skipped,
    })
}

/// Headers for the sandboxed player and its content: an opaque origin that may run scripts and
/// load files from these two prefixes only.
pub fn content_security_policy(content_base: &str, player_base: &str) -> String {
    format!(
        "sandbox allow-scripts; default-src 'none'; script-src 'unsafe-inline' 'unsafe-eval' {content_base} {player_base}; \
         style-src 'unsafe-inline' {content_base} {player_base}; img-src data: blob: {content_base} {player_base}; \
         media-src blob: {content_base}; font-src data: {content_base} {player_base}; connect-src {content_base}; \
         frame-src 'self' about: blob:; object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'self'"
    )
}

/// The player document: runs h5p-standalone in the sandbox and relays xAPI statements to the
/// parent page, which posts them to the server. Storage is stubbed because a sandboxed opaque
/// origin has no `localStorage`. No `user` is passed: H5P core would then try to sync user data
/// over AJAX, and the server already knows the learner from the session token.
pub fn player_html(config: &Value) -> String {
    let config = config
        .to_string()
        .replace('<', "\\u003c")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029");
    let player = config_value(config.as_str(), "player");

    format!(
        r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>H5P</title>
<script>(function(){{"use strict";
try{{window.localStorage.getItem("x");}}catch(error){{var store={{}};var memory={{getItem:function(k){{return Object.prototype.hasOwnProperty.call(store,k)?store[k]:null;}},setItem:function(k,v){{store[k]=String(v);}},removeItem:function(k){{delete store[k];}},clear:function(){{store={{}};}},key:function(i){{return Object.keys(store)[i]||null;}},get length(){{return Object.keys(store).length;}}}};
try{{Object.defineProperty(window,"localStorage",{{configurable:true,get:function(){{return memory;}}}});}}catch(ignored){{}}
try{{Object.defineProperty(window,"sessionStorage",{{configurable:true,get:function(){{return memory;}}}});}}catch(ignored){{}}}}
}})();</script>
<link rel="stylesheet" href="{player}styles/h5p.css">
<style>html,body{{margin:0;padding:0;background:#fff;font-family:system-ui,sans-serif}}#h5p{{min-height:200px}}</style>
</head><body><div id="h5p"></div>
<script src="{player}main.bundle.js"></script>
<script>(function(){{"use strict";
var config={config};
function send(type,extra){{var message={{type:type,channel:config.channel}};for(var key in extra){{message[key]=extra[key];}}parent.postMessage(message,config.parentOrigin);}}
var options={{h5pJsonPath:config.content,frameJs:config.player+"frame.bundle.js",frameCss:config.player+"styles/h5p.css",embedType:"div",id:"athenemy",title:config.title,frame:false,copyright:false,export:false,embed:false,icon:false,fullScreen:false}};
new H5PStandalone.H5P(document.getElementById("h5p"),options).then(function(){{
send("athenemy:h5p:ready",{{}});
H5P.externalDispatcher.on("xAPI",function(event){{var statement=event&&event.data&&event.data.statement;if(!statement)return;send("athenemy:h5p:xapi",{{statement:JSON.parse(JSON.stringify(statement))}});}});
}}).catch(function(error){{send("athenemy:h5p:error",{{message:String(error&&error.message||error)}});}});
}})();</script>
</body></html>"#
    )
}

fn config_value(config: &str, key: &str) -> String {
    serde_json::from_str::<Value>(config)
        .ok()
        .and_then(|value| value[key].as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// The parts of an xAPI statement Athenemy records.
#[derive(Debug, Default, PartialEq)]
pub struct Statement {
    pub verb: String,
    pub completed: bool,
    pub success: Option<bool>,
    pub raw: Option<f64>,
    pub max: Option<f64>,
    pub scaled: Option<f64>,
}

/// Reads a top-level statement (sub-content statements carry a parent and are ignored). Scores
/// are range-checked; anything malformed returns `None`.
pub fn read_statement(statement: &Value) -> Option<Statement> {
    let verb = statement["verb"]["id"].as_str()?.rsplit('/').next()?.to_owned();
    if !statement["context"]["contextActivities"]["parent"].is_null() {
        return None;
    }
    let result = &statement["result"];
    let raw = result["score"]["raw"].as_f64();
    let max = result["score"]["max"].as_f64();
    if let (Some(raw), Some(max)) = (raw, max)
        && (!(0.0..=100_000.0).contains(&max) || raw < 0.0 || raw > max)
    {
        return None;
    }
    let scaled = match result["score"]["scaled"].as_f64() {
        Some(scaled) if (0.0..=1.0).contains(&scaled) => Some(scaled),
        Some(_) => return None,
        None => match (raw, max) {
            (Some(raw), Some(max)) if max > 0.0 => Some(raw / max),
            _ => None,
        },
    };
    let completed = matches!(verb.as_str(), "completed" | "passed" | "failed")
        || (verb == "answered" && result["completion"].as_bool() == Some(true));

    Some(Statement {
        completed,
        success: result["success"].as_bool(),
        raw,
        max,
        scaled,
        verb,
    })
}

#[cfg(test)]
mod tests {
    use std::io::{Cursor, Write};

    use serde_json::json;

    use super::*;

    fn zip_with(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut buffer = Cursor::new(Vec::new());
        {
            let mut zip = zip::ZipWriter::new(&mut buffer);
            for (name, bytes) in entries {
                zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
                zip.write_all(bytes).unwrap();
            }
            zip.finish().unwrap();
        }
        buffer.into_inner()
    }

    const H5P_JSON: &[u8] = br#"{"title":"Check","mainLibrary":"H5P.Check","preloadedDependencies":[{"machineName":"H5P.Check","majorVersion":1,"minorVersion":0}]}"#;

    #[test]
    fn valid_packages_extract_and_skip_unknown_files() {
        let dir = tempfile::tempdir().unwrap();
        let bytes = zip_with(&[
            ("h5p.json", H5P_JSON),
            ("content/content.json", b"{}"),
            ("H5P.Check-1.0/library.json", b"{}"),
            ("H5P.Check-1.0/check.js", b""),
            ("evil.php", b"<?php"),
        ]);
        let package = prepare(Cursor::new(bytes), dir.path()).unwrap();
        assert_eq!(package.manifest.main_library, "H5P.Check");
        assert_eq!(package.skipped, 1);
        assert!(!package.assets.contains("evil.php"));
    }

    #[test]
    fn invalid_packages_explain_why() {
        let check = |entries: &[(&str, &[u8])]| {
            prepare(Cursor::new(zip_with(entries)), tempfile::tempdir().unwrap().path()).unwrap_err()
        };
        assert!(check(&[("content/content.json", b"{}")]).contains("h5p.json"));
        assert!(check(&[("h5p.json", H5P_JSON)]).contains("content.json"));
        assert!(check(&[("h5p.json", H5P_JSON), ("content/content.json", b"{}")]).contains("main library"));
        assert!(check(&[("../h5p.json", H5P_JSON)]).contains("unsupported"));
        assert!(prepare(Cursor::new(b"not a zip".to_vec()), tempfile::tempdir().unwrap().path()).is_err());
    }

    #[test]
    fn statements_are_range_checked() {
        let statement = json!({
            "verb": { "id": "http://adlnet.gov/expapi/verbs/answered" },
            "result": { "score": { "raw": 3, "max": 4 }, "completion": true, "success": true },
            "context": { "contextActivities": {} },
        });
        let read = read_statement(&statement).unwrap();
        assert!(read.completed);
        assert_eq!(read.scaled, Some(0.75));
        let forged = json!({ "verb": { "id": "x/completed" }, "result": { "score": { "raw": 9, "max": 4 } } });
        assert!(read_statement(&forged).is_none());
        let child = json!({ "verb": { "id": "x/completed" }, "context": { "contextActivities": { "parent": [{}] } } });
        assert!(read_statement(&child).is_none());
    }

    #[test]
    fn player_config_cannot_break_out_of_the_script() {
        let html = player_html(&json!({ "title": "</script><script>alert(1)</script>", "player": "/h5p/player/" }));
        assert!(!html.contains("</script><script>alert(1)"));
    }
}

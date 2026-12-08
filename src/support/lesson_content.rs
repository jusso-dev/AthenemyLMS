use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use pulldown_cmark::{CodeBlockKind, CowStr, Event, Options, Parser, Tag, TagEnd, html};
use serde::Serialize;
use syntect::html::{ClassStyle, ClassedHTMLGenerator};
use syntect::parsing::SyntaxSet;
use syntect::util::LinesWithEndings;
use url::Url;

/// Code blocks longer than this are shown unhighlighted, to bound rendering time.
const MAX_HIGHLIGHT_BYTES: usize = 64 * 1024;

/// Renders lesson Markdown (GFM tables, task lists, strikethrough, footnotes, highlighted code)
/// to HTML that is safe to inject. The authoring preview and the learner view both use this, so
/// what instructors preview is exactly what learners see.
pub fn render_markdown(markdown: &str) -> String {
    render_markdown_with_images(markdown, &crate::support::storage::image_url_prefixes())
}

/// Like [`render_markdown`], keeping only images whose URL starts with one of `image_prefixes`.
pub fn render_markdown_with_images(markdown: &str, image_prefixes: &[String]) -> String {
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_GFM;

    let mut unsafe_html = String::new();
    html::push_html(&mut unsafe_html, highlight_code(Parser::new_ext(markdown, options)));

    sanitizer(image_prefixes.to_vec()).clean(&unsafe_html).to_string()
}

/// Replaces fenced code blocks with syntax-highlighted HTML. Highlighting only emits `<span>`s
/// with `hl-` classes around escaped text, and the sanitizer re-checks it all afterwards.
fn highlight_code<'a>(events: impl Iterator<Item = Event<'a>>) -> impl Iterator<Item = Event<'a>> {
    let mut language: Option<String> = None;
    let mut code = String::new();
    let mut in_code = false;

    events.filter_map(move |event| match event {
        Event::Start(Tag::CodeBlock(kind)) => {
            in_code = true;
            code.clear();
            language = match kind {
                CodeBlockKind::Fenced(info) => info.split_whitespace().next().map(str::to_ascii_lowercase),
                CodeBlockKind::Indented => None,
            };
            None
        }
        Event::Text(text) if in_code => {
            code.push_str(&text);
            None
        }
        Event::End(TagEnd::CodeBlock) => {
            in_code = false;
            Some(Event::Html(CowStr::from(code_block(&code, language.take().as_deref()))))
        }
        other => Some(other),
    })
}

fn code_block(code: &str, language: Option<&str>) -> String {
    let label = language
        .filter(|language| {
            language.len() <= 32
                && language
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'-' || b == b'#')
        })
        .map(|language| format!(" class=\"language-{language}\""))
        .unwrap_or_default();
    let body = language
        .filter(|_| code.len() <= MAX_HIGHLIGHT_BYTES)
        .and_then(|language| highlighted(code, language))
        .unwrap_or_else(|| escape(code));

    format!("<pre class=\"code-block\"><code{label}>{body}</code></pre>\n")
}

fn highlighted(code: &str, language: &str) -> Option<String> {
    let syntaxes = syntax_set();
    let syntax = syntaxes
        .find_syntax_by_token(language)
        .or_else(|| syntaxes.find_syntax_by_extension(language))?;
    let mut generator =
        ClassedHTMLGenerator::new_with_class_style(syntax, syntaxes, ClassStyle::SpacedPrefixed { prefix: "hl-" });

    for line in LinesWithEndings::from(code) {
        generator.parse_html_for_line_which_includes_newline(line).ok()?;
    }

    Some(generator.finalize())
}

fn syntax_set() -> &'static SyntaxSet {
    static SYNTAXES: OnceLock<SyntaxSet> = OnceLock::new();

    SYNTAXES.get_or_init(SyntaxSet::load_defaults_newlines)
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn sanitizer(image_prefixes: Vec<String>) -> ammonia::Builder<'static> {
    let mut builder = ammonia::Builder::default();
    builder
        .url_schemes(["http", "https", "mailto"].into())
        .link_rel(Some("noopener noreferrer nofollow"))
        .add_tags(["input"])
        .add_tag_attributes("input", ["type", "checked", "disabled"])
        .add_tag_attributes("th", ["style"])
        .add_tag_attributes("td", ["style"])
        .add_tag_attributes("sup", ["id"])
        .add_tag_attributes("div", ["id"])
        .add_tag_attributes("img", ["loading"])
        .rm_tag_attributes("img", ["align"])
        .id_prefix(Some("md-"))
        .allowed_classes(HashMap::from([
            ("span", HashSet::from_iter(HIGHLIGHT_CLASSES.iter().copied())),
            ("pre", HashSet::from(["code-block"])),
            ("code", HashSet::from_iter(LANGUAGE_CLASSES.iter().copied())),
            (
                "sup",
                HashSet::from(["footnote-reference", "footnote-definition-label"]),
            ),
            ("div", HashSet::from(["footnote-definition"])),
            ("li", HashSet::from(["task-list-item"])),
            ("ul", HashSet::from(["contains-task-list"])),
            ("ol", HashSet::from(["contains-task-list"])),
        ]))
        .attribute_filter(move |element, attribute, value| {
            filter_attribute(element, attribute, value, &image_prefixes)
        });

    builder
}

fn filter_attribute<'u>(
    element: &str,
    attribute: &str,
    value: &'u str,
    image_prefixes: &[String],
) -> Option<Cow<'u, str>> {
    match (element, attribute) {
        ("img", "src") => image_prefixes
            .iter()
            .any(|prefix| value.starts_with(prefix.as_str()))
            .then_some(Cow::Borrowed(value)),
        ("input", "type") => (value == "checkbox").then_some(Cow::Borrowed(value)),
        ("th" | "td", "style") => matches!(value, "text-align: left" | "text-align: center" | "text-align: right")
            .then_some(Cow::Borrowed(value)),
        ("a", "href") if value.starts_with('#') => Some(Cow::Owned(format!("#md-{}", &value[1..]))),
        _ => Some(Cow::Borrowed(value)),
    }
}

/// The class names syntect emits are the scope atoms of the bundled grammars, prefixed `hl-`.
const HIGHLIGHT_CLASSES: &[&str] = &[
    "hl-source",
    "hl-text",
    "hl-comment",
    "hl-line",
    "hl-block",
    "hl-documentation",
    "hl-keyword",
    "hl-control",
    "hl-operator",
    "hl-other",
    "hl-storage",
    "hl-type",
    "hl-modifier",
    "hl-string",
    "hl-quoted",
    "hl-single",
    "hl-double",
    "hl-triple",
    "hl-raw",
    "hl-regexp",
    "hl-interpolated",
    "hl-constant",
    "hl-numeric",
    "hl-language",
    "hl-character",
    "hl-escape",
    "hl-variable",
    "hl-parameter",
    "hl-function",
    "hl-entity",
    "hl-name",
    "hl-class",
    "hl-tag",
    "hl-attribute-name",
    "hl-support",
    "hl-meta",
    "hl-punctuation",
    "hl-definition",
    "hl-separator",
    "hl-section",
    "hl-begin",
    "hl-end",
    "hl-invalid",
    "hl-illegal",
    "hl-markup",
    "hl-heading",
    "hl-bold",
    "hl-italic",
    "hl-inserted",
    "hl-deleted",
    "hl-changed",
    "hl-builtin",
    "hl-declaration",
    "hl-annotation",
    "hl-accessor",
    "hl-key",
    "hl-value",
    "hl-mapping",
    "hl-sequence",
    "hl-property-name",
    "hl-selector",
    "hl-import",
    "hl-include",
    "hl-preprocessor",
    "hl-directive",
    "hl-arguments",
    "hl-brace",
    "hl-bracket",
    "hl-parenthesis",
    "hl-curly",
    "hl-square",
    "hl-round",
    "hl-terminator",
    "hl-statement",
    "hl-assignment",
    "hl-arithmetic",
    "hl-logical",
    "hl-comparison",
    "hl-sql",
    "hl-js",
    "hl-ts",
    "hl-rust",
    "hl-python",
    "hl-shell",
    "hl-css",
    "hl-html",
    "hl-json",
    "hl-yaml",
    "hl-c",
    "hl-java",
    "hl-go",
    "hl-ruby",
    "hl-php",
    "hl-bash",
    "hl-object",
    "hl-array",
    "hl-dictionary",
    "hl-group",
    "hl-structure",
    "hl-namespace",
    "hl-module",
    "hl-macro",
    "hl-lifetime",
    "hl-boolean",
    "hl-null",
    "hl-integer",
    "hl-float",
    "hl-decimal",
    "hl-hex",
    "hl-unit",
    "hl-placeholder",
    "hl-format",
    "hl-template",
    "hl-expression",
    "hl-embedded",
    "hl-symbol",
    "hl-label",
    "hl-tag-name",
    "hl-id",
    "hl-number",
];

const LANGUAGE_CLASSES: &[&str] = &[
    "language-rust",
    "language-rs",
    "language-js",
    "language-javascript",
    "language-ts",
    "language-typescript",
    "language-tsx",
    "language-jsx",
    "language-python",
    "language-py",
    "language-sh",
    "language-bash",
    "language-shell",
    "language-console",
    "language-json",
    "language-yaml",
    "language-yml",
    "language-toml",
    "language-html",
    "language-xml",
    "language-css",
    "language-sql",
    "language-go",
    "language-java",
    "language-c",
    "language-cpp",
    "language-c++",
    "language-cs",
    "language-c#",
    "language-ruby",
    "language-rb",
    "language-php",
    "language-md",
    "language-markdown",
    "language-diff",
    "language-text",
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaybackKind {
    Iframe,
    Video,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct VideoPlayback {
    pub kind: PlaybackKind,
    pub src: String,
    pub title: &'static str,
}

impl VideoPlayback {
    /// An uploaded video, played from the app's authorized media route.
    pub fn uploaded(src: String) -> Self {
        Self {
            kind: PlaybackKind::Video,
            src,
            title: "Lesson video",
        }
    }
}

/// Turns a lesson's video URL into an embeddable source: YouTube (privacy-enhanced) and Vimeo
/// become iframes, direct media files play in a `<video>` element. Other hosts are not embedded.
pub fn video_playback(url: Option<&str>) -> Option<VideoPlayback> {
    let parsed = Url::parse(url?.trim()).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return None;
    }

    if let Some(id) = youtube_id(&parsed) {
        return Some(VideoPlayback {
            kind: PlaybackKind::Iframe,
            src: format!("https://www.youtube-nocookie.com/embed/{id}"),
            title: "YouTube lesson video",
        });
    }

    if let Some(id) = vimeo_id(&parsed) {
        return Some(VideoPlayback {
            kind: PlaybackKind::Iframe,
            src: format!("https://player.vimeo.com/video/{id}"),
            title: "Vimeo lesson video",
        });
    }

    let path = parsed.path().to_ascii_lowercase();
    [".mp4", ".webm", ".mov", ".m4v"]
        .iter()
        .any(|extension| path.ends_with(extension))
        .then(|| VideoPlayback {
            kind: PlaybackKind::Video,
            src: parsed.to_string(),
            title: "Lesson video",
        })
}

fn youtube_id(url: &Url) -> Option<String> {
    let host = url.host_str()?;
    let id = if host == "youtu.be" {
        url.path_segments()?.next().map(str::to_owned)
    } else if host == "youtube.com"
        || host.ends_with(".youtube.com")
        || host == "youtube-nocookie.com"
        || host.ends_with(".youtube-nocookie.com")
    {
        let mut segments = url.path_segments()?;
        match segments.next() {
            Some("embed" | "shorts" | "live") => segments.next().map(str::to_owned),
            _ => url
                .query_pairs()
                .find(|(key, _)| key == "v")
                .map(|(_, value)| value.into_owned()),
        }
    } else {
        None
    }?;

    is_video_id(&id).then_some(id)
}

fn vimeo_id(url: &Url) -> Option<String> {
    let host = url.host_str()?;
    if host != "vimeo.com" && !host.ends_with(".vimeo.com") {
        return None;
    }

    url.path_segments()?
        .find(|segment| !segment.is_empty() && segment.bytes().all(|byte| byte.is_ascii_digit()))
        .map(str::to_owned)
}

fn is_video_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(markdown: &str) -> String {
        render_markdown_with_images(markdown, &["https://".to_owned(), "http://app.test/".to_owned()])
    }

    #[test]
    fn markdown_strips_scripts_and_javascript_links() {
        let html = render("# Hi\n\n<script>alert(1)</script>\n\n[x](javascript:alert(1)) <img src=x onerror=alert(1)>");

        assert!(html.contains("<h1>Hi</h1>"));
        assert!(!html.contains("<script"));
        assert!(!html.contains("javascript:"));
        assert!(!html.contains("onerror"));
    }

    #[test]
    fn gfm_tables_task_lists_strikethrough_and_footnotes_render() {
        let html = render(
            "| Term | Meaning |\n| :--- | ---: |\n| LMS | Learning system |\n\n- [x] Read\n- [ ] Quiz\n\n~~old~~ text[^1]\n\n[^1]: A note.",
        );

        assert!(html.contains("<table>"), "{html}");
        assert!(html.contains(r#"<th style="text-align: left">Term</th>"#), "{html}");
        assert!(
            html.contains(r#"<td style="text-align: right">Learning system</td>"#),
            "{html}"
        );
        assert!(
            html.contains(r#"<input disabled="" type="checkbox" checked="">"#),
            "{html}"
        );
        assert!(html.contains(r#"<input disabled="" type="checkbox">"#), "{html}");
        assert!(html.contains("<del>old</del>"), "{html}");
        assert!(
            html.contains(r##"<a href="#md-1" rel="noopener noreferrer nofollow">1</a>"##),
            "{html}"
        );
        assert!(
            html.contains(r#"<div class="footnote-definition" id="md-1">"#),
            "{html}"
        );
    }

    #[test]
    fn fenced_code_is_highlighted_and_escaped() {
        let html = render("```rust\nfn main() { let x = \"<b>\"; }\n```\n\n```\n<script>raw</script>\n```");

        assert!(
            html.contains(r#"<pre class="code-block"><code class="language-rust">"#),
            "{html}"
        );
        assert!(html.contains(r#"<span class="hl-"#), "{html}");
        assert!(html.contains("&lt;b&gt;"), "{html}");
        assert!(html.contains("&lt;script&gt;raw&lt;/script&gt;"), "{html}");
        assert!(!html.contains("<script"), "{html}");
    }

    #[test]
    fn images_only_load_from_allowed_urls() {
        let html = render(
            "![ok](https://cdn.example.com/a.png) ![app](http://app.test/storage/b.png) ![plain](http://evil.test/c.png) ![data](data:image/png;base64,AAAA) ![js](javascript:alert(1))",
        );

        assert!(html.contains(r#"src="https://cdn.example.com/a.png""#), "{html}");
        assert!(html.contains(r#"src="http://app.test/storage/b.png""#), "{html}");
        assert!(!html.contains("evil.test"), "{html}");
        assert!(!html.contains("data:"), "{html}");
        assert!(!html.contains("javascript:"), "{html}");
    }

    #[test]
    fn xss_payloads_are_neutralised() {
        let payloads = [
            "<img src=x onerror=alert(1)>",
            "<svg/onload=alert(1)>",
            "<iframe src=javascript:alert(1)></iframe>",
            "[a](javascript:alert(1))",
            "[a](JaVaScRiPt:alert(1))",
            "[a](&#106;avascript:alert(1))",
            "[a](data:text/html;base64,PHNjcmlwdD5hbGVydCgxKTwvc2NyaXB0Pg==)",
            "![x](javascript:alert(1))",
            "<a href=\"javascript:alert(1)\">x</a>",
            "<details open ontoggle=alert(1)>",
            "<style>body{display:none}</style>",
            "<input type=\"text\" onfocus=alert(1) autofocus>",
            "<form action=\"https://evil.test\"><button>x</button></form>",
            "| a |\n| - |\n| <script>alert(1)</script> |",
            "- [ ] <img src=x onerror=alert(1)>",
            "text[^x]\n\n[^x]: <script>alert(1)</script>",
            "<div style=\"background:url(javascript:alert(1))\">x</div>",
            "<span class=\"hl-source\" onclick=alert(1)>x</span>",
            "```js\n</code></pre><script>alert(1)</script>\n```",
            "```\"><script>alert(1)</script>\nx\n```",
        ];

        for payload in payloads {
            let html = render(payload).to_ascii_lowercase();
            for tag in ["<script", "<iframe", "<svg", "<style", "<form", "<button"] {
                assert!(!html.contains(tag), "{payload:?} rendered {tag}: {html}");
            }
            for attribute in [
                " onerror=",
                " onload=",
                " ontoggle=",
                " onfocus=",
                " onclick=",
                " style=\"background",
                " autofocus",
            ] {
                assert!(!html.contains(attribute), "{payload:?} rendered {attribute}: {html}");
            }
            for url in [
                "href=\"javascript:",
                "src=\"javascript:",
                "href=\"data:",
                "src=\"data:",
                "href=\"&#106;",
            ] {
                assert!(!html.contains(url), "{payload:?} rendered {url}: {html}");
            }
            assert!(!html.contains(r#"type="text""#), "{payload:?}: {html}");
        }
    }

    #[test]
    fn youtube_and_vimeo_urls_become_embeds() {
        let youtube = video_playback(Some("https://www.youtube.com/watch?v=dQw4w9WgXcQ")).unwrap();
        assert_eq!(youtube.src, "https://www.youtube-nocookie.com/embed/dQw4w9WgXcQ");

        let short = video_playback(Some("https://youtu.be/dQw4w9WgXcQ")).unwrap();
        assert_eq!(short.src, youtube.src);

        let vimeo = video_playback(Some("https://vimeo.com/76979871")).unwrap();
        assert_eq!(vimeo.src, "https://player.vimeo.com/video/76979871");

        let file = video_playback(Some("https://cdn.example.com/intro.MP4")).unwrap();
        assert_eq!(file.kind, PlaybackKind::Video);
    }

    #[test]
    fn unsupported_urls_are_not_embedded() {
        assert!(video_playback(Some("javascript:alert(1)")).is_none());
        assert!(video_playback(Some("https://evil.example.com/page")).is_none());
        assert!(video_playback(Some("https://youtube.com/watch?v=<script>")).is_none());
        assert!(video_playback(None).is_none());
    }
}

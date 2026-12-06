use pulldown_cmark::{Options, Parser, html};
use serde::Serialize;
use url::Url;

/// Renders lesson Markdown to HTML that is safe to inject: raw HTML and dangerous URLs are
/// stripped by ammonia after pulldown-cmark renders it.
pub fn render_markdown(markdown: &str) -> String {
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_HEADING_ATTRIBUTES;

    let mut unsafe_html = String::new();
    html::push_html(&mut unsafe_html, Parser::new_ext(markdown, options));

    ammonia::Builder::default()
        .url_schemes(["http", "https", "mailto"].into())
        .clean(&unsafe_html)
        .to_string()
}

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

    #[test]
    fn markdown_strips_scripts_and_javascript_links() {
        let html = render_markdown(
            "# Hi\n\n<script>alert(1)</script>\n\n[x](javascript:alert(1)) <img src=x onerror=alert(1)>",
        );

        assert!(html.contains("<h1>Hi</h1>"));
        assert!(!html.contains("<script"));
        assert!(!html.contains("javascript:"));
        assert!(!html.contains("onerror"));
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

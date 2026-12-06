use laravel::http::UploadedFile;
use laravel::storage;

use crate::models::{Lesson, LessonResource};

/// Where an uploaded file ended up and how learners reach it.
pub struct StoredFile {
    pub key: String,
    pub url: String,
    pub mime_type: Option<String>,
    pub size: i64,
}

/// Course media goes to S3-compatible storage when it's the default disk, else the public disk.
pub fn disk_name() -> &'static str {
    if laravel::config().filesystems.default == "s3" {
        "s3"
    } else {
        "public"
    }
}

pub async fn store(file: &UploadedFile, directory: &str) -> laravel::Result<StoredFile> {
    let disk = disk_name();
    let key = file.store(directory).disk(disk).await?;
    let url = storage::disk(disk)?.url(&key).await?;

    Ok(StoredFile {
        key,
        url,
        mime_type: file.content_type().map(str::to_owned),
        size: file.size() as i64,
    })
}

pub async fn delete(key: Option<&str>) -> laravel::Result<()> {
    if let Some(key) = key.filter(|key| !key.is_empty()) {
        storage::disk(disk_name())?.delete(key).await?;
    }

    Ok(())
}

/// Collects stored video and resource keys for lessons in these sections, to delete after the rows go.
pub async fn keys_for_sections(section_ids: Vec<i64>) -> laravel::Result<Vec<String>> {
    let lessons = Lesson::query()
        .filter(Lesson::section_id.is_in(section_ids))
        .get()
        .await?;
    let lesson_ids: Vec<i64> = lessons.iter().map(|lesson| lesson.id).collect();
    let resource_keys = LessonResource::query()
        .filter(LessonResource::lesson_id.is_in(lesson_ids))
        .pluck(LessonResource::file_key)
        .await?;

    Ok(lessons
        .into_iter()
        .filter_map(|lesson| lesson.video_asset_key)
        .chain(resource_keys.into_iter().flatten())
        .collect())
}

pub async fn delete_all(keys: &[String]) -> laravel::Result<()> {
    for key in keys {
        delete(Some(key)).await?;
    }

    Ok(())
}

/// Classifies a lesson video URL; `None` means the URL isn't a playable source we support.
pub fn video_provider(url: &str) -> Option<&'static str> {
    let lower = url.to_ascii_lowercase();
    let host = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))?
        .split(['/', '?', '#'])
        .next()?
        .trim_start_matches("www.")
        .trim_start_matches("m.");

    if matches!(host, "youtube.com" | "youtu.be" | "youtube-nocookie.com") {
        return Some("youtube");
    }
    if host == "vimeo.com" || host == "player.vimeo.com" {
        return Some("vimeo");
    }

    let path = lower.split(['?', '#']).next().unwrap_or_default();
    [".mp4", ".webm", ".ogg", ".mov", ".m3u8"]
        .iter()
        .any(|extension| path.ends_with(extension))
        .then_some("direct")
}

#[cfg(test)]
mod tests {
    use super::video_provider;

    #[test]
    fn video_urls_are_classified_by_host_or_extension() {
        assert_eq!(video_provider("https://www.youtube.com/watch?v=abc"), Some("youtube"));
        assert_eq!(video_provider("https://youtu.be/abc"), Some("youtube"));
        assert_eq!(video_provider("https://vimeo.com/123"), Some("vimeo"));
        assert_eq!(
            video_provider("https://cdn.example.com/intro.mp4?sig=1"),
            Some("direct")
        );
        assert_eq!(video_provider("https://example.com/page"), None);
        assert_eq!(video_provider("javascript:alert(1)"), None);
    }
}

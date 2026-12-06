use laravel::crypt;
use laravel::http::UploadedFile;
use laravel::storage::{self, Disk, SignedRequest};
use laravel::stream::TryStreamExt;
use laravel::time::ToSpan;
use serde::{Deserialize, Serialize};

use crate::models::{Lesson, LessonResource};
use crate::support::storage::{COURSE_MEDIA, is_object_storage};

/// The largest lesson video accepted straight into object storage, in bytes.
pub const MAX_DIRECT_VIDEO_BYTES: u64 = 5 * 1024 * 1024 * 1024;
/// How long a browser has to finish a direct upload once it is signed.
const UPLOAD_MINUTES: i64 = 60;

/// Where an uploaded file ended up.
pub struct StoredFile {
    pub key: String,
    pub mime_type: Option<String>,
    pub size: i64,
}

/// Lesson videos and resources live on the private course media disk; learners reach them through
/// authorized routes rather than public URLs.
pub fn disk() -> laravel::Result<Disk> {
    storage::disk(COURSE_MEDIA)
}

/// Whether lesson videos should upload straight to object storage rather than through the app.
pub fn supports_direct_upload() -> bool {
    is_object_storage(COURSE_MEDIA)
}

pub async fn store(file: &UploadedFile, directory: &str) -> laravel::Result<StoredFile> {
    let key = file.store(directory).disk(COURSE_MEDIA).await?;

    Ok(StoredFile {
        key,
        mime_type: file.content_type().map(str::to_owned),
        size: file.size() as i64,
    })
}

pub async fn delete(key: Option<&str>) -> laravel::Result<()> {
    if let Some(key) = key.filter(|key| !key.is_empty()) {
        disk()?.delete(key).await?;
    }

    Ok(())
}

/// A direct upload the browser was allowed to make, sealed so the finalize request can't change it.
#[derive(Serialize, Deserialize)]
struct UploadClaim {
    lesson_id: i64,
    key: String,
    size: u64,
    content_type: String,
    expires_at: i64,
}

pub struct DirectUpload {
    pub request: SignedRequest,
    pub token: String,
}

/// Signs a PUT straight to object storage for a lesson video, and a token to finalize it with.
pub async fn sign_video_upload(
    course_id: i64,
    lesson_id: i64,
    extension: &str,
    size: u64,
    content_type: &str,
) -> laravel::Result<DirectUpload> {
    let key = format!("courses/{course_id}/videos/{}.{extension}", laravel::str::random(40));
    let request = disk()?.temporary_upload_url(&key, UPLOAD_MINUTES.minutes()).await?;
    let claim = UploadClaim {
        lesson_id,
        key,
        size,
        content_type: content_type.to_owned(),
        expires_at: (laravel::now() + (UPLOAD_MINUTES + 5).minutes())
            .timestamp()
            .as_second(),
    };
    let token = crypt::encrypt_string(&serde_json::to_string(&claim)?)?;

    Ok(DirectUpload { request, token })
}

/// Checks a finished direct upload against what was signed: same lesson, same size, and bytes
/// that really are a video. Anything that fails is deleted.
pub async fn finalize_video_upload(
    course_id: i64,
    lesson_id: i64,
    token: &str,
) -> laravel::Result<Result<StoredFile, String>> {
    let Some(claim) = crypt::decrypt_string(token)
        .ok()
        .and_then(|json| serde_json::from_str::<UploadClaim>(&json).ok())
    else {
        return Ok(Err("This upload can't be verified. Upload the video again.".into()));
    };

    if claim.lesson_id != lesson_id
        || !claim.key.starts_with(&format!("courses/{course_id}/videos/"))
        || claim.expires_at < laravel::now().timestamp().as_second()
    {
        return Ok(Err("This upload has expired. Upload the video again.".into()));
    }

    let disk = disk()?;
    let metadata = match disk.metadata(&claim.key).await {
        Ok(metadata) => metadata,
        Err(error) if error.is::<storage::NotFound>() => {
            return Ok(Err("The video didn't finish uploading. Try again.".into()));
        }
        Err(error) => return Err(error),
    };

    let head = read_head(&disk, &claim.key).await?;
    let problem = if metadata.size != claim.size || metadata.size > MAX_DIRECT_VIDEO_BYTES {
        Some("The uploaded video doesn't match the file that was signed.")
    } else if !looks_like_video(&head) {
        Some("The uploaded file isn't an MP4, MOV, WebM, or Ogg video.")
    } else {
        None
    };

    if let Some(problem) = problem {
        disk.delete(&claim.key).await?;
        return Ok(Err(problem.into()));
    }

    Ok(Ok(StoredFile {
        key: claim.key,
        mime_type: Some(claim.content_type),
        size: metadata.size as i64,
    }))
}

async fn read_head(disk: &Disk, key: &str) -> laravel::Result<Vec<u8>> {
    let mut file = disk.read_stream(key).await?;
    let mut head = Vec::new();

    while head.len() < 16 {
        match file.stream.try_next().await? {
            Some(chunk) => head.extend_from_slice(&chunk),
            None => break,
        }
    }

    Ok(head)
}

/// Recognises the container formats browsers play: ISO-BMFF (MP4/MOV/M4V), Matroska/WebM, and Ogg.
pub fn looks_like_video(head: &[u8]) -> bool {
    head.get(4..8) == Some(b"ftyp") || head.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]) || head.starts_with(b"OggS")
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
    use super::{looks_like_video, video_provider};

    #[test]
    fn video_containers_are_recognised_by_their_magic_bytes() {
        assert!(looks_like_video(b"\0\0\0\x18ftypmp42"));
        assert!(looks_like_video(&[0x1A, 0x45, 0xDF, 0xA3, 0x01]));
        assert!(looks_like_video(b"OggS\0\x02"));
        assert!(!looks_like_video(b"<html><script>"));
        assert!(!looks_like_video(b""));
    }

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

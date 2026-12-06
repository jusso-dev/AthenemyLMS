use laravel::config::filesystems::DiskConfig;

/// Private lesson videos and resources.
pub const COURSE_MEDIA: &str = "course_media";
/// Extracted SCORM packages.
pub const SCORM: &str = "scorm";
/// Publicly served images: avatars, portal logos, and slide images.
pub const PUBLIC: &str = "public";

/// The disk for other private files, such as assignment submissions: the default disk, unless
/// that is the publicly served `public` disk.
pub fn private() -> String {
    crate::config::filesystems::private_disk(&laravel::config().filesystems.default).to_owned()
}

/// Whether a disk's new files land in an S3-compatible bucket, so browsers can be sent straight
/// to it with presigned URLs instead of streaming through the app.
pub fn is_object_storage(name: &str) -> bool {
    let config = &laravel::config().filesystems;
    let mut name = name;

    for _ in 0..8 {
        match config.disks.get(name) {
            Some(DiskConfig::S3(_) | DiskConfig::LaravelCloud(_)) => return true,
            Some(DiskConfig::ReadThrough(disk)) => name = &disk.primary,
            _ => return false,
        }
    }

    false
}

/// URL prefixes lesson Markdown may load images from: HTTPS anywhere, this app, and the public disk.
pub fn image_url_prefixes() -> Vec<String> {
    let config = laravel::config();
    let mut prefixes = vec!["https://".to_owned()];
    prefixes.push(format!("{}/", config.app.url.trim_end_matches('/')));

    match config.filesystems.disks.get(PUBLIC) {
        Some(DiskConfig::S3(disk)) => prefixes.extend(disk.public_url.clone()),
        Some(DiskConfig::LaravelCloud(disk)) => prefixes.extend(disk.public_url.clone()),
        _ => {}
    }

    prefixes
}

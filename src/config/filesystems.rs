use laravel::config::filesystems::{Filesystems, LocalDisk, ReadThroughDisk, S3Disk};
use laravel::config::{self, Env};

/// Disks the app relies on, beyond Laravel's `local`, `public`, and `s3`:
///
/// - `public` becomes an S3 bucket when `AWS_PUBLIC_BUCKET` is set, so avatars and logos never
///   share a bucket with private course files.
/// - `course_media` holds private lesson videos and resources; it reads through to `public`,
///   where uploads lived before they became private.
/// - `scorm` holds extracted packages; it reads through to `storage/app`, where packages were
///   extracted before storage moved to disks.
#[config::section]
fn filesystems(env: &Env) -> Filesystems {
    let mut filesystems = Filesystems::from_env(env);

    if let Some(bucket) = env
        .get::<String>("AWS_PUBLIC_BUCKET")
        .filter(|bucket| !bucket.is_empty())
    {
        let mut public = S3Disk::from_env(env);
        public.bucket = bucket;
        public.public_url = env.get::<String>("AWS_PUBLIC_URL").filter(|url| !url.is_empty());
        filesystems.add_disk("public", public);
    }

    let private = private_disk(&filesystems.default).to_owned();
    filesystems.add_disk("legacy_app", LocalDisk::new("storage/app"));
    filesystems.add_disk(
        "course_media",
        ReadThroughDisk::new(private.clone(), "public").without_promotion(),
    );
    filesystems.add_disk("scorm", ReadThroughDisk::new(private, "legacy_app").without_promotion());

    filesystems
}

/// The default disk holds private files unless it is the publicly served `public` disk.
pub fn private_disk(default: &str) -> &str {
    if default == "public" { "local" } else { default }
}

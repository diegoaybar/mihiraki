//! Looks for a newer Mihiraki on GitHub and installs it over the running app.
//!
//! The check reads the public releases API with the `curl` built into macOS, at most once a
//! day: the answer is cached in `~/Library/Caches/mihiraki`. Installing downloads the release's
//! disk image, checks it against the release's SHA-256 list, copies the app out of it, checks
//! its signature, bundle identifier and version, swaps it in place of the running bundle and
//! opens it again. Anything that does not fit (not a bundle, a read-only or translocated
//! location, a failed download or check) is returned as an error, and the window opens the
//! release page instead.

use std::cmp::Ordering;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime};

use mihiraki_anilist::Json;

const LATEST_RELEASE_API: &str = "https://api.github.com/repos/diegoaybar/mihiraki/releases/latest";
const RELEASES_PREFIX: &str = "https://github.com/diegoaybar/mihiraki/releases/";
pub const RELEASES_PAGE: &str = "https://github.com/diegoaybar/mihiraki/releases/latest";
const DISK_IMAGE: &str = "Mihiraki-macos.dmg";
const CHECKSUMS: &str = "SHA256SUMS.txt";
const BUNDLE_ID: &str = "io.github.mihiraki";
const CACHE_FILE: &str = "latest-release.json";
pub const CHECK_EVERY: Duration = Duration::from_secs(24 * 3600);

/// The version this app was built as. Debug builds can pretend to be another version with
/// `MIHIRAKI_PRETEND_VERSION=0.1.0`, to try the update notice.
pub fn current_version() -> String {
    #[cfg(debug_assertions)]
    if let Ok(version) = std::env::var("MIHIRAKI_PRETEND_VERSION") {
        return version;
    }
    env!("CARGO_PKG_VERSION").to_string()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    numbers: [u64; 3],
    pre: Option<String>,
}

impl Version {
    /// Reads `1.2.3`, `v1.2`, `1.2.3-beta.1` or `1.2.3+build`. Missing numbers count as 0.
    pub fn parse(text: &str) -> Option<Version> {
        let text = text.trim();
        let text = text
            .strip_prefix('v')
            .or_else(|| text.strip_prefix('V'))
            .unwrap_or(text);
        let text = text.split('+').next().unwrap_or(text);
        let (core, pre) = match text.split_once('-') {
            Some((core, pre)) if !pre.is_empty() => (core, Some(pre.to_string())),
            Some(_) => return None,
            None => (text, None),
        };
        let mut numbers = [0; 3];
        for (index, part) in core.split('.').enumerate() {
            if index == 3 || part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            numbers[index] = part.parse().ok()?;
        }
        Some(Version { numbers, pre })
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        self.numbers
            .cmp(&other.numbers)
            .then_with(|| match (&self.pre, &other.pre) {
                (None, None) => Ordering::Equal,
                (None, Some(_)) => Ordering::Greater,
                (Some(_), None) => Ordering::Less,
                (Some(a), Some(b)) => compare_pre(a, b),
            })
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn compare_pre(a: &str, b: &str) -> Ordering {
    let mut left = a.split('.');
    let mut right = b.split('.');
    loop {
        match (left.next(), right.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) => {
                let order = match (x.parse::<u64>(), y.parse::<u64>()) {
                    (Ok(x), Ok(y)) => x.cmp(&y),
                    (Ok(_), Err(_)) => Ordering::Less,
                    (Err(_), Ok(_)) => Ordering::Greater,
                    (Err(_), Err(_)) => x.cmp(y),
                };
                if order != Ordering::Equal {
                    return order;
                }
            }
        }
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [major, minor, patch] = self.numbers;
        write!(f, "{major}.{minor}.{patch}")?;
        if let Some(pre) = &self.pre {
            write!(f, "-{pre}")?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    pub page: String,
    pub disk_image: Option<String>,
    pub checksums: Option<String>,
}

fn release_url(url: Option<&str>) -> Option<String> {
    url.filter(|url| url.starts_with(RELEASES_PREFIX) && !url.contains(".."))
        .map(String::from)
}

/// Reads an answer from `GET /repos/{owner}/{repo}/releases/latest`.
pub fn parse_release(text: &str) -> Result<Release, String> {
    let json = mihiraki_anilist::parse_json(text)?;
    if json.get("draft").and_then(Json::as_bool) == Some(true)
        || json.get("prerelease").and_then(Json::as_bool) == Some(true)
    {
        return Err("the latest release is a draft or a pre-release".into());
    }
    let tag = json
        .get("tag_name")
        .and_then(Json::as_str)
        .ok_or("the release has no tag")?;
    let version = Version::parse(tag).ok_or_else(|| format!("unreadable release tag {tag}"))?;
    let page = release_url(json.get("html_url").and_then(Json::as_str))
        .unwrap_or_else(|| RELEASES_PAGE.to_string());
    let asset = |name: &str| {
        json.get("assets")?
            .as_array()
            .iter()
            .find(|asset| asset.get("name").and_then(Json::as_str) == Some(name))
            .and_then(|asset| release_url(asset.get("browser_download_url").and_then(Json::as_str)))
    };
    Ok(Release {
        version,
        page,
        disk_image: asset(DISK_IMAGE),
        checksums: asset(CHECKSUMS),
    })
}

/// The release, if it is newer than `current`.
pub fn newer(release: Release, current: &str) -> Option<Release> {
    let current = Version::parse(current)?;
    (release.version > current).then_some(release)
}

fn cache_dir() -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    Some(if cfg!(target_os = "macos") {
        home.join("Library/Caches/mihiraki")
    } else {
        home.join(".cache/mihiraki")
    })
}

/// The cached answer if it is younger than `max_age`, otherwise a fresh one from `fetch`,
/// which is then cached. A failed fetch is not cached, so the next launch tries again.
pub fn cached_or_fetch(
    file: Option<&Path>,
    max_age: Duration,
    fetch: impl FnOnce() -> Result<String, String>,
) -> Result<String, String> {
    if let Some(file) = file {
        let fresh = fs::metadata(file)
            .and_then(|metadata| metadata.modified())
            .ok()
            .and_then(|modified| SystemTime::now().duration_since(modified).ok())
            .is_some_and(|age| age < max_age);
        if fresh {
            if let Ok(text) = fs::read_to_string(file) {
                return Ok(text);
            }
        }
    }
    let text = fetch()?;
    if let Some(file) = file {
        if let Some(folder) = file.parent() {
            let _ = fs::create_dir_all(folder);
        }
        let _ = fs::write(file, &text);
    }
    Ok(text)
}

fn fetch_latest() -> Result<String, String> {
    let output = Command::new("curl")
        .args(["-sS", "--max-time", "15"])
        .args(["-H", "Accept: application/vnd.github+json"])
        .args(["-H", &format!("User-Agent: Mihiraki/{}", current_version())])
        .args(["-w", "\n%{http_code}", LATEST_RELEASE_API])
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("could not run curl: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "could not reach GitHub: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    let (body, status) = text.rsplit_once('\n').unwrap_or((&text, ""));
    match status.trim() {
        "200" => Ok(body.to_string()),
        other => Err(format!("GitHub answered with HTTP {other}")),
    }
}

/// Asks GitHub (or the cache from the last day) for the latest release, and returns it if it
/// is newer than this app.
pub fn check() -> Result<Option<Release>, String> {
    let file = cache_dir().map(|folder| folder.join(CACHE_FILE));
    let text = cached_or_fetch(file.as_deref(), CHECK_EVERY, fetch_latest)?;
    Ok(newer(parse_release(&text)?, &current_version()))
}

fn run(program: &str, args: &[&std::ffi::OsStr]) -> Result<String, String> {
    let output = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("could not run {program}: {error}"))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(format!(
            "{program} failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

macro_rules! args {
    ($($arg:expr),* $(,)?) => { &[$(std::ffi::OsStr::new($arg)),*] };
}

/// The `.app` bundle that contains `executable`, which must be at `X.app/Contents/MacOS/name`.
pub fn bundle_of(executable: &Path) -> Option<PathBuf> {
    let bundle = executable.parent()?.parent()?.parent()?;
    let is_bundle = executable.parent()?.file_name()? == "MacOS"
        && executable.parent()?.parent()?.file_name()? == "Contents"
        && bundle
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("app"));
    is_bundle.then(|| bundle.to_path_buf())
}

/// The running app's bundle, if it can be replaced in place.
fn replaceable_bundle() -> Result<PathBuf, String> {
    if !cfg!(target_os = "macos") {
        return Err("updating in place only works on macOS".into());
    }
    let executable = std::env::current_exe()
        .and_then(fs::canonicalize)
        .map_err(|error| format!("could not find the app: {error}"))?;
    let bundle = bundle_of(&executable).ok_or("the app is not running from an .app bundle")?;
    if bundle
        .components()
        .any(|part| part.as_os_str() == "AppTranslocation")
    {
        return Err("macOS is running the app from a temporary read-only copy (move it to Applications first)".into());
    }
    let folder = bundle.parent().ok_or("the app has no folder")?;
    let probe = folder.join(format!(".mihiraki-write-test-{}", std::process::id()));
    fs::write(&probe, b"")
        .map_err(|error| format!("cannot write to {}: {error}", folder.display()))?;
    let _ = fs::remove_file(&probe);
    Ok(bundle)
}

fn download(url: &str, to: &Path) -> Result<(), String> {
    run(
        "curl",
        args!["-sSfL", "--max-time", "900", "-o", to.as_os_str(), url],
    )
    .map(drop)
}

/// The SHA-256 of `name` in a `shasum -a 256` list.
pub fn expected_checksum(list: &str, name: &str) -> Option<String> {
    list.lines().find_map(|line| {
        let (hash, file) = line.trim().split_once(char::is_whitespace)?;
        let file = file.trim_start().trim_start_matches('*');
        (file == name && hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()))
            .then(|| hash.to_ascii_lowercase())
    })
}

fn checksum(file: &Path) -> Result<String, String> {
    let output = run("shasum", args!["-a", "256", file.as_os_str()])?;
    output
        .split_whitespace()
        .next()
        .map(str::to_ascii_lowercase)
        .ok_or_else(|| "shasum printed nothing".into())
}

fn plist_value(bundle: &Path, key: &str) -> Result<String, String> {
    let plist = bundle.join("Contents/Info.plist");
    run(
        "/usr/libexec/PlistBuddy",
        args!["-c", &format!("Print :{key}"), plist.as_os_str()],
    )
    .map(|value| value.trim().to_string())
}

/// Detaches the disk image when dropped, whatever happened while it was attached.
struct Mounted(PathBuf);

impl Drop for Mounted {
    fn drop(&mut self) {
        let _ = run(
            "hdiutil",
            args!["detach", "-quiet", "-force", self.0.as_os_str()],
        );
    }
}

/// Removes the download folder when dropped.
struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Downloads `release`, puts it in place of the running app and returns the app's path, ready
/// to be opened again with [`relaunch`].
pub fn install(release: &Release) -> Result<PathBuf, String> {
    let bundle = replaceable_bundle()?;
    let folder = bundle.parent().ok_or("the app has no folder")?;
    let image_url = release
        .disk_image
        .as_deref()
        .ok_or("the release has no disk image")?;
    let sums_url = release
        .checksums
        .as_deref()
        .ok_or("the release has no checksums")?;

    let scratch =
        Scratch(std::env::temp_dir().join(format!("mihiraki-update-{}", std::process::id())));
    let _ = fs::remove_dir_all(&scratch.0);
    fs::create_dir_all(&scratch.0).map_err(|error| error.to_string())?;
    let image = scratch.0.join(DISK_IMAGE);
    let sums = scratch.0.join(CHECKSUMS);
    download(sums_url, &sums)?;
    download(image_url, &image)?;
    let expected = fs::read_to_string(&sums)
        .ok()
        .and_then(|list| expected_checksum(&list, DISK_IMAGE))
        .ok_or("the checksum list does not mention the disk image")?;
    if checksum(&image)? != expected {
        return Err("the downloaded disk image does not match its checksum".into());
    }

    let mount_point = scratch.0.join("volume");
    fs::create_dir_all(&mount_point).map_err(|error| error.to_string())?;
    run(
        "hdiutil",
        args![
            "attach",
            "-nobrowse",
            "-readonly",
            "-noautoopen",
            "-quiet",
            "-mountpoint",
            mount_point.as_os_str(),
            image.as_os_str()
        ],
    )?;
    let mounted = Mounted(mount_point);
    let source = fs::read_dir(&mounted.0)
        .map_err(|error| error.to_string())?
        .flatten()
        .map(|entry| entry.path())
        .find(|path| {
            path.extension().is_some_and(|extension| extension == "app")
                && fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_dir())
        })
        .ok_or("the disk image has no app in it")?;

    let staged = folder.join(".Mihiraki-update.app");
    let previous = folder.join(".Mihiraki-previous.app");
    let _ = fs::remove_dir_all(&staged);
    let _ = fs::remove_dir_all(&previous);
    run("ditto", args![source.as_os_str(), staged.as_os_str()])?;
    drop(mounted);

    let verified = (|| {
        run(
            "codesign",
            args!["--verify", "--deep", "--strict", staged.as_os_str()],
        )?;
        let id = plist_value(&staged, "CFBundleIdentifier")?;
        if id != BUNDLE_ID {
            return Err(format!("the new app identifies as {id}, not {BUNDLE_ID}"));
        }
        let version = plist_value(&staged, "CFBundleShortVersionString")?;
        if Version::parse(&version).as_ref() != Some(&release.version) {
            return Err(format!(
                "the new app is version {version}, not {}",
                release.version
            ));
        }
        Ok(())
    })();
    if let Err(error) = verified {
        let _ = fs::remove_dir_all(&staged);
        return Err(error);
    }

    fs::rename(&bundle, &previous).map_err(|error| {
        let _ = fs::remove_dir_all(&staged);
        format!("could not move the old app aside: {error}")
    })?;
    if let Err(error) = fs::rename(&staged, &bundle) {
        let _ = fs::rename(&previous, &bundle);
        let _ = fs::remove_dir_all(&staged);
        return Err(format!("could not put the new app in place: {error}"));
    }
    let _ = fs::remove_dir_all(&previous);
    Ok(bundle)
}

/// Opens `bundle` once this process has quit, then quits.
pub fn relaunch(bundle: &Path) -> ! {
    let _ = Command::new("/bin/sh")
        .args([
            "-c",
            r#"while kill -0 "$1" 2>/dev/null; do sleep 0.2; done; exec /usr/bin/open "$2""#,
            "sh",
        ])
        .arg(std::process::id().to_string())
        .arg(bundle)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    std::process::exit(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(text: &str) -> Version {
        Version::parse(text).unwrap_or_else(|| panic!("{text} should parse"))
    }

    #[test]
    fn reads_versions_and_tags() {
        assert_eq!(v("v0.4.0"), v("0.4.0"));
        assert_eq!(v("0.4"), v("0.4.0"));
        assert_eq!(v("1"), v("1.0.0"));
        assert_eq!(v(" V1.2.3+build.7 ").to_string(), "1.2.3");
        assert_eq!(v("1.2.3-beta.1").to_string(), "1.2.3-beta.1");
        for bad in ["", "v", "1..2", "1.2.3.4", "1.x", "one", "1.2-", "-1.2"] {
            assert_eq!(Version::parse(bad), None, "{bad:?} should not parse");
        }
    }

    #[test]
    fn compares_versions() {
        assert!(v("0.5.0") > v("0.4.0"));
        assert!(v("0.4.1") > v("0.4.0"));
        assert!(v("0.10.0") > v("0.9.9"));
        assert!(v("1.0.0") > v("0.99.99"));
        assert!(v("1.0.0") > v("1.0.0-rc.1"));
        assert!(v("1.0.0-rc.2") > v("1.0.0-rc.1"));
        assert!(v("1.0.0-rc.10") > v("1.0.0-rc.9"));
        assert!(v("1.0.0-beta") > v("1.0.0-alpha"));
        assert!(v("1.0.0-alpha.1") > v("1.0.0-alpha"));
        assert_eq!(v("1.0.0").cmp(&v("v1.0")), Ordering::Equal);
    }

    const LATEST: &str = r##"{
        "url": "https://api.github.com/repos/diegoaybar/mihiraki/releases/1",
        "html_url": "https://github.com/diegoaybar/mihiraki/releases/tag/v0.5.0",
        "tag_name": "v0.5.0",
        "name": "Mihiraki 0.5.0",
        "draft": false,
        "prerelease": false,
        "body": "Added:\n- \"Quoted\" things",
        "assets": [
            {"name": "Mihiraki-macos.zip", "size": 8161048,
             "browser_download_url": "https://github.com/diegoaybar/mihiraki/releases/download/v0.5.0/Mihiraki-macos.zip"},
            {"name": "Mihiraki-macos.dmg", "size": 8785872,
             "browser_download_url": "https://github.com/diegoaybar/mihiraki/releases/download/v0.5.0/Mihiraki-macos.dmg"},
            {"name": "SHA256SUMS.txt", "size": 262,
             "browser_download_url": "https://github.com/diegoaybar/mihiraki/releases/download/v0.5.0/SHA256SUMS.txt"}
        ]
    }"##;

    #[test]
    fn reads_the_latest_release() {
        let release = parse_release(LATEST).unwrap();
        assert_eq!(release.version, v("0.5.0"));
        assert_eq!(
            release.page,
            "https://github.com/diegoaybar/mihiraki/releases/tag/v0.5.0"
        );
        assert_eq!(
            release.disk_image.as_deref(),
            Some("https://github.com/diegoaybar/mihiraki/releases/download/v0.5.0/Mihiraki-macos.dmg")
        );
        assert_eq!(
            release.checksums.as_deref(),
            Some("https://github.com/diegoaybar/mihiraki/releases/download/v0.5.0/SHA256SUMS.txt")
        );
        assert_eq!(newer(release.clone(), "0.4.0"), Some(release.clone()));
        assert_eq!(newer(release.clone(), "0.5.0"), None);
        assert_eq!(newer(release, "0.6.0"), None);
    }

    #[test]
    fn ignores_unexpected_releases_and_links() {
        assert!(
            parse_release(&LATEST.replace(r#""prerelease": false"#, r#""prerelease": true"#))
                .is_err()
        );
        assert!(parse_release(
            &LATEST.replace("v0.5.0\",\n        \"name", "nightly\",\n        \"name")
        )
        .is_err());
        assert!(parse_release(r#"{"message": "Not Found"}"#).is_err());
        assert!(parse_release("<html>").is_err());

        let elsewhere = LATEST.replace(
            "https://github.com/diegoaybar/mihiraki/releases/download/v0.5.0/Mihiraki-macos.dmg",
            "https://example.com/Mihiraki-macos.dmg",
        );
        let release = parse_release(&elsewhere).unwrap();
        assert_eq!(release.disk_image, None);
        assert!(release.checksums.is_some());

        let no_assets = parse_release(r#"{"tag_name": "v1.0.0"}"#).unwrap();
        assert_eq!(no_assets.page, RELEASES_PAGE);
        assert_eq!(no_assets.disk_image, None);
    }

    #[test]
    fn finds_a_checksum() {
        let list = "99DC102BBC78620E0B04A1F2E29F733C2D25A7E76CE8BAFE2CCB79616D82912B  Mihiraki-macos.dmg\n\
                    f795c55908af326c35e72e1ae957ab7fe45043e187322268c97b0c1b5381cad3 *Mihiraki-macos.zip\n";
        assert_eq!(
            expected_checksum(list, "Mihiraki-macos.dmg").as_deref(),
            Some("99dc102bbc78620e0b04a1f2e29f733c2d25a7e76ce8bafe2ccb79616d82912b")
        );
        assert!(expected_checksum(list, "Mihiraki-macos.zip").is_some());
        assert_eq!(expected_checksum(list, "mihiraki-cli-macos.tar.gz"), None);
        assert_eq!(
            expected_checksum("short  Mihiraki-macos.dmg", "Mihiraki-macos.dmg"),
            None
        );
    }

    #[test]
    fn finds_the_bundle_around_the_executable() {
        assert_eq!(
            bundle_of(Path::new(
                "/Applications/Mihiraki.app/Contents/MacOS/mihiraki-app"
            )),
            Some(PathBuf::from("/Applications/Mihiraki.app"))
        );
        assert_eq!(
            bundle_of(Path::new("/repo/target/release/mihiraki-app")),
            None
        );
        assert_eq!(
            bundle_of(Path::new("/Applications/Mihiraki/Contents/MacOS/x")),
            None
        );
    }

    #[test]
    fn checks_at_most_once_a_day() {
        let folder =
            std::env::temp_dir().join(format!("mihiraki-update-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let file = folder.join(CACHE_FILE);

        let first = cached_or_fetch(Some(&file), CHECK_EVERY, || Ok("first".into()));
        assert_eq!(first.as_deref(), Ok("first"));
        let second = cached_or_fetch(Some(&file), CHECK_EVERY, || panic!("should use the cache"));
        assert_eq!(second.as_deref(), Ok("first"));
        let expired = cached_or_fetch(Some(&file), Duration::ZERO, || Ok("second".into()));
        assert_eq!(expired.as_deref(), Ok("second"));
        let failed = cached_or_fetch(Some(&file), Duration::ZERO, || Err("offline".into()));
        assert_eq!(failed, Err("offline".to_string()));
        assert_eq!(fs::read_to_string(&file).ok().as_deref(), Some("second"));

        let _ = fs::remove_dir_all(&folder);
    }
}

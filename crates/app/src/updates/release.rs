//! What GitHub says about the newest release.

use serde::Deserialize;

/// Where to ask, and where its files have to come from.
pub const LATEST: &str = "https://api.github.com/repos/Lulu005DEV/photogon/releases/latest";
const OURS: &str = "https://github.com/lulu005dev/photogon/";
/// The page with all downloads.
pub const PAGE: &str = "https://github.com/Lulu005DEV/photogon/releases/latest";

/// A version number such as 0.4.6.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version([u32; 3]);

impl Version {
    pub fn own() -> Self {
        Self::read(env!("CARGO_PKG_VERSION")).unwrap_or(Self([0; 3]))
    }

    /// "0.4.6" or "v0.4.6". Anything else is not one of Photogon's.
    pub fn read(text: &str) -> Option<Self> {
        let text = text.trim();
        let mut parts = text.strip_prefix('v').unwrap_or(text).split('.');
        let mut next = || parts.next()?.parse::<u32>().ok();
        let version = Self([next()?, next()?, next()?]);
        parts.next().is_none().then_some(version)
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.0[0], self.0[1], self.0[2])
    }
}

/// Which of a release's files this copy of Photogon is replaced by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Setup,
    MacZip,
    AppImage,
}

impl Kind {
    fn file(self, v: Version) -> String {
        match self {
            Self::Setup => format!("photogon_{v}_x64-setup.exe"),
            Self::MacZip => format!("photogon_{v}_macos.zip"),
            Self::AppImage => format!("photogon_{v}_x86_64.AppImage"),
        }
    }
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    size: u64,
    #[serde(default)]
    digest: Option<String>,
    browser_download_url: String,
}

#[derive(Deserialize)]
struct Answer {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<Asset>,
}

/// A file of a release, and how to know that it is the right one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Package {
    pub name: String,
    pub from: String,
    pub size: u64,
    /// SHA-256, as GitHub worked it out when the file was put there.
    pub print: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    /// The file for this copy, if it can replace itself.
    pub package: Option<Package>,
}

fn is_ours(address: &str) -> bool {
    let test = cfg!(debug_assertions) && address.starts_with("http://127.0.0.1:");
    test || address.to_ascii_lowercase().starts_with(OURS)
}

/// Reads GitHub's answer. `None` when there is no release in it.
pub fn read(answer: &str, kind: Option<Kind>) -> Option<Release> {
    let answer: Answer = serde_json::from_str(answer).ok()?;
    if answer.draft || answer.prerelease {
        return None;
    }
    let version = Version::read(&answer.tag_name)?;
    let wanted = kind.map(|k| k.file(version));
    let own = answer
        .assets
        .into_iter()
        .find(|a| Some(&a.name) == wanted.as_ref());
    let package = own.and_then(|a| {
        let print = a.digest?.strip_prefix("sha256:")?.to_owned();
        let whole = print.len() == 64 && print.bytes().all(|b| b.is_ascii_hexdigit());
        (whole && is_ours(&a.browser_download_url)).then_some(Package {
            name: a.name,
            from: a.browser_download_url,
            size: a.size,
            print,
        })
    });
    Some(Release { version, package })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(tag: &str, from: &str) -> String {
        let print = "ab".repeat(32);
        format!(
            r#"{{"tag_name": "{tag}", "body": "words", "assets": [
                {{"name": "photogon_0.5.0_macos.zip", "size": 9, "digest": "sha256:{print}",
                  "browser_download_url": "{from}/a.zip"}},
                {{"name": "photogon_0.5.0_x86_64.AppImage", "size": 7, "digest": "sha256:{print}",
                  "browser_download_url": "{from}/b.AppImage"}},
                {{"name": "photogon_0.5.0_x64-setup.exe", "size": 5,
                  "browser_download_url": "{from}/c.exe"}}]}}"#
        )
    }

    #[test]
    fn versions_are_compared_by_number() {
        let v = |t| Version::read(t);
        assert!(v("0.4.10") > v("v0.4.9") && v("1.0.0") > v("0.99.99"));
        // Small steps have two digits at the end. After those comes 0.5.0:
        // to every program 0.4.6 is older than 0.4.51.
        assert!(v("0.4.51") > v("0.4.5") && v("0.4.52") > v("0.4.51"));
        assert!(v("0.5.0") > v("0.4.99") && v("0.4.6") < v("0.4.51"));
        assert_eq!(v("v0.4.6"), v("0.4.6"));
        for odd in ["", "0.4", "0.4.6.1", "0.4.x", "0.5.0-beta"] {
            assert_eq!(v(odd), None, "{odd}");
        }
        assert_eq!(Version::own().to_string(), env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn each_kind_gets_its_own_file() {
        let home = "https://github.com/Lulu005DEV/Photogon/releases/download/v0.5.0";
        let text = answer("v0.5.0", home);
        let r = read(&text, Some(Kind::AppImage)).expect("a release");
        assert_eq!(r.version.to_string(), "0.5.0");
        let p = r.package.expect("a file");
        assert_eq!((p.size, p.from.ends_with("b.AppImage")), (7, true));
        // Without a fingerprint a file is not trusted, and a copy that
        // cannot replace itself needs none.
        for kind in [Some(Kind::Setup), None] {
            let r = read(&text, kind).expect("a release");
            assert_eq!(r.package, None);
        }
    }

    #[test]
    fn files_from_elsewhere_are_refused() {
        for from in [
            "https://github.com/somebody/photogon/releases",
            "https://github.com.example.org/lulu005dev/photogon",
            "http://github.com/Lulu005DEV/Photogon/releases",
        ] {
            let r = read(&answer("v0.5.0", from), Some(Kind::MacZip)).expect("a release");
            assert_eq!(r.package, None, "{from}");
        }
        assert_eq!(read("{}", None), None);
        assert_eq!(read(&answer("nightly", "x"), None), None);
    }
}

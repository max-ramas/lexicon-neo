//! `--check-update`: ask the RMS update center for a newer release.
//!
//! Runs only on explicit request; the editor itself never opens a connection.
//! The request carries channel, OS, CPU architecture and the running version.
//!
//! Trust chain: the `latest` answer only locates a release. A version is reported
//! after `release.json` passed minisign verification against a key compiled into
//! this binary, and its contents name this product and that version.
//! Nothing is downloaded or installed.

use std::path::Path;

use anyhow::{Context, Result, anyhow, bail};
use serde::Deserialize;

/// How the bytes are fetched; everything about trust stays in this module.
#[cfg_attr(feature = "builtin-tls", path = "update/ureq.rs")]
#[cfg_attr(not(feature = "builtin-tls"), path = "update/system.rs")]
mod transport;

const BASE_URL: &str = "https://update.rms-ds.com";
/// Each binary is its own update-center product: `lexn` or `lexnm`.
const PRODUCT: &str = env!("CARGO_BIN_NAME");
const CHANNEL: &str = "stable";
const CURRENT: &str = env!("CARGO_PKG_VERSION");
const DISABLE_ENV: &str = "LEXN_NO_UPDATE_CHECK";
const MAX_RESPONSE_BYTES: u64 = 256 * 1024;
const TIMEOUT_SECS: u64 = 10;

/// Release signing keys trusted by this build (minisign public keys, base64 line).
/// Add the next key *before* rotating, so installed copies can verify the first
/// release signed with it.
const TRUSTED_KEYS: &[&str] = &[
    // rel-2026a: offline production key of the update center.
    "RWTzQ/pE7Yj4phFhGzE5d1fPXTUULnZzQYpeULlnjPSr/g0qrGFVrl3m",
    // ci-lexn-2026a: signs lexn release manifests in GitHub Actions.
    "RWTxzYrFLPr5MNRGMBEFtOE1tg0HvFoBt/JUHwrgZQAdME1tPP+5SEHj",
];

#[derive(Debug, Deserialize)]
struct Latest {
    version: String,
    release_url: String,
}

#[derive(Debug, Deserialize)]
struct Manifest {
    schema: u32,
    product: String,
    version: String,
    channels: Vec<String>,
    artifacts: Vec<Artifact>,
}

#[derive(Debug, Deserialize)]
struct Artifact {
    platform: String,
    arch: String,
}

/// `(platform, arch)` in update-center vocabulary for the running host.
fn host() -> (&'static str, &'static str) {
    let platform = match std::env::consts::OS {
        "macos" => "darwin",
        other => other,
    };
    let arch = match std::env::consts::ARCH {
        "x86_64" => "amd64",
        "aarch64" => "arm64",
        other => other,
    };
    (platform, arch)
}

fn is_newer(candidate: &str, current: &str) -> bool {
    matches!(
        (
            semver::Version::parse(candidate),
            semver::Version::parse(current),
        ),
        (Ok(candidate), Ok(current)) if candidate > current
    )
}

fn disabled(value: Option<&str>) -> bool {
    value.is_some_and(|v| !v.is_empty() && v != "0" && v != "false")
}

/// Check the signature, then check that the signed content is what was announced.
fn verify_manifest(
    bytes: &[u8],
    signature: &str,
    keys: &[&str],
    announced: &str,
    (platform, arch): (&str, &str),
) -> Result<()> {
    let signature = minisign_verify::Signature::decode(signature)
        .map_err(|e| anyhow!("malformed release signature: {e}"))?;
    let signed = keys.iter().any(|key| {
        minisign_verify::PublicKey::from_base64(key)
            .is_ok_and(|key| key.verify(bytes, &signature, false).is_ok())
    });
    if !signed {
        bail!("release signature is not valid for any trusted key");
    }
    let manifest: Manifest =
        serde_json::from_slice(bytes).context("unreadable release manifest")?;
    if manifest.schema != 1
        || manifest.product != PRODUCT
        || manifest.version != announced
        || !manifest.channels.iter().any(|c| c == CHANNEL)
    {
        bail!("the signed release manifest does not match the announced release");
    }
    if !manifest
        .artifacts
        .iter()
        .any(|a| a.platform == platform && a.arch == arch)
    {
        bail!("the signed release has no build for {platform}/{arch}");
    }
    Ok(())
}

/// How to upgrade, judged by where the running binary lives.
fn upgrade_hint(bin: &str, exe: &Path) -> &'static str {
    // The mini build ships only as an archive.
    if bin != "lexn" {
        return "download the newer lexnm archive from the release page";
    }
    let path = exe.to_string_lossy().replace('\\', "/");
    if path.contains("/Cellar/") || path.contains("/homebrew/") || path.contains("/linuxbrew/") {
        "brew upgrade lexn"
    } else if path.contains("/.cargo/bin/") {
        "cargo install lexicon-neo --locked"
    } else if path.starts_with("/usr/bin/") {
        "install the newer .deb / .rpm from the release page"
    } else {
        "download the newer build from the release page"
    }
}

fn get(url: &str) -> Result<(u16, Vec<u8>)> {
    let (status, body) = transport::get(url, &format!("{PRODUCT}/{CURRENT}"))
        .with_context(|| format!("could not reach the update center ({BASE_URL})"))?;
    if body.len() as u64 > MAX_RESPONSE_BYTES {
        bail!("{url}: response is too large");
    }
    Ok((status, body))
}

fn get_ok(url: &str) -> Result<Vec<u8>> {
    match get(url)? {
        (200, body) => Ok(body),
        (status, _) => bail!("GET {url}: HTTP {status}"),
    }
}

/// Human-readable result of one update check.
pub fn check() -> Result<String> {
    if disabled(std::env::var(DISABLE_ENV).ok().as_deref()) {
        return Ok(format!("Update check is disabled by {DISABLE_ENV}."));
    }
    let (platform, arch) = host();
    let url = format!(
        "{BASE_URL}/v1/{PRODUCT}/latest?channel={CHANNEL}&platform={platform}&arch={arch}&current={CURRENT}"
    );
    let latest: Latest = match get(&url)? {
        (200, body) => {
            serde_json::from_slice(&body).context("unexpected update center response")?
        }
        (204, _) => return Ok(format!("{PRODUCT} {CURRENT} is up to date.")),
        (404, _) => {
            return Ok(format!(
                "The update center has no release for {platform}/{arch} yet (running {CURRENT})."
            ));
        }
        (status, _) => bail!("update center answered HTTP {status}"),
    };
    if !is_newer(&latest.version, CURRENT) {
        return Ok(format!("{PRODUCT} {CURRENT} is up to date."));
    }
    if !latest
        .release_url
        .starts_with(&format!("{BASE_URL}/v1/{PRODUCT}/"))
    {
        bail!("update center pointed to an unexpected address");
    }
    let manifest = get_ok(&latest.release_url)?;
    let signature = get_ok(&format!("{}.minisig", latest.release_url))?;
    verify_manifest(
        &manifest,
        &String::from_utf8(signature).context("release signature is not text")?,
        TRUSTED_KEYS,
        &latest.version,
        (platform, arch),
    )?;
    let hint = std::env::current_exe()
        .map(|exe| upgrade_hint(PRODUCT, &std::fs::canonicalize(&exe).unwrap_or(exe)))
        .unwrap_or("download the newer build from the release page");
    Ok(format!(
        "{PRODUCT} {new} is available (running {CURRENT}).\n\
         Upgrade: {hint}\n\
         Release notes: https://github.com/max-ramas/lexicon-neo/releases/tag/v{new}",
        new = latest.version
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    const HOST: (&str, &str) = ("linux", "amd64");

    fn manifest(product: &str, version: &str) -> Vec<u8> {
        format!(
            r#"{{"schema":1,"product":"{product}","version":"{version}","channels":["stable"],
                "artifacts":[{{"platform":"linux","arch":"amd64"}}]}}"#
        )
        .into_bytes()
    }

    /// Returns `(public key, signature)` made with a throwaway key.
    fn sign(bytes: &[u8]) -> (String, String) {
        let pair = minisign::KeyPair::generate_unencrypted_keypair().unwrap();
        let signature = minisign::sign(None, &pair.sk, Cursor::new(bytes), None, None).unwrap();
        (pair.pk.to_base64(), signature.into_string())
    }

    #[test]
    fn accepts_a_matching_signed_manifest() {
        let bytes = manifest(PRODUCT, "9.0.0");
        let (key, signature) = sign(&bytes);
        verify_manifest(&bytes, &signature, &[&key], "9.0.0", HOST).unwrap();
    }

    #[test]
    fn rejects_tampering_and_foreign_keys() {
        let bytes = manifest(PRODUCT, "9.0.0");
        let (key, signature) = sign(&bytes);
        let tampered = manifest(PRODUCT, "9.0.1");
        assert!(verify_manifest(&tampered, &signature, &[&key], "9.0.1", HOST).is_err());
        assert!(verify_manifest(&bytes, &signature, TRUSTED_KEYS, "9.0.0", HOST).is_err());
    }

    #[test]
    fn rejects_signed_but_unrelated_releases() {
        let sibling = if PRODUCT == "lexn" { "lexnm" } else { "lexn" };
        for (product, version, host) in [
            ("rms-memory-mcp", "9.0.0", HOST),
            // The sibling build is another product.
            (sibling, "9.0.0", HOST),
            (PRODUCT, "8.0.0", HOST),
            (PRODUCT, "9.0.0", ("darwin", "arm64")),
        ] {
            let bytes = manifest(product, version);
            let (key, signature) = sign(&bytes);
            assert!(verify_manifest(&bytes, &signature, &[&key], "9.0.0", host).is_err());
        }
    }

    #[test]
    fn trusted_keys_parse() {
        for key in TRUSTED_KEYS {
            assert!(minisign_verify::PublicKey::from_base64(key).is_ok());
        }
    }

    #[test]
    fn version_and_opt_out_rules() {
        assert!(is_newer("0.10.0", "0.9.9"));
        assert!(!is_newer("0.1.1", "0.1.1"));
        assert!(!is_newer("garbage", "0.1.1"));
        assert!(disabled(Some("1")));
        assert!(!disabled(Some("0")));
        assert!(!disabled(None));
    }

    #[test]
    fn upgrade_hint_follows_install_location() {
        assert_eq!(
            upgrade_hint(
                "lexn",
                Path::new("/opt/homebrew/Cellar/lexn/0.1.1/bin/lexn")
            ),
            "brew upgrade lexn"
        );
        assert_eq!(
            upgrade_hint("lexn", Path::new("/home/x/.cargo/bin/lexn")),
            "cargo install lexicon-neo --locked"
        );
        assert!(upgrade_hint("lexn", Path::new("/usr/bin/lexn")).contains(".deb"));
        assert!(upgrade_hint("lexnm", Path::new("/usr/bin/lexnm")).contains("lexnm archive"));
    }
}

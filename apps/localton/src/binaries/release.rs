//! Release coordinates and platform mapping for TON binary archives.
//!
//! Custom releases can use the conventional platform filename even when TON
//! does not publish an official archive for that architecture.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};

use crate::storage::TON_RELEASE;

const OFFICIAL_REPOSITORY: &str = "ton-blockchain/ton";

/// Identifies a compatible TON ZIP without retaining download credentials.
/// Custom sources use either an explicit SHA-256 or the GitHub asset digest.
/// Cache identities include the checksum so changed releases cannot replace
/// binaries already referenced by a node's persisted state.
pub(crate) struct ReleaseSource {
    pub(super) repository: String,
    pub(super) tag: String,
    pub(super) asset: String,
    pub(super) sha256: Option<String>,
    pub(super) pinned: bool,
}

impl ReleaseSource {
    /// Uses the official release and platform checksum shipped with Localton.
    pub(crate) fn pinned() -> Result<Self> {
        Self::new(OFFICIAL_REPOSITORY.into(), TON_RELEASE.into(), None, None)
    }

    /// Validates source coordinates before they can reach URLs or cache paths.
    /// Tags are exact GitHub tags; asset names default to this platform's ZIP.
    pub(crate) fn new(
        repository: String,
        tag: String,
        asset: Option<String>,
        sha256: Option<String>,
    ) -> Result<Self> {
        let parts: Vec<_> = repository.split('/').collect();
        ensure!(
            parts.len() == 2
                && parts.iter().all(|part| {
                    !part.is_empty()
                        && !matches!(*part, "." | "..")
                        && part.bytes().all(|byte| {
                            byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.')
                        })
                }),
            "repository must use OWNER/REPO format"
        );
        ensure!(
            !tag.is_empty()
                && !matches!(tag.as_str(), "." | "..")
                && !tag.chars().any(char::is_control),
            "release must be a nonempty GitHub tag"
        );

        let platform_asset = current_asset()?;
        let repository = repository.to_ascii_lowercase();
        let asset = asset.unwrap_or_else(|| platform_asset.file_name.to_owned());
        ensure!(
            asset.ends_with(".zip")
                && !asset.contains(['/', '\\'])
                && !asset.chars().any(char::is_control),
            "asset must be a ZIP filename"
        );
        let mut sha256 = sha256.map(|digest| digest.to_ascii_lowercase());
        if let Some(digest) = &sha256 {
            validate_sha256(digest)?;
        }

        let official = repository == OFFICIAL_REPOSITORY
            && tag == TON_RELEASE
            && asset == platform_asset.file_name;
        let pinned = if official {
            let digest = platform_asset.sha256.with_context(|| {
                format!(
                    "TON {TON_RELEASE} has no official archive for {}. Use --ton-bin-dir or install a custom release",
                    platform_id()
                )
            })?;
            sha256.get_or_insert_with(|| digest.to_owned()) == digest
        } else {
            false
        };

        Ok(Self {
            repository,
            tag,
            asset,
            sha256,
            pinned,
        })
    }

    /// Separates custom builds by source and digest without using tags as paths.
    pub(super) fn cache_dir(&self, root: &Path, sha256: &str) -> PathBuf {
        if self.pinned {
            return root.join("ton").join(TON_RELEASE);
        }

        let identity = serde_json::to_vec(&[&self.repository, &self.tag, &self.asset, sha256])
            .expect("release coordinates are serializable");
        root.join("ton")
            .join("github")
            .join(hex::encode(Sha256::digest(identity)))
    }
}

/// Applies the same checksum format to user input and GitHub metadata.
pub(super) fn validate_sha256(digest: &str) -> Result<()> {
    ensure!(
        digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit()),
        "SHA-256 must contain exactly 64 hexadecimal digits"
    );
    Ok(())
}

#[derive(Debug, Clone, Copy)]
pub(super) struct ReleaseAsset {
    pub file_name: &'static str,
    pub sha256: Option<&'static str>,
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub(super) fn current_asset() -> Result<ReleaseAsset> {
    Ok(ReleaseAsset {
        file_name: "ton-mac-arm64.zip",
        sha256: Some("f29e8469192b80b237cab433374e0d5f34ce949bf8d2c47312408ffce069aeaa"),
    })
}

#[cfg(all(target_os = "macos", target_arch = "x86_64"))]
pub(super) fn current_asset() -> Result<ReleaseAsset> {
    Ok(ReleaseAsset {
        file_name: "ton-mac-x86-64.zip",
        sha256: None,
    })
}

#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
pub(super) fn current_asset() -> Result<ReleaseAsset> {
    Ok(ReleaseAsset {
        file_name: "ton-linux-arm64.zip",
        sha256: Some("13b3a0c3e03997d61c67084472f40060a4e6230b13a1a902ee2e23f315868911"),
    })
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub(super) fn current_asset() -> Result<ReleaseAsset> {
    Ok(ReleaseAsset {
        file_name: "ton-linux-x86_64.zip",
        sha256: Some("e54b3a80f9c54e1ed3f0d0d332d31e72a1504f2f983c5453e438be213b6e0600"),
    })
}

#[cfg(not(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "macos", target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "aarch64"),
    all(target_os = "linux", target_arch = "x86_64")
)))]
pub(super) fn current_asset() -> Result<ReleaseAsset> {
    anyhow::bail!("automatic TON binary installation supports macOS/Linux on arm64/x86_64")
}

pub(super) fn platform_id() -> String {
    format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn platform_archive_uses_only_the_official_release_checksum() {
        let custom = ReleaseSource::new("acme/ton".into(), TON_RELEASE.into(), None, None).unwrap();
        assert!(!custom.pinned);
        assert!(custom.sha256.is_none());
        if cfg!(all(target_os = "macos", target_arch = "x86_64")) {
            assert!(ReleaseSource::pinned().is_err());
            assert_eq!(custom.asset, "ton-mac-x86-64.zip");
        } else {
            let pinned = ReleaseSource::pinned().unwrap();
            assert!(pinned.pinned);
            validate_sha256(pinned.sha256.as_deref().unwrap()).unwrap();
        }
    }
}

//! SSH handshake trust decisions. Never rewrite the user's OpenSSH file from
//! the asset list: it may contain comments, hashes, aliases or revocations.
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::Path,
};

use hmac::{Hmac, Mac};
use russh::keys::{
    HashAlg, PublicKey, PublicKeyBase64,
    ssh_key::known_hosts::{Entry, HostPatterns, Marker},
};
use sha1::Sha1;

use crate::known_hosts::HostKeyEntry;

#[derive(Debug, PartialEq)]
pub(crate) enum Decision {
    Trusted,
    Unknown,
    Blocked,
    Changed { saved: String, received: String },
}

fn matches(patterns: &HostPatterns, host: &str, port: u16) -> bool {
    match patterns {
        HostPatterns::Patterns(list) => HostKeyEntry::matches_patterns(list, host, port),
        HostPatterns::HashedName { salt, hash } => {
            // OpenSSH |1| uses HMAC-SHA1 for hostname lookup only.
            let name = if port == 22 {
                host.to_owned()
            } else {
                format!("[{host}]:{port}")
            };
            let Ok(mac) = Hmac::<Sha1>::new_from_slice(salt) else {
                return false;
            };
            mac.chain_update(name.as_bytes()).verify_slice(hash).is_ok()
        },
    }
}

fn evaluate(contents: &str, host: &str, port: u16, key: &PublicKey) -> Decision {
    let mut known = false;
    let mut trusted = false;
    let mut prior = None;
    for line in contents.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let normalized = line.split_ascii_whitespace().collect::<Vec<_>>().join(" ");
        let Ok(entry) = normalized.parse::<Entry>() else {
            return Decision::Blocked;
        };
        if !matches(entry.host_patterns(), host, port) {
            continue;
        }
        known = true;
        let same = entry.public_key().key_data() == key.key_data();
        match entry.marker() {
            Some(Marker::Revoked) if same => return Decision::Blocked,
            None if same => trusted = true,
            None if prior.is_none() => {
                prior = Some(entry.public_key().fingerprint(HashAlg::Sha256).to_string())
            },
            _ => {},
        }
    }
    if trusted {
        Decision::Trusted
    } else if let Some(saved) = prior {
        Decision::Changed {
            saved,
            received: key.fingerprint(HashAlg::Sha256).to_string(),
        }
    } else if known {
        Decision::Blocked
    } else {
        Decision::Unknown
    }
}

/// `remember` is only set after explicit confirmation. Re-read under the
/// append lock so two simultaneous prompts cannot pin conflicting identities.
pub(crate) fn check(
    path: &Path,
    host: &str,
    port: u16,
    key: &PublicKey,
    remember: bool,
) -> io::Result<Decision> {
    if host.is_empty()
        || host
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || "!*?,|#@[]".contains(c))
    {
        return Ok(Decision::Blocked);
    }
    let host = host.to_ascii_lowercase();
    let mut file = if remember {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut options = OpenOptions::new();
        options.create(true).read(true).append(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let file = options.open(path)?;
        file.try_lock()?;
        file
    } else {
        match File::open(path) {
            Ok(file) => file,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Decision::Unknown),
            Err(e) => return Err(e),
        }
    };
    const LIMIT: u64 = 16 * 1024 * 1024;
    let mut contents = String::new();
    Read::by_ref(&mut file)
        .take(LIMIT + 1)
        .read_to_string(&mut contents)?;
    if contents.len() as u64 > LIMIT {
        return Ok(Decision::Blocked);
    }
    let decision = evaluate(&contents, &host, port, key);
    if decision != Decision::Unknown || !remember {
        return Ok(decision);
    }
    let name = if port == 22 {
        host
    } else {
        format!("[{host}]:{port}")
    };
    let separator = if contents.is_empty() || contents.ends_with('\n') {
        ""
    } else {
        "\n"
    };
    let line = format!(
        "{separator}{name} {} {}\n",
        key.algorithm(),
        key.public_key_base64()
    );
    if (contents.len() + line.len()) as u64 > LIMIT {
        return Ok(Decision::Blocked);
    }
    file.write_all(line.as_bytes())?;
    file.sync_all()?;
    Ok(Decision::Trusted)
}

//! Synthetic encrypted directory for the GTK group-move and credential workflow.
use std::{num::NonZeroU16, path::PathBuf};

use anyhow::ensure;
use uuid::Uuid;
use zeroize::Zeroizing;
use zeterm_core::entities::catalog::{
    Catalog, Credential, Group, Host, Identity, Settings, Source,
};
use zeterm_storage::vault::{LockedVault, Vault};

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args_os().skip(1);
    let path = PathBuf::from(
        args.next()
            .ok_or_else(|| anyhow::anyhow!("missing fixture path"))?,
    );
    let [east, west, child, host, old, new, key] = [1, 2, 3, 4, 5, 6, 7].map(Uuid::from_u128);
    let pass = "syntheticvault42".to_owned().into();
    let mode = args.next();
    if mode.as_deref() == Some(std::ffi::OsStr::new("--verify-batch")) {
        let vault = LockedVault::read(&path)?.unlock(pass)?;
        let graph = vault.catalog();
        ensure!(graph.hosts().len() == 2);
        for id in [host, Uuid::from_u128(8)] {
            let node = &graph.hosts()[&id];
            ensure!(node.tags == ["ci", "prod"] && node.favorite);
            ensure!(node.group == Some(child) && node.private_note == "synthetic private note");
            ensure!(graph.effective(id)?.identity == Some((new, Source::Group(west))));
        }
        ensure!(vault.get(key) == Some("samplecredential9"));
        return Ok(());
    }
    if mode.as_deref() == Some(std::ffi::OsStr::new("--verify")) {
        let vault = LockedVault::read(&path)?.unlock(pass)?;
        let graph = vault.catalog();
        let result = graph.effective(host)?;
        ensure!(graph.groups()[&child].parent == Some(west));
        ensure!(result.port == (2222, Source::Group(west)));
        ensure!(graph.hosts()[&host].favorite && graph.hosts()[&host].tags == ["ci"]);
        ensure!(graph.hosts()[&host].private_note == "synthetic private note");
        ensure!(vault.get(key) == Some("samplecredential9"));
        let (&operator, created) = graph
            .identities()
            .iter()
            .find(|(_, v)| v.name == "Operator" && v.username == "ops")
            .ok_or_else(|| anyhow::anyhow!("missing new identity"))?;
        let Credential::Password(reference) = created.credential else {
            anyhow::bail!("expected password")
        };
        ensure!(reference != key && vault.get(reference) == Some("synthetic-login-42"));
        if args.next().as_deref() == Some(std::ffi::OsStr::new("--override")) {
            ensure!(result.identity == Some((operator, Source::Host(host))));
            println!(
                "Reopened: explicit Operator overrides identity only; port inherited from West; tags, favorite and private note intact."
            );
        } else {
            ensure!(result.identity == Some((new, Source::Group(west))));
            println!(
                "Reopened: inherited port and identity from West; new credential linked; original credential and private note intact."
            );
        }
        return Ok(());
    }
    let agent = mode.as_deref() == Some(std::ffi::OsStr::new("--agent"));
    let ssh = if agent || mode.as_deref() == Some(std::ffi::OsStr::new("--ssh")) {
        Some(
            args.next()
                .ok_or_else(|| anyhow::anyhow!("missing loopback port"))?
                .to_string_lossy()
                .parse::<NonZeroU16>()?,
        )
    } else {
        None
    };
    let mut graph = Catalog::default();
    for (id, name, username, credential) in [
        (old, "Reader", "read", Credential::Agent),
        (new, "Writer", "write", Credential::Password(key)),
    ] {
        graph.save_identity(
            id,
            Identity {
                name: name.into(),
                username: username.into(),
                credential,
            },
        )?;
    }
    for (id, name, parent, port, identity) in [
        (east, "East", None, 2201, Some(old)),
        (
            west,
            "West",
            None,
            ssh.map_or(2222, NonZeroU16::get),
            Some(if agent { old } else { new }),
        ),
        (
            child,
            "Lab",
            Some(if ssh.is_some() { west } else { east }),
            0,
            None,
        ),
    ] {
        graph.save_group(
            id,
            Group {
                name: name.into(),
                parent,
                settings: Settings {
                    port: NonZeroU16::new(port),
                    identity,
                },
            },
        )?;
    }
    graph.save_host(
        host,
        Host {
            name: "Build".into(),
            address: if ssh.is_some() {
                "127.0.0.1"
            } else {
                "build.invalid"
            }
            .into(),
            settings: Settings::default(),
            group: Some(child),
            tags: vec!["ci".into()],
            favorite: true,
            private_note: "synthetic private note".into(),
        },
    )?;
    if ssh.is_some()
        && let Some(port) = args.next()
    {
        let mut second = graph.hosts()[&host].clone();
        second.name = "Deploy".into();
        second.settings.port = Some(port.to_string_lossy().parse()?);
        graph.save_host(Uuid::from_u128(8), second)?;
    }
    let mut vault = Vault::default();
    vault.put(key, Zeroizing::new("samplecredential9".into()))?;
    vault.set_catalog(graph)?;
    vault.seal(pass)?.backup(&path)?;
    Ok(())
}

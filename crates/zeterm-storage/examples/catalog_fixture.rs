//! Build an isolated, synthetic encrypted fixture for the real GTK host list.
//! Usage: cargo run -p zeterm-storage --example catalog_fixture -- <new-file>
use std::{num::NonZeroU16, path::PathBuf};

use uuid::Uuid;
use zeterm_core::entities::catalog::{Catalog, Host, Settings};
use zeterm_storage::vault::Vault;

fn main() -> anyhow::Result<()> {
    let destination = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .ok_or_else(|| anyhow::anyhow!("missing destination"))?,
    );
    let mut catalog = Catalog::default();
    for n in 1..=10_000 {
        catalog.save_host(
            Uuid::from_u128(n),
            Host {
                name: format!("节点 {n:05}"),
                address: format!("n{n:05}.invalid"),
                settings: Settings {
                    port: NonZeroU16::new(2200 + (n % 100) as u16),
                    identity: None,
                },
                tags: vec![format!("区域{:03}", n % 100), format!("env_{n:05}")],
                group: None,
                favorite: n % 10 == 0,
                private_note: "synthetic private note".into(),
            },
        )?;
    }
    let mut vault = Vault::default();
    vault.set_catalog(catalog)?;
    vault
        .seal("syntheticvault42".to_owned().into())?
        .backup(&destination)?;
    Ok(())
}

//! Synthetic public keys only. Exercise the same Handler entry point used
//! by russh, isolated from the user's OpenSSH files and network.
use std::{fs, path::Path, sync::Arc};

use russh::{client::Handler, keys::PublicKey};
use zeterm_ssh::{HostKeyVerification, SshHandler, create_data_channel};

const HOST: &str = "fixture.invalid";
const FIRST: &str =
    "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIAEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEB";
const NEXT: &str =
    "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIAICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgIC";

fn handler(path: &Path) -> SshHandler {
    SshHandler::new(
        create_data_channel().0,
        HostKeyVerification::KnownHostsFile(path.into()),
        HOST.into(),
        2202,
        false,
    )
}

async fn accepted(handler: &mut SshHandler, key: &str) -> bool {
    handler
        .check_server_key(&PublicKey::from_openssh(key).unwrap().into())
        .await
        .unwrap()
}

#[tokio::test]
async fn unknown_requires_response_and_one_time_trust_does_not_persist() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("known_hosts");
    assert!(!accepted(&mut handler(&file), FIRST).await);
    for response in [None, Some(false), Some(true)] {
        let mut client = handler(&file).with_host_key_confirm_callback(Arc::new(
            move |host, port, alg, fingerprint, tx| {
                assert_eq!((host, port, alg), (HOST, 2202, "ssh-ed25519"));
                assert!(fingerprint.starts_with("SHA256:"));
                tx.send(response).unwrap();
            },
        ));
        assert_eq!(accepted(&mut client, FIRST).await, response.is_some());
        if response != Some(true) {
            assert!(!file.exists());
        }
    }
    let mut client = handler(&file)
        .with_host_key_confirm_callback(Arc::new(|_, _, _, _, _| panic!("unexpected prompt")));
    assert!(accepted(&mut client, FIRST).await);
    assert!(!accepted(&mut client, NEXT).await);
}

#[tokio::test]
async fn revoked_key_overrides_other_matches_and_hashed_host_is_not_unknown() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("known_hosts");
    let hash = "|1|AAECAwQFBgcICQoLDA0ODxAREhM=|EHespwbHJ1K8Qi8noYT6UvACF6k=";
    fs::write(&file, format!("{hash}\t{FIRST} comment\n")).unwrap();
    let mut client = handler(&file)
        .with_host_key_confirm_callback(Arc::new(|_, _, _, _, _| panic!("unexpected prompt")));
    assert!(accepted(&mut client, FIRST).await);
    assert!(!accepted(&mut client, NEXT).await);
    fs::write(
        &file,
        format!("{hash} {FIRST}\n@revoked [{HOST}]:2202 {FIRST}\n"),
    )
    .unwrap();
    assert!(!accepted(&mut client, FIRST).await);
    fs::write(&file, "bad record").unwrap();
    assert!(!accepted(&mut client, FIRST).await);
}

#[tokio::test]
async fn trust_is_rechecked_after_confirmation_and_unrelated_lines_survive() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("known_hosts");
    let prefix = format!("# preserved\nother.invalid {NEXT} alias");
    fs::write(&path, &prefix).unwrap();
    let mut client = handler(&path)
        .with_host_key_confirm_callback(Arc::new(|_, _, _, _, tx| tx.send(Some(true)).unwrap()));
    assert!(accepted(&mut client, FIRST).await);
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        format!("{prefix}\n[{HOST}]:2202 {FIRST}\n")
    );
    for remember in [true, false] {
        fs::write(&path, &prefix).unwrap();
        let changed = path.clone();
        let mut client =
            handler(&path).with_host_key_confirm_callback(Arc::new(move |_, _, _, _, tx| {
                fs::write(&changed, format!("[{HOST}]:2202 {NEXT}\n")).unwrap();
                tx.send(Some(remember)).unwrap();
            }));
        assert!(!accepted(&mut client, FIRST).await);
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            format!("[{HOST}]:2202 {NEXT}\n")
        );
    }
}

#[tokio::test(start_paused = true)]
async fn unanswered_prompt_expires_without_pinning() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("known_hosts");
    let (pending, mut receiver) = tokio::sync::mpsc::unbounded_channel();
    let mut client = handler(&path)
        .with_host_key_confirm_callback(Arc::new(move |_, _, _, _, tx| pending.send(tx).unwrap()));
    assert!(!accepted(&mut client, FIRST).await);
    assert!(receiver.try_recv().unwrap().send(Some(true)).is_err());
    assert!(!path.exists());
}

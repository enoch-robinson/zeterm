//! Exercise the native keyring adapter in a child with no route to a real
//! session bus. A fallback to keyring's mock backend would report success.
#![cfg(target_os = "linux")]

use std::process::Command;

use age::secrecy::ExposeSecret;
use zeterm_storage::secret::{KeyringSecretStore, SaveOutcome, SecretStore};

#[test]
fn unavailable_secret_service_preserves_only_one_time_access() {
    if std::env::var("DBUS_SESSION_BUS_ADDRESS").as_deref() == Ok("unix:path=/dev/null") {
        return isolated_keyring_check();
    }
    let dir = tempfile::tempdir().unwrap();
    let result = Command::new(std::env::current_exe().unwrap())
        .env_clear()
        .current_dir(dir.path())
        .env("HOME", dir.path())
        .env("XDG_RUNTIME_DIR", dir.path())
        .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/dev/null")
        .args([
            "--exact",
            "unavailable_secret_service_preserves_only_one_time_access",
            "--nocapture",
        ])
        .output()
        .unwrap();
    assert!(result.status.success());
    assert!(String::from_utf8_lossy(&result.stdout).contains("1 passed"));
    for stream in [result.stdout, result.stderr] {
        assert!(!String::from_utf8_lossy(&stream).contains("fixture-only"));
    }
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}

fn isolated_keyring_check() {
    let store = KeyringSecretStore::with_service("fixture-only-service");
    let id = uuid::Uuid::new_v4();
    let secret = "fixture-only-password";
    let SaveOutcome::Unconfirmed(once) = store.save_credential(id, secret.to_owned().into()) else {
        panic!("unavailable backend reported persistence");
    };
    assert!(once.expose_secret() == secret);
    let error = store.get_password("fixture-only-key").unwrap_err();
    assert!(!format!("{error:?}").contains("fixture-only"));
}

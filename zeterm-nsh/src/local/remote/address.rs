//! A destination, never a shell command. No URL passwords or SSH options.
use super::Target;
use std::{net::Ipv6Addr, num::NonZeroU16};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AddressError {
    User,
    Host,
    Port,
}

impl Target {
    pub fn quick(input: &str) -> Result<Self, AddressError> {
        use AddressError::*;
        let input = input.trim();
        let address = input.strip_prefix("ssh://").unwrap_or(input);
        let (user, remote) = address.split_once('@').ok_or(User)?;
        if user.is_empty()
            || user.len() > 255
            || user.starts_with('-')
            || user
                .chars()
                .any(|c| c.is_control() || c.is_whitespace() || ":/?#%".contains(c))
        {
            return Err(User);
        }
        let (host, port) = if let Some(literal) = remote.strip_prefix('[') {
            let (ip, suffix) = literal.split_once(']').ok_or(Host)?;
            ip.parse::<Ipv6Addr>().map_err(|_| Host)?;
            (
                ip,
                if suffix.is_empty() {
                    None
                } else {
                    Some(suffix.strip_prefix(':').ok_or(Port)?)
                },
            )
        } else if remote.parse::<Ipv6Addr>().is_ok() {
            (remote, None)
        } else {
            let (name, port) = remote
                .split_once(':')
                .map_or((remote, None), |(h, p)| (h, Some(p)));
            if name.len() > 254
                || name
                    .strip_suffix('.')
                    .unwrap_or(name)
                    .split('.')
                    .any(|label| {
                        label.is_empty()
                            || label.len() > 63
                            || label.starts_with('-')
                            || label.ends_with('-')
                            || !label
                                .chars()
                                .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_'))
                    })
            {
                return Err(Host);
            }
            (name, port)
        };
        let port = match port {
            None => 22,
            Some(s) if s.bytes().all(|b| b.is_ascii_digit()) => {
                s.parse::<NonZeroU16>().map_err(|_| Port)?.get()
            },
            Some(_) => return Err(Port),
        };
        Ok(Self {
            saved: None,
            username: user.into(),
            host: host.into(),
            name: host.into(),
            port,
            identity: String::new(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quick_addresses_are_not_commands_or_credential_urls() {
        for (input, host, port) in [
            ("  dev@build.local  ", "build.local", 22),
            ("ssh://dev@[::1]:2222", "::1", 2222),
            ("dev@2001:db8::2", "2001:db8::2", 22),
            ("dev@127.0.0.1:65535", "127.0.0.1", 65535),
        ] {
            let t = Target::quick(input).unwrap();
            assert_eq!(
                (t.username.as_str(), t.host.as_str(), t.port),
                ("dev", host, port)
            );
            assert!(t.saved.is_none());
        }
        for input in [
            "host",
            "@host",
            "dev@",
            "dev@a:0",
            "dev@a:65536",
            "dev@a:",
            "dev@a:+22",
            "dev@a:22/path",
            "dev@a,b",
            "dev@a@b",
            "dev:pass@host",
            "dev@[::1]x",
            "dev@*.local",
            "ssh dev@host",
            "dev@host\nother",
            "dev@host -p 22",
        ] {
            assert!(Target::quick(input).is_err(), "{input}");
        }
    }
}

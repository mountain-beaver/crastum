//! Whether a destination may be used without a key. One rule for every request that carries
//! the learner's text: a profile whose key was cleared, or lost on a restart, must not go on
//! sending it to somebody else's computer.

use core::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use super::{Destination, Endpoint, ProviderKind, parse_endpoint};

fn private_v4(ip: Ipv4Addr) -> bool {
    ip.is_loopback() || ip.is_private() || ip.is_link_local()
}

fn private_v6(ip: Ipv6Addr) -> bool {
    match ip.to_ipv4_mapped() {
        Some(v4) => private_v4(v4),
        None => ip.is_loopback() || ip.is_unique_local() || ip.is_unicast_link_local(),
    }
}

impl Endpoint {
    /// Whether the host is the loopback interface.
    pub fn is_loopback(&self) -> bool {
        // Only a parsed IP address counts: a name like `127.evil.example.com` is remote.
        // `core::net` parses addresses only; no I/O in the pure part.
        self.host == "localhost" || self.host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
    }

    /// Whether the host is this computer or one of the learner's own network: loopback, a
    /// private or link-local address, or a `.local` name. As with [`Endpoint::is_loopback`]
    /// only a whole address counts: `10.evil.example` is remote.
    pub fn is_private(&self) -> bool {
        if self.is_loopback() {
            return true;
        }
        match self.host.parse::<IpAddr>() {
            Ok(IpAddr::V4(ip)) => private_v4(ip),
            Ok(IpAddr::V6(ip)) => private_v6(ip),
            Err(_) => {
                let name = self.host.strip_suffix('.').unwrap_or(&self.host);
                name.strip_suffix(".local").is_some_and(|n| !n.is_empty())
            }
        }
    }
}

impl Destination {
    /// Whether nothing of the learner may be sent there without a key: Anthropic always, an
    /// OpenAI-compatible server unless it is the learner's own. Programs sign in by
    /// themselves, and Ollama runs on this computer.
    pub fn needs_key(&self) -> bool {
        match self.provider {
            ProviderKind::Anthropic => true,
            // An address that cannot be read is nobody's own.
            ProviderKind::OpenAiCompatible => {
                !parse_endpoint(&self.endpoint).is_ok_and(|e| e.is_private())
            }
            ProviderKind::ClaudeCli
            | ProviderKind::GeminiCli
            | ProviderKind::CodexCli
            | ProviderKind::OpenCodeCli
            | ProviderKind::Ollama
            | ProviderKind::CustomCli => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn needs(provider: ProviderKind, endpoint: &str) -> bool {
        Destination {
            provider,
            endpoint: endpoint.into(),
            model: "m".into(),
            args: Vec::new(),
            effort: None,
        }
        .needs_key()
    }

    #[test]
    fn only_the_learners_own_computers_need_no_key() {
        for own in [
            "http://localhost:1234/v1",
            "http://127.0.0.1:8080/v1",
            "http://127.255.255.255/v1",
            "http://[::1]:8080/v1",
            "https://10.0.0.0/v1",
            "https://10.255.255.255/v1",
            "https://172.16.0.1/v1",
            "https://172.31.255.255/v1",
            "https://192.168.1.20:8443/v1",
            "https://169.254.10.1/v1",
            "https://[fc00::1]/v1",
            "https://[fdff:ffff::1]/v1",
            "https://[fe80::1]/v1",
            "https://[febf::1]/v1",
            "https://[::ffff:192.168.1.20]/v1",
            "https://studio.local/v1",
            "https://STUDIO.Local./v1",
        ] {
            assert!(!needs(ProviderKind::OpenAiCompatible, own), "{own}");
        }
        for remote in [
            "https://api.openai.com/v1",
            "https://9.255.255.255/v1",
            "https://11.0.0.0/v1",
            "https://172.15.255.255/v1",
            "https://172.32.0.0/v1",
            "https://192.167.255.255/v1",
            "https://192.169.0.0/v1",
            "https://169.253.0.1/v1",
            "https://0.0.0.0/v1",
            "https://[::]/v1",
            "https://[fbff::1]/v1",
            "https://[fe00::1]/v1",
            "https://[fec0::1]/v1",
            "https://[2001:db8::1]/v1",
            "https://[::ffff:8.8.8.8]/v1",
            // Names and numbers that only look like an own address.
            "https://10.evil.example/v1",
            "https://192.168.1.20.evil.example/v1",
            "https://127.1/v1",
            "https://studio.local.evil.example/v1",
            "https://evil-local/v1",
            "https://evillocal/v1",
            "https://.local/v1",
            "https://local/v1",
            "https://localhost.evil.example/v1",
            // Not an address at all.
            "https://192.168.1.20@evil.example/v1",
            "https:// 192.168.1.20/v1",
            "",
        ] {
            assert!(needs(ProviderKind::OpenAiCompatible, remote), "{remote}");
        }
        assert!(needs(ProviderKind::Anthropic, "http://127.0.0.1:8080"));
        assert!(!needs(ProviderKind::Ollama, "http://127.0.0.1:11434"));
        assert!(!needs(ProviderKind::CustomCli, "/usr/bin/tool"));
    }
}

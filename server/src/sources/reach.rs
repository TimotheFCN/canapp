//! How far a source may lead the server. The administrator may use any address.
//! What others add only reaches the internet: otherwise anyone with an account
//! could make the server open what is in its own network.

use anyhow::Result;
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use reqwest::redirect::Policy;
use reqwest::{ClientBuilder, Url};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::Arc;

const REDIRECTIONS: usize = 10;

fn is_public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    !(ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_documentation()
        || a == 0
        // Between a provider and its customers, and in some private networks.
        || (a == 100 && (64..128).contains(&b))
        || (a == 192 && b == 0 && c == 0)
        || (a == 198 && (18..20).contains(&b))
        // Multicast, reserved and broadcast.
        || a >= 224)
}

fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => is_public_v4(ip),
        IpAddr::V6(ip) => ip.to_ipv4_mapped().map_or_else(|| is_public_v6(ip), is_public_v4),
    }
}

/// Only what is given out on the internet, without the ways to write an IPv4
/// address in it.
fn is_public_v6(ip: Ipv6Addr) -> bool {
    let [a, b, ..] = ip.segments();
    (a & 0xe000) == 0x2000 && a != 0x2002 && !(a == 0x2001 && (b == 0 || b == 0xdb8))
}

/// Whether an address may be on the internet. A name only tells once it is
/// looked up, which is for `builder`.
pub fn may_be_public(url: &Url) -> bool {
    // Numbers in any notation were already read as an address.
    let host = url.host_str().map(|host| host.trim_matches(['[', ']']));
    host.is_some_and(|host| host.parse().map_or(true, is_public))
}

struct PublicOnly;

impl Resolve for PublicOnly {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let found = tokio::net::lookup_host((name.as_str(), 0)).await?;
            let public: Vec<SocketAddr> = found.filter(|a| is_public(a.ip())).collect();
            if public.is_empty() {
                return Err("not an address of the internet".into());
            }
            Ok(Box::new(public.into_iter()) as Addrs)
        })
    }
}

/// `public`: only reaches the internet.
pub fn builder(public: bool) -> ClientBuilder {
    let builder = reqwest::Client::builder();
    if !public {
        return builder;
    }
    let follow = Policy::custom(|attempt| {
        if attempt.previous().len() > REDIRECTIONS {
            attempt.error("too many redirections")
        } else if may_be_public(attempt.url()) {
            attempt.follow()
        } else {
            attempt.error("not an address of the internet")
        }
    });
    // Through a proxy, names would not be looked up here.
    builder.dns_resolver(Arc::new(PublicOnly)).redirect(follow).no_proxy()
}

/// The same client twice, for sources of both kinds.
#[derive(Clone)]
pub struct Clients {
    any: reqwest::Client,
    public: reqwest::Client,
}

impl Clients {
    pub fn new(configure: impl Fn(ClientBuilder) -> ClientBuilder) -> Result<Clients> {
        Ok(Clients { any: configure(builder(false)).build()?, public: configure(builder(true)).build()? })
    }

    pub fn of(&self, public: bool) -> &reqwest::Client {
        if public { &self.public } else { &self.any }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_internet_is_public() {
        for inside in [
            "http://127.0.0.1",
            "http://2130706433",
            "http://192.168.1.1:8080",
            "http://10.0.0.1",
            "http://169.254.169.254",
            "http://100.100.0.1",
            "http://0.0.0.0",
            "http://[::1]",
            "http://[::ffff:192.168.1.1]",
            "http://[fd00::1]",
            "http://[fe80::1]",
            "http://[64:ff9b::7f00:1]",
            "http://[2002:7f00:1::]",
        ] {
            assert!(!may_be_public(&inside.parse().unwrap()), "{inside}");
        }
        for outside in ["http://93.184.215.14", "http://[2606:4700::1111]", "http://tv.example:8080"] {
            assert!(may_be_public(&outside.parse().unwrap()), "{outside}");
        }
    }

    #[tokio::test]
    async fn a_name_does_not_lead_inside() {
        let refused = builder(true).build().unwrap().get("http://localhost:1/").send().await.unwrap_err();
        assert!(format!("{:?}", refused).contains("not an address of the internet"), "{refused:?}");
    }
}

//! The proxy set in Windows, as browsers read it. A program of the player's may switch it on and off at any time, so it is asked for anew
//! each time. That of macOS is asked for in the same way. In Linux only the variables of the environment are heeded, which is done where the
//! internet is asked.

#[cfg(windows)]
use crate::registry::{self, Root};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Proxy {
    pub host: String,
    pub port: u16,
    /// Addresses that are gone to without it; `*` stands for any letters at the beginning or at the end.
    pub except: Vec<String>,
}

/// The one for `https`. None is no proxy, or one the launcher cannot use: SOCKS, or one that is chosen by a script.
#[cfg(windows)]
pub fn set() -> Option<Proxy> {
    let key = r"Software\Microsoft\Windows\CurrentVersion\Internet Settings";
    if registry::number(Root::User, key, "ProxyEnable") != Some(1) {
        return None;
    }
    let except = registry::text(Root::User, key, "ProxyOverride").unwrap_or_default();
    read(&registry::text(Root::User, key, "ProxyServer")?, &except)
}

#[cfg(target_os = "macos")]
pub fn set() -> Option<Proxy> {
    let mut scutil = std::process::Command::new("/usr/sbin/scutil");
    let done = scutil.arg("--proxy").output().ok()?;
    of_mac(&String::from_utf8_lossy(&done.stdout))
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn set() -> Option<Proxy> {
    None
}

/// `HTTPSEnable : 1` and the like, a line to each; the exceptions are a list with a number before each.
#[cfg(any(target_os = "macos", test))]
fn of_mac(text: &str) -> Option<Proxy> {
    let lines = || {
        text.lines()
            .filter_map(|line| line.trim().split_once(" : "))
    };
    let value = |name: &str| lines().find(|(it, _)| *it == name).map(|(_, it)| it);
    if value("HTTPSEnable") != Some("1") {
        return None;
    }
    let except = lines().filter(|(name, _)| name.parse::<u32>().is_ok());
    Some(Proxy {
        host: value("HTTPSProxy")?.to_owned(),
        port: value("HTTPSPort")
            .and_then(|port| port.parse().ok())
            .unwrap_or(80),
        except: except.map(|(_, address)| address.to_owned()).collect(),
    })
}

/// `host:port` for everything, or `http=host:port;https=host:port`, where what is not named has none.
#[cfg(any(windows, test))]
fn read(server: &str, except: &str) -> Option<Proxy> {
    let parts = |text: &str| -> Vec<String> {
        let all = text.split(|c: char| c == ';' || c.is_whitespace());
        all.filter(|it| !it.is_empty()).map(str::to_owned).collect()
    };
    let servers = parts(server);
    let address = servers.iter().find_map(|it| match it.split_once('=') {
        Some((name, address)) => name.eq_ignore_ascii_case("https").then_some(address),
        None => Some(it.as_str()),
    })?;
    let address = match address.split_once("://") {
        Some((name, _)) if name.to_ascii_lowercase().starts_with("socks") => return None,
        Some((_, address)) => address,
        None => address,
    };
    let address = address.trim_end_matches('/');
    let (host, port) = match address.rsplit_once(':') {
        // the colons of `[::1]` are its own
        Some((host, port)) if !port.ends_with(']') => (host, port.parse().ok()?),
        _ => (address, 80),
    };
    if host.is_empty() {
        return None;
    }
    let mut except = parts(except);
    // names without a dot, which no one asks for here
    except.retain(|it| !it.eq_ignore_ascii_case("<local>"));
    Some(Proxy {
        host: host.to_owned(),
        port,
        except,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_the_ways_a_proxy_is_written_are_read() {
        for (server, host, port) in [
            ("127.0.0.1:10809", "127.0.0.1", 10809),
            ("http://127.0.0.1:8080/", "127.0.0.1", 8080),
            ("proxy.example", "proxy.example", 80),
            ("[::1]:8080", "[::1]", 8080),
            ("[::1]", "[::1]", 80),
            ("http=a:1;https=b:2;socks=c:3", "b", 2),
            ("HTTPS=b:2", "b", 2),
            ("http=a:1 https=http://b:2", "b", 2),
        ] {
            let proxy = read(server, "").expect(server);
            assert_eq!((proxy.host.as_str(), proxy.port), (host, port), "{server}");
        }
    }

    #[test]
    fn where_there_is_none_for_https_the_way_is_straight() {
        for server in [
            "",
            ";",
            "socks=127.0.0.1:1080",
            "http=127.0.0.1:8080",
            "socks5://127.0.0.1:1080",
            "https=socks://127.0.0.1:1080",
            ":8080",
            "127.0.0.1:many",
        ] {
            assert_eq!(read(server, ""), None, "{server}");
        }
    }

    #[test]
    fn that_of_macos_is_read() {
        let text = "<dictionary> {\n  ExceptionsList : <array> {\n    0 : *.local\n    1 : 169.254/16\n  }\n  \
                    HTTPEnable : 0\n  HTTPSEnable : 1\n  HTTPSPort : 8080\n  HTTPSProxy : 10.0.0.1\n}\n";
        let proxy = of_mac(text).unwrap();
        assert_eq!((proxy.host.as_str(), proxy.port), ("10.0.0.1", 8080));
        assert_eq!(proxy.except, ["*.local", "169.254/16"]);
        assert_eq!(
            of_mac(&text.replace("HTTPSEnable : 1", "HTTPSEnable : 0")),
            None
        );
        assert_eq!(of_mac("<dictionary> {\n}\n"), None);
    }

    #[test]
    fn exceptions_are_kept() {
        let proxy = read("a:1", "localhost;192.168.*; *.example;<local>").unwrap();
        assert_eq!(proxy.except, ["localhost", "192.168.*", "*.example"]);
    }
}

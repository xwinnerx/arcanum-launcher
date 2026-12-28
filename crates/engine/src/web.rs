//! Brings lists and files of versions from the internet, and sends feedback. Of the player or of the computer nothing is sent but the
//! feedback the player has told it to send: for the rest the launcher only asks for files.

use std::fs::{self, File};
use std::io::{self, Read, Seek as _, SeekFrom, Write as _};
use std::path::Path;
use std::sync::atomic::Ordering;
use std::time::{Duration, SystemTime};

use launcher_core::build::Version;
use launcher_core::card::NotAsked;
use launcher_core::release::Piece;
use launcher_core::report::Answer;
use launcher_core::signed::{self, Key};
use launcher_platform::{HERE, proxy};
use sha2::{Digest as _, Sha256};
use ureq::http::{StatusCode, header};
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
use ureq::{Agent, Proxy, ProxyProtocol};

use crate::install::{Failed, Way, hex, pour};
use crate::patience::shortly;

/// Where versions are on the internet, and whose word is taken for them.
#[derive(Clone, Debug, Default)]
pub struct Online {
    /// Those of the launcher itself.
    pub own: Option<String>,
    /// Those of the games, in their order.
    pub games: Vec<Option<String>>,
    pub keys: Vec<Key>,
}

pub(crate) struct Web {
    agent: Agent,
    keys: Vec<Key>,
}

pub(crate) const LIST: &str = HERE.list();
/// A list is a few lines to a version.
const LONGEST_LIST: u64 = 1024 * 1024;
/// Silence for so long is a lost connection. Until then a player who stops it waits.
const SILENCE: Duration = Duration::from_secs(if cfg!(test) { 3 } else { 10 });
/// So long the one that takes feedback may think.
const ANSWER: Duration = Duration::from_secs(60);
/// So many times in a row nothing comes before the launcher gives up.
const TRIES: u32 = 4;

impl Web {
    pub(crate) fn new(keys: Vec<Key>, launcher: Version) -> Web {
        // the protection of the connection is that of the system, with the certificates it trusts
        let tls = TlsConfig::builder()
            .provider(TlsProvider::NativeTls)
            .root_certs(RootCerts::PlatformVerifier)
            .build();
        let agent = Agent::config_builder()
            .tls_config(tls)
            .http_status_as_error(false)
            .user_agent(format!("winner-remake/{launcher}"))
            .timeout_resolve(Some(Duration::from_secs(10)))
            .timeout_connect(Some(Duration::from_secs(15)))
            // a file may take as long as it needs, but something has to come
            .timeout_per_read(Some(SILENCE))
            .timeout_per_write(Some(SILENCE))
            .build()
            .new_agent();
        Web { agent, keys }
    }

    /// The signed text of the list of `of`; none when there is no such list at that address.
    pub(crate) fn list(&self, of: &str, address: &str) -> Result<Option<String>, NotAsked> {
        let address = format!("{address}{LIST}");
        let mut tried = self.text(&address);
        if tried.is_err() {
            std::thread::sleep(Duration::from_secs(1));
            tried = self.text(&address);
        }
        let text = tried.map_err(|e| {
            log::warn!("{address}: {e}");
            NotAsked::NoConnection
        })?;
        let Some(text) = text else {
            log::info!("{address}: nothing there");
            return Ok(None);
        };
        match signed::read(&text, &HERE.list_of(of), &self.keys) {
            Ok(_) => Ok(Some(text)),
            Err(e) => {
                log::error!("{address}: {e}");
                Err(NotAsked::Refused)
            }
        }
    }

    /// The list that was brought before, if its signature is still right.
    pub(crate) fn kept<'a>(&self, of: &str, text: &'a str) -> Result<&'a str, String> {
        signed::read(text, &HERE.list_of(of), &self.keys)
    }

    pub(crate) fn has_keys(&self) -> bool {
        !self.keys.is_empty()
    }

    fn text(&self, address: &str) -> Result<Option<String>, String> {
        let mut answer = self.ask(address, 0)?;
        match answer.status() {
            StatusCode::OK => {}
            StatusCode::NOT_FOUND | StatusCode::GONE => return Ok(None),
            status => return Err(status.to_string()),
        }
        let mut text = vec![];
        let mut body = answer.body_mut().as_reader().take(LONGEST_LIST + 1);
        body.read_to_end(&mut text).map_err(|e| e.to_string())?;
        // what is no text, or too long for a list, is no list: the signature will say so
        text.truncate(LONGEST_LIST as usize);
        Ok(Some(String::from_utf8_lossy(&text).into_owned()))
    }

    fn ask(&self, address: &str, from: u64) -> Result<ureq::http::Response<ureq::Body>, String> {
        // the other addresses are on this computer, for a trial
        let is_safe = address.starts_with("https://");
        let request = self.agent.get(address).config().https_only(is_safe);
        let mut request = request.proxy(is_safe.then(proxy_now).flatten()).build();
        if from > 0 {
            request = request.header(header::RANGE, format!("bytes={from}-"));
        }
        request.call().map_err(|e| e.to_string())
    }

    /// Sends feedback: these fields and nothing else. An error is a lost connection, or a server that cannot take it now.
    pub(crate) fn send(
        &self,
        address: &str,
        fields: &[(String, String)],
    ) -> Result<Answer, String> {
        let is_safe = address.starts_with("https://");
        let request = self.agent.post(address).config().https_only(is_safe);
        // the one that takes it writes everything down before it answers
        let request = request.timeout_per_read(Some(ANSWER));
        let request = request.proxy(is_safe.then(proxy_now).flatten()).build();
        let form = fields.iter().map(|(name, value)| (name, value));
        let mut answer = request.send_form(form).map_err(|e| e.to_string())?;
        let status = answer.status();
        if status.is_server_error() || status == StatusCode::TOO_MANY_REQUESTS {
            return Err(status.to_string());
        }
        let mut text = vec![];
        // a page that says what is wrong there may be long, and is of no use
        let mut body = answer.body_mut().as_reader().take(1024);
        body.read_to_end(&mut text).map_err(|e| e.to_string())?;
        let text = String::from_utf8_lossy(&text);
        let said = match status.is_success() {
            true => Answer::read(&text),
            false => Answer::Strange,
        };
        if matches!(said, Answer::Unclear | Answer::Strange) {
            log::warn!(
                "feedback: {status}, {:?}",
                text.chars().take(200).collect::<String>()
            );
        }
        Ok(said)
    }

    /// Brings the file of a version to `part` and compares it with the list. What is in `part` from before is not asked for again, and what
    /// has come stays there when the connection is lost or the player stops it.
    pub(crate) fn bring(
        &self,
        address: &str,
        piece: &Piece,
        part: &Path,
        way: &mut Way<'_>,
    ) -> Result<(), Failed> {
        fs::create_dir_all(part.parent().unwrap_or(part))?;
        let open = || {
            let mut how = File::options();
            how.read(true).write(true).create(true).truncate(false);
            how.open(part)
        };
        let mut file = shortly(open)?;
        let (mut sum, mut have) = (Sha256::new(), file.metadata()?.len());
        let was_whole = have == piece.size;
        if have > piece.size {
            file.set_len(0)?;
            have = 0;
        } else if have < piece.size {
            have = sure_end(&mut file, have)?;
            file.set_len(have)?;
            file.rewind()?;
        }
        // it is asked for again: see `forget_old`
        if let Err(e) = file.set_modified(SystemTime::now()) {
            log::warn!("{}: {e}", part.display());
        }
        pour(&mut file, &mut io::sink(), way, |bytes| sum.update(bytes))?;

        let (mut tries, mut most) = (0, have);
        while have < piece.size {
            // to ask may take long, and it cannot be stopped
            way.on(0)?;
            let lost = match self.piece(address, have) {
                Err(Lost::Withdrawn) => {
                    drop(file);
                    forget(part);
                    return Err(Failed::Withdrawn);
                }
                Err(Lost::Connection(why)) => why,
                Ok((from, mut body)) => {
                    if from == 0 && have > 0 {
                        // the server gives only the whole of it
                        file.set_len(0)?;
                        file.rewind()?;
                        way.back(have);
                        (sum, have) = (Sha256::new(), 0);
                    }
                    let mut bytes = vec![0; 128 * 1024];
                    loop {
                        // more than the list says is not taken
                        let room = (piece.size - have).min(bytes.len() as u64) as usize;
                        if room == 0 {
                            break String::new();
                        }
                        let read = match body.read(&mut bytes[..room]) {
                            Ok(0) => break "it ended too early".to_owned(),
                            Ok(read) => read,
                            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                            Err(e) => break e.to_string(),
                        };
                        file.write_all(&bytes[..read])?;
                        sum.update(&bytes[..read]);
                        have += read as u64;
                        way.on(read as u64)?;
                    }
                }
            };
            if have >= piece.size {
                break;
            }
            log::warn!("{address}: {have} of {} bytes: {lost}", piece.size);
            // a server that begins anew each time does not get further
            tries = if have > most { 0 } else { tries + 1 };
            most = most.max(have);
            if tries >= TRIES {
                return Err(Failed::Lost(lost));
            }
            wait(tries, way)?;
        }
        file.sync_all()?;
        drop(file);
        let sum = hex(&sum.finalize());
        if !sum.eq_ignore_ascii_case(&piece.sha256) {
            // it was all written, and the power went before the last of it was on the disk
            if was_whole {
                let mut file = shortly(open)?;
                let sure = sure_end(&mut file, have)?;
                if sure < have {
                    file.set_len(sure)?;
                    drop(file);
                    way.back(have);
                    return self.bring(address, piece, part, way);
                }
            }
            // of what is wrong nothing can be used
            forget(part);
            return Err(Failed::Damaged(format!("SHA-256 is {sum}")));
        }
        Ok(())
    }

    /// The file from that byte on, or from its beginning if the server does not give parts.
    pub(crate) fn piece(&self, address: &str, from: u64) -> Result<(u64, impl Read + use<>), Lost> {
        let answer = self.ask(address, from).map_err(Lost::Connection)?;
        let begins = match answer.status() {
            StatusCode::OK => 0,
            StatusCode::PARTIAL_CONTENT => {
                let range = answer.headers().get(header::CONTENT_RANGE);
                let range = range.and_then(|it| it.to_str().ok()).unwrap_or_default();
                if !range.starts_with(&format!("bytes {from}-")) {
                    return Err(Lost::Connection(format!(
                        "not the part asked for: {range:?}"
                    )));
                }
                from
            }
            StatusCode::NOT_FOUND | StatusCode::GONE => return Err(Lost::Withdrawn),
            status => return Err(Lost::Connection(status.to_string())),
        };
        Ok((begins, answer.into_body().into_reader()))
    }
}

/// Where a file that was being written ends for sure. After a power cut it may be as long as it was and have only zeros at its end.
fn sure_end(file: &mut File, long: u64) -> io::Result<u64> {
    let mut bytes = vec![0; 64 * 1024];
    let mut end = long;
    while end > 0 {
        let from = end.saturating_sub(bytes.len() as u64);
        let last = &mut bytes[..(end - from) as usize];
        file.seek(SeekFrom::Start(from))?;
        file.read_exact(last)?;
        if let Some(at) = last.iter().rposition(|byte| *byte != 0) {
            return Ok(from + at as u64 + 1);
        }
        end = from;
    }
    Ok(0)
}

pub(crate) enum Lost {
    Connection(String),
    Withdrawn,
}

/// The proxy to go through at this moment: that of the environment, else that set in Windows or macOS.
fn proxy_now() -> Option<Proxy> {
    of_environment(|name| std::env::var(name).ok()).or_else(|| through(&proxy::set()?))
}

/// The first proxy named in the environment that can be used. A SOCKS one cannot, and is passed by: the programs that name it name one for
/// `https` beside it, as a rule.
pub(crate) fn of_environment(of: impl Fn(&str) -> Option<String>) -> Option<Proxy> {
    let named = |name: &str| of(name).or_else(|| of(&name.to_ascii_lowercase()));
    let can_be_used =
        |proxy: &Proxy| matches!(proxy.protocol(), ProxyProtocol::Http | ProxyProtocol::Https);
    let proxy = (["ALL_PROXY", "HTTPS_PROXY", "HTTP_PROXY"].iter())
        .filter_map(|name| Proxy::new(&named(name)?).ok())
        .find(can_be_used)?;
    let except = named("NO_PROXY").unwrap_or_default();
    let mut with = Proxy::builder(proxy.protocol())
        .host(proxy.host())
        .port(proxy.port());
    if let Some(name) = proxy.username() {
        with = with.username(name);
    }
    if let Some(word) = proxy.password() {
        with = with.password(word);
    }
    (except.split(',').map(str::trim))
        .filter(|it| !it.is_empty())
        .fold(with, |with, it| with.no_proxy(it))
        .build()
        .inspect_err(|e| log::warn!("the proxy of the environment: {e}"))
        .ok()
}

pub(crate) fn through(set: &proxy::Proxy) -> Option<Proxy> {
    let proxy = Proxy::builder(ProxyProtocol::Http).host(&set.host);
    let except = set.except.iter();
    (except.fold(proxy.port(set.port), |proxy, it| proxy.no_proxy(it)))
        .build()
        .inspect_err(|e| log::warn!("the proxy {}: {e}", set.host))
        .ok()
}

/// A little longer each time; the player can stop it meanwhile.
fn wait(tries: u32, way: &Way<'_>) -> Result<(), Failed> {
    // the tests have no patience
    const TURN: Duration = Duration::from_millis(if cfg!(test) { 1 } else { 100 });
    for _ in 0..tries * 10 {
        if way.stop.load(Ordering::Relaxed) {
            return Err(Failed::Stopped);
        }
        std::thread::sleep(TURN);
    }
    Ok(())
}

pub(crate) fn forget(part: &Path) {
    match shortly(|| fs::remove_file(part)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => log::warn!("{}: {e}", part.display()),
        _ => {}
    }
}

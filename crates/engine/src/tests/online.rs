//! Versions from the internet: a server on this computer that breaks off, begins anew, lies and goes away.

use std::collections::HashMap;
use std::net::{TcpListener, TcpStream};

use launcher_core::card::NotAsked;
use launcher_core::signed;

use super::*;

const SECRET: [u8; 32] = [7; 32];

/// What the server does and has seen.
struct Site {
    files: HashMap<String, Vec<u8>>,
    /// After so many bytes of a file it hangs up.
    cut: usize,
    /// Then it does not hang up, but says nothing more.
    silent: bool,
    /// It can give a file from the middle on.
    parts: bool,
    /// It answers this instead of a file.
    fault: Option<&'static str>,
    /// What was asked for, and from which byte on.
    asked: Vec<(String, usize)>,
}

#[derive(Clone)]
struct Server {
    site: Arc<Mutex<Site>>,
    address: String,
    off: Arc<AtomicBool>,
}

impl Server {
    fn new() -> Server {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}/", listener.local_addr().unwrap());
        let site = Site {
            files: HashMap::new(),
            cut: usize::MAX,
            silent: false,
            parts: true,
            fault: None,
            asked: vec![],
        };
        let server = Server {
            site: Arc::new(Mutex::new(site)),
            address,
            off: Arc::default(),
        };
        let its = server.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                // to who asks it is as if there were no connection
                if !its.off.load(Ordering::Relaxed) {
                    let _ = its.answer(stream);
                }
            }
        });
        server
    }

    fn site(&self) -> impl std::ops::DerefMut<Target = Site> {
        self.site.lock().unwrap()
    }

    fn answer(&self, mut stream: TcpStream) -> io::Result<()> {
        let mut lines = io::BufReader::new(stream.try_clone()?).lines();
        let first = lines.next().transpose()?.unwrap_or_default();
        let name = first.split(' ').nth(1).unwrap_or_default()[1..].to_owned();
        let mut from = None;
        while let Some(line) = lines.next().transpose()?.filter(|line| !line.is_empty()) {
            let line = line.to_lowercase();
            // nothing of the computer is told
            assert!(!line.contains("cookie") && !line.contains("referer"));
            if let Some(range) = line.strip_prefix("range: bytes=") {
                from = range.trim_end_matches('-').parse::<usize>().ok();
            }
        }
        let mut site = self.site();
        site.asked.push((name.clone(), from.unwrap_or(0)));
        let head = |status: &str, long: usize, more: &str| {
            format!(
                "HTTP/1.1 {status}\r\nContent-Length: {long}\r\nConnection: close\r\n{more}\r\n"
            )
        };
        if let Some(fault) = site.fault {
            return stream.write_all(head(fault, 0, "").as_bytes());
        }
        let Some(file) = site.files.get(&name) else {
            return stream.write_all(head("404 Not Found", 0, "").as_bytes());
        };
        let (status, body, more) = match from.filter(|_| site.parts) {
            Some(from) => {
                let all = file.len();
                let range = format!("Content-Range: bytes {from}-{}/{all}\r\n", all - 1);
                ("206 Partial Content", &file[from..], range)
            }
            None => ("200 OK", &file[..], String::new()),
        };
        stream.write_all(head(status, body.len(), &more).as_bytes())?;
        stream.write_all(&body[..body.len().min(site.cut)])?;
        let silent = site.silent && site.cut < body.len();
        drop(site);
        if silent {
            // until who asked has gone away
            let _ = stream.read(&mut [0]);
        }
        Ok(())
    }

    /// Publishes a version with this file, in a signed list.
    fn publish(&self, of: &str, version: &str, file: &str, bytes: &[u8]) -> Release {
        let release = Release {
            version: version.parse().unwrap(),
            built: None,
            archive: file.to_owned(),
            size: bytes.len() as u64,
            sha256: sum(bytes),
            launcher: None,
            news: None,
        };
        let list = Releases {
            all: vec![release.clone()],
        };
        let text = signed::sign(&list.write().unwrap(), of, &SECRET);
        let mut site = self.site();
        site.files
            .insert(format!("{of}/versions.toml"), text.into_bytes());
        site.files.insert(format!("{of}/{file}"), bytes.to_vec());
        release
    }

    fn asked_for(&self, name: &str) -> Vec<usize> {
        let site = self.site();
        let of = site.asked.iter().filter(|(asked, _)| asked == name);
        of.map(|(_, from)| *from).collect()
    }
}

/// A stage that asks this server.
fn stage(name: &str, server: &Server) -> Stage {
    let of = |id: &str| Some(format!("{}{id}/", server.address));
    Stage::online(
        name,
        Online {
            own: of(OWN),
            games: vec![of("arcanum")],
            keys: vec![signed::public(&SECRET)],
        },
    )
}

/// An archive too long to come in one piece.
fn archive(version: &str) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(io::Cursor::new(vec![]));
    let how =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    let text = about(version);
    let noise: Vec<u8> = (0..300_000_u32)
        .map(|n| (n.wrapping_mul(n) / 7) as u8)
        .collect();
    for (name, bytes) in [("game.toml", text.as_bytes()), ("game.exe", &noise)] {
        zip.start_file(name, how).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

const NAME: &str = "arcanum/arcanum-0.2.0.zip";

impl Stage {
    /// What is known of the versions at once, and after the internet was asked; and what it answered.
    fn look(&self) -> (Listed, Listed, Result<(), NotAsked>) {
        self.engine.run(Task::LookForNewer(0));
        let Event::Listed(0, before) = self.next() else {
            panic!()
        };
        match self.next() {
            Event::Listed(0, after) => match self.next() {
                Event::Asked(0, answer) => (before, after, answer),
                event => panic!("{event:?}"),
            },
            Event::Asked(0, answer) => (before.clone(), before, answer),
            event => panic!("{event:?}"),
        }
    }

    fn parts(&self) -> usize {
        let parts = fs::read_dir(self.engine.0.home.parts());
        parts.map_or(0, Iterator::count)
    }
}

fn versions_in(listed: &Listed) -> Vec<String> {
    match listed {
        Listed::List(list) => list.all.iter().map(|it| it.version.to_string()).collect(),
        _ => vec![],
    }
}

#[test]
fn a_list_from_the_internet_is_kept_for_a_start_without_it() {
    let server = Server::new();
    let stage = stage("web-list", &server);
    // nothing is published yet: that is an answer too
    let (before, after, answer) = stage.look();
    assert_eq!((before, after), (Listed::Nothing, Listed::Nothing));
    assert_eq!(answer, Ok(()));

    server.publish("arcanum", "0.2.0", "arcanum-0.2.0.zip", b"x");
    let (before, after, answer) = stage.look();
    assert_eq!((before, answer), (Listed::Nothing, Ok(())));
    assert_eq!(versions_in(&after), ["0.2.0"]);

    server.off.store(true, Ordering::Relaxed);
    let (before, _, answer) = stage.look();
    assert_eq!(versions_in(&before), ["0.2.0"]);
    assert_eq!(answer, Err(NotAsked::NoConnection));

    // taken back by the owner, it is not offered any more
    server.off.store(false, Ordering::Relaxed);
    server.site().files.clear();
    let (before, after, _) = stage.look();
    assert_eq!(versions_in(&before), ["0.2.0"]);
    assert_eq!(after, Listed::Nothing);
}

#[test]
fn a_list_no_one_signed_is_not_believed() {
    let server = Server::new();
    let stage = stage("web-forged", &server);
    server.publish("arcanum", "0.2.0", "arcanum-0.2.0.zip", b"x");
    assert_eq!(stage.look().2, Ok(()));
    let list = "arcanum/versions.toml".to_owned();
    let good = server.site().files[&list].clone();
    let text = String::from_utf8(good.clone()).unwrap();
    let forged = signed::sign(&text.replace("0.2.0", "9.9.9"), "arcanum", &[8; 32]);
    for wrong in [
        text.replace("0.2.0", "9.9.9").into_bytes(),
        forged.into_bytes(),
        text.split_once('\n').unwrap().1.as_bytes().to_vec(),
        b"<html>Sign in to this network</html>".to_vec(),
        vec![0xFF; 3_000_000],
    ] {
        server.site().files.insert(list.clone(), wrong);
        let (before, after, answer) = stage.look();
        assert_eq!(answer, Err(NotAsked::Refused));
        // what was known stays known
        assert_eq!(versions_in(&before), ["0.2.0"]);
        assert_eq!(versions_in(&after), ["0.2.0"]);
    }
    // the list of the launcher is not that of the game
    let own = signed::sign(text.split_once('\n').unwrap().1, OWN, &SECRET);
    server.site().files.insert(list.clone(), own.into_bytes());
    assert_eq!(stage.look().2, Err(NotAsked::Refused));

    // the kept one is not believed either, once someone has changed it
    let kept = stage.engine.0.home.list("arcanum");
    fs::write(&kept, text.replace("0.2.0", "9.9.9")).unwrap();
    server.off.store(true, Ordering::Relaxed);
    assert_eq!(stage.look().0, Listed::Nothing);
}

#[test]
fn without_a_key_no_one_is_asked() {
    let server = Server::new();
    server.publish("arcanum", "0.2.0", "arcanum-0.2.0.zip", b"x");
    let address = Some(format!("{}arcanum/", server.address));
    let stage = Stage::online(
        "web-no-key",
        Online {
            own: None,
            games: vec![address],
            keys: vec![],
        },
    );
    assert_eq!(stage.look(), (Listed::Nothing, Listed::Nothing, Ok(())));
    assert!(server.site().asked.is_empty());
}

#[test]
fn a_file_goes_on_where_the_connection_was_lost() {
    let server = Server::new();
    let stage = stage("web-cut", &server);
    let bytes = archive("0.2.0");
    server.publish("arcanum", "0.2.0", "arcanum-0.2.0.zip", &bytes);
    server.site().cut = 100_000;
    assert_eq!(stage.look().2, Ok(()));
    let (event, told) = stage.load("0.2.0");
    assert!(matches!(event, Event::Loaded(0, builds) if builds.len() == 1));
    assert!(told.is_sorted() && told.last() == Some(&100), "{told:?}");
    assert_eq!(server.asked_for(NAME), [0, 100_000, 200_000, 300_000]);
    assert_eq!(stage.folders(), ["0.2.0"]);
    assert_eq!(stage.parts(), 0);
}

#[test]
fn what_has_come_is_kept_for_the_next_time() {
    let server = Server::new();
    let stage = stage("web-kept", &server);
    let bytes = archive("0.2.0");
    server.publish("arcanum", "0.2.0", "arcanum-0.2.0.zip", &bytes);
    assert_eq!(stage.look().2, Ok(()));
    // a part of an earlier day
    let parts = stage.engine.0.home.parts();
    fs::create_dir_all(&parts).unwrap();
    fs::write(parts.join(sum(&bytes)), &bytes[..150_000]).unwrap();
    server.site().fault = Some("503 Service Unavailable");
    let (event, _) = stage.load("0.2.0");
    assert!(matches!(
        event,
        Event::NotLoaded(0, NotLoaded::NoConnection)
    ));
    assert_eq!(server.asked_for(NAME), [150_000; 4]);
    assert_eq!(stage.parts(), 1);

    server.site().fault = None;
    let (event, told) = stage.load("0.2.0");
    assert!(matches!(event, Event::Loaded(0, _)));
    assert!(told.is_sorted(), "{told:?}");
    assert_eq!(server.asked_for(NAME)[4..], [150_000]);
}

#[test]
fn a_server_that_gives_no_parts_is_asked_for_the_whole() {
    let server = Server::new();
    let stage = stage("web-whole", &server);
    let bytes = archive("0.2.0");
    server.publish("arcanum", "0.2.0", "arcanum-0.2.0.zip", &bytes);
    assert_eq!(stage.look().2, Ok(()));
    let part = stage.engine.0.home.parts().join(sum(&bytes));
    fs::create_dir_all(part.parent().unwrap()).unwrap();
    fs::write(&part, &bytes[..150_000]).unwrap();
    server.site().parts = false;
    assert!(matches!(stage.load("0.2.0").0, Event::Loaded(0, _)));

    // and one that breaks off at the same place each time is given up
    fs::remove_dir_all(stage.engine.0.home.versions("arcanum")).unwrap();
    server.site().cut = 100_000;
    server.site().asked.clear();
    let (event, _) = stage.load("0.2.0");
    assert!(matches!(
        event,
        Event::NotLoaded(0, NotLoaded::NoConnection)
    ));
    assert_eq!(server.asked_for(NAME).len(), 5);
}

#[test]
fn a_wrong_file_is_not_installed_and_not_kept() {
    let server = Server::new();
    let stage = stage("web-wrong", &server);
    let bytes = archive("0.2.0");
    server.publish("arcanum", "0.2.0", "arcanum-0.2.0.zip", &bytes);
    assert_eq!(stage.look().2, Ok(()));
    let mut bent = bytes.clone();
    bent[200_000] ^= 1;
    server.site().files.insert(NAME.to_owned(), bent);
    let (event, _) = stage.load("0.2.0");
    assert!(matches!(event, Event::NotLoaded(0, NotLoaded::Damaged)));
    assert_eq!((stage.parts(), stage.folders().len()), (0, 0));

    // a part that is longer than the whole is of no use
    let part = stage.engine.0.home.parts().join(sum(&bytes));
    fs::write(&part, vec![1; bytes.len() + 1]).unwrap();
    server.site().files.insert(NAME.to_owned(), bytes);
    assert!(matches!(stage.load("0.2.0").0, Event::Loaded(0, _)));

    // it was taken off the server, the list was not asked again
    fs::remove_dir_all(stage.engine.0.home.versions("arcanum")).unwrap();
    server.site().files.remove(NAME);
    let (event, _) = stage.load("0.2.0");
    assert!(matches!(event, Event::NotLoaded(0, NotLoaded::Withdrawn)));
}

#[test]
fn a_download_is_stopped_and_goes_on_later() {
    let server = Server::new();
    let stage = stage("web-stop", &server);
    server.publish("arcanum", "0.2.0", "arcanum-0.2.0.zip", &archive("0.2.0"));
    assert_eq!(stage.look().2, Ok(()));
    let version = "0.2.0".parse().unwrap();
    stage.engine.run(Task::Load(0, version));
    stage.engine.run(Task::StopLoading(0));
    while !matches!(stage.next(), Event::Stopped(0)) {}
    assert!(stage.folders().is_empty());
    assert!(matches!(stage.load("0.2.0").0, Event::Loaded(0, _)));
}

#[test]
fn what_lies_on_the_disk_is_not_downloaded() {
    let server = Server::new();
    let stage = stage("web-disk", &server);
    server.publish("arcanum", "0.2.0", "arcanum-0.2.0.zip", &archive("0.2.0"));
    let text = about("0.3.0");
    let files = [("game.toml", text.as_str()), ("game.exe", "MZ")];
    let here = publish(&stage, "0.3.0", &files);
    let (_, after, _) = stage.look();
    assert_eq!(versions_in(&after), ["0.3.0", "0.2.0"]);
    assert!(matches!(stage.load("0.3.0").0, Event::Loaded(0, _)));
    assert!(server.asked_for("arcanum/arcanum-0.3.0.zip").is_empty());
    assert!(matches!(stage.load("0.2.0").0, Event::Loaded(0, builds) if builds.len() == 2));

    // the archive was deleted, but the server has that version too
    let home = &stage.engine.0.home;
    fs::remove_file(home.releases("arcanum").join(here.archive)).unwrap();
    fs::remove_dir_all(home.versions("arcanum")).unwrap();
    server.publish("arcanum", "0.3.0", "arcanum-0.3.0.zip", &archive("0.3.0"));
    assert_eq!(stage.look().2, Ok(()));
    assert!(matches!(stage.load("0.3.0").0, Event::Loaded(0, _)));
}

#[test]
fn a_new_launcher_comes_from_the_internet() {
    let server = Server::new();
    let stage = stage("web-own", &server);
    let mut bytes = program("0.2.0");
    bytes.resize(250_000, 0);
    server.publish(OWN, "0.2.0", "new-setup.exe", &bytes);
    server.site().cut = 100_000;
    stage.engine.run(Task::LookForOwn);
    assert!(matches!(stage.next(), Event::OwnListed(Listed::Nothing)));
    let Event::OwnListed(listed) = stage.next() else {
        panic!()
    };
    assert_eq!(versions_in(&listed), ["0.2.0"]);
    assert!(matches!(stage.load_own("0.2.0"), Event::OwnLoaded));
    let new = stage.engine.0.home.loading(OWN).join("launcher.exe");
    assert_eq!(fs::read(&new).unwrap(), bytes);

    // asked again while the new one waits to be started, it is not cleared away
    stage.engine.run(Task::LookForOwn);
    stage.next();
    stage.next();
    assert!(new.is_file());

    server.off.store(true, Ordering::Relaxed);
    let lost = stage.load_own("0.2.0");
    assert!(matches!(lost, Event::OwnNotLoaded(NotLoaded::NoConnection)));
}

#[test]
fn parts_no_one_asked_for_again_are_cleared_away() {
    let server = Server::new();
    let first = stage("web-old", &server);
    let parts = first.engine.0.home.parts();
    fs::create_dir_all(&parts).unwrap();
    for (name, days) in [("old", 15), ("new", 13)] {
        let file = File::create(parts.join(name)).unwrap();
        let day = SystemTime::now() - Duration::from_secs(days * 24 * 60 * 60);
        file.set_modified(day).unwrap();
    }
    let _second = stage("web-old", &server);
    assert!(!parts.join("old").exists() && parts.join("new").exists());
}

#[test]
fn what_was_brought_whole_is_not_brought_again() {
    let server = Server::new();
    let stage = stage("web-again", &server);
    let bytes = archive("0.2.0");
    server.publish("arcanum", "0.2.0", "arcanum-0.2.0.zip", &bytes);
    assert_eq!(stage.look().2, Ok(()));
    // unpacked it has no place to go to
    let versions = stage.engine.0.home.versions("arcanum");
    fs::create_dir_all(versions.parent().unwrap()).unwrap();
    fs::write(&versions, "").unwrap();
    assert!(matches!(
        stage.load("0.2.0").0,
        Event::NotLoaded(0, NotLoaded::System(_))
    ));
    assert_eq!((server.asked_for(NAME), stage.parts()), (vec![0], 1));
    fs::remove_file(&versions).unwrap();
    assert!(matches!(stage.load("0.2.0").0, Event::Loaded(0, _)));
    assert_eq!((server.asked_for(NAME), stage.parts()), (vec![0], 0));
}

#[test]
fn a_download_that_has_gone_silent_can_be_stopped() {
    let server = Server::new();
    let stage = stage("web-silent", &server);
    server.publish("arcanum", "0.2.0", "arcanum-0.2.0.zip", &archive("0.2.0"));
    assert_eq!(stage.look().2, Ok(()));
    (server.site().cut, server.site().silent) = (100_000, true);
    stage.engine.run(Task::Load(0, "0.2.0".parse().unwrap()));
    assert!(matches!(stage.next(), Event::Loading(0, _)));
    stage.engine.run(Task::StopLoading(0));
    while !matches!(stage.next(), Event::Stopped(0)) {}
    // it was not asked once more for that
    assert_eq!((server.asked_for(NAME), stage.parts()), (vec![0], 1));
}

#[test]
fn a_list_that_cannot_be_kept_is_told_of() {
    let server = Server::new();
    let stage = stage("web-full", &server);
    server.publish("arcanum", "0.2.0", "arcanum-0.2.0.zip", b"x");
    let list = stage.engine.0.home.list("arcanum");
    fs::create_dir_all(stage.engine.0.home.path()).unwrap();
    fs::write(list.parent().unwrap(), "").unwrap();
    assert!(matches!(stage.look().2, Err(NotAsked::NotKept(_))));
}

#[test]
fn the_proxy_of_windows_is_gone_through() {
    let set = launcher_platform::proxy::Proxy {
        host: "127.0.0.1".to_owned(),
        port: 10809,
        except: vec!["*.example".to_owned(), "192.168.*".to_owned()],
    };
    let proxy = crate::web::through(&set).unwrap();
    assert_eq!((proxy.host(), proxy.port()), ("127.0.0.1", 10809));
    let is_straight = |address: &str| proxy.is_no_proxy(&address.parse().unwrap());
    assert!(is_straight("https://a.example/") && is_straight("https://192.168.0.1/"));
    assert!(!is_straight("https://github.com/"));
}

/// The real thing: the protection of the connection by Windows, the way GitHub sends on to another address, and a part of a file. The file
/// is a small one that has been at that place for years.
#[test]
#[ignore = "asks github.com"]
fn github_gives_a_file_and_a_part_of_it() {
    let web = Web::new(vec![], "0.1.0".parse().unwrap());
    let folder = std::env::temp_dir().join(format!("launcher-github-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let address = "https://github.com/BurntSushi/ripgrep/releases/download/14.1.1/\
                   ripgrep-14.1.1-x86_64-pc-windows-msvc.zip.sha256";
    let release = |size: u64, sha256: &str| Release {
        version: "1.0.0".parse().unwrap(),
        built: None,
        archive: String::new(),
        size,
        sha256: sha256.to_owned(),
        launcher: None,
        news: None,
    };
    let bring = |size, sha256: &str| {
        let part = folder.join("part");
        let never = AtomicBool::new(false);
        let mut way = install::Way::new(&never, &|_| (), size);
        let done = web.bring(address, &release(size, sha256), &part, &mut way);
        (done, fs::read(&part))
    };
    // only its beginning is wanted, and what comes is no more than that; the sum is not known yet
    let (done, _) = bring(10, "");
    let Err(install::Failed::Damaged(why)) = done else {
        panic!("{done:?}")
    };
    let sum = why.rsplit(' ').next().unwrap().to_owned();
    let (done, ten) = bring(10, &sum);
    assert!(done.is_ok(), "{done:?}");
    assert_eq!(ten.unwrap(), b"SHA256 has");
    // the rest is given alone
    let (from, mut rest) = web.piece(address, 7).ok().unwrap();
    let mut four = [0; 4];
    rest.read_exact(&mut four).unwrap();
    assert_eq!((from, &four), (7, b"hash"));
    // and there is no list there
    let list = web.list("ripgrep", address.rsplit_once('/').unwrap().0);
    assert_eq!(list, Ok(None));
    fs::remove_dir_all(folder).unwrap();
}

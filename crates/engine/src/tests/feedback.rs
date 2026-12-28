//! Feedback on its way: a server on this computer that takes it, refuses it, and goes away in the middle.

use std::net::{TcpListener, TcpStream};
use std::process::{Command, Stdio};

use launcher_core::report::{Kind, NotSent, Parcel, base64};

use super::*;

type Fields = Vec<(String, String)>;

/// How the server behaves.
#[derive(Clone, Copy, PartialEq)]
enum Way {
    /// Its answer lies at another address, as that of Google does.
    Says(&'static str),
    Fails(&'static str),
    /// It has taken everything, and the answer does not come through.
    HangsUp,
}

#[derive(Clone)]
struct Taker {
    way: Arc<Mutex<Way>>,
    /// The fields of each that came.
    came: Arc<Mutex<Vec<Fields>>>,
    address: String,
}

impl Taker {
    fn new(way: Way) -> Taker {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let taker = Taker {
            way: Arc::new(Mutex::new(way)),
            came: Arc::default(),
            address: format!("http://{}/exec", listener.local_addr().unwrap()),
        };
        let its = taker.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let _ = its.answer(stream);
            }
        });
        taker
    }

    fn answer(&self, stream: TcpStream) -> io::Result<()> {
        let mut from = io::BufReader::new(stream.try_clone()?);
        let (mut first, mut long) = (String::new(), 0);
        from.read_line(&mut first)?;
        loop {
            let mut line = String::new();
            from.read_line(&mut line)?;
            let line = line.trim().to_lowercase();
            assert!(!line.contains("cookie") && !line.contains("referer"));
            if let Some(length) = line.strip_prefix("content-length:") {
                long = length.trim().parse().unwrap();
            }
            if line.is_empty() {
                break;
            }
        }
        let mut body = vec![0; long];
        from.read_exact(&mut body)?;
        let way = *self.way.lock().unwrap();
        let mut stream = stream;
        let mut say = |head: &str, text: &str| {
            let long = text.len();
            let head = format!("HTTP/1.1 {head}\r\nContent-Length: {long}\r\nConnection: close");
            stream.write_all(format!("{head}\r\n\r\n{text}").as_bytes())
        };
        if first.starts_with("GET /echo ") {
            let Way::Says(text) = way else { return Ok(()) };
            return say("200 OK", text);
        }
        assert!(first.starts_with("POST /exec "), "{first}");
        self.came.lock().unwrap().push(read(&body));
        match way {
            Way::Says(_) => say("302 Found\r\nLocation: /echo", "<HTML>"),
            Way::Fails(status) => say(status, "<!DOCTYPE html>"),
            Way::HangsUp => Ok(()),
        }
    }

    fn turns(&self, way: Way) {
        *self.way.lock().unwrap() = way;
    }

    fn came(&self) -> Vec<Fields> {
        self.came.lock().unwrap().clone()
    }
}

/// The fields of a form.
fn read(body: &[u8]) -> Fields {
    let word = |text: &str| {
        let (mut bytes, mut rest) = (vec![], text.bytes());
        while let Some(byte) = rest.next() {
            bytes.push(match byte {
                b'+' => b' ',
                b'%' => {
                    let digits = [rest.next().unwrap(), rest.next().unwrap()];
                    u8::from_str_radix(std::str::from_utf8(&digits).unwrap(), 16).unwrap()
                }
                byte => byte,
            });
        }
        String::from_utf8(bytes).unwrap()
    };
    let fields = std::str::from_utf8(body).unwrap().split('&');
    let fields = fields.map(|field| field.split_once('=').unwrap());
    fields
        .map(|(name, value)| (word(name), word(value)))
        .collect()
}

fn of<'a>(fields: &'a [(String, String)], name: &str) -> &'a str {
    let found = fields.iter().find(|(it, _)| it == name);
    found.map_or("(none)", |(_, value)| value)
}

fn stage(name: &str, address: &str) -> Stage {
    let mut stage = Stage::new(name);
    let inside = Arc::get_mut(&mut stage.engine.0).unwrap();
    inside.ports[0].feedback = Some(address.to_owned());
    stage
}

fn draft() -> Draft {
    Draft {
        text: " Пропала музыка & 100% + «ё»\nи звук ".to_owned(),
        contact: "@anna".to_owned(),
        ..Draft::default()
    }
}

impl Stage {
    fn send(&self, draft: Draft) -> Result<u32, (PathBuf, NotSent)> {
        self.engine.run(Task::Send(0, draft, Lang::Ru));
        assert!(matches!(self.next(), Event::Sending));
        match self.next() {
            Event::Sent(sent) => sent,
            event => panic!("{event:?}"),
        }
    }

    fn report(&self, file: &str) -> PathBuf {
        self.engine.0.home.reports().join(file)
    }

    fn is_waiting(&self, number: &str) -> bool {
        self.report(number).join("to-send.toml").is_file()
    }
}

#[test]
fn feedback_is_sent_with_what_was_attached() {
    let taker = Taker::new(Way::Says("taken 27"));
    let stage = stage("mail", &taker.address);
    let build = stage.install("0.1.0", "@echo %USERPROFILE%\\x\r\n@exit 101\r\n");
    stage.play(&build);
    let saves = stage.engine.0.home.saves("arcanum");
    fs::write(saves.join("Таррант.json"), "{\"a\": 1}").unwrap();
    // the launcher's own log has paths as the program itself writes them
    let folder = PathBuf::from(launcher_platform::system::profile()).join("Games");
    fs::write(stage.engine.0.home.log(), format!("INFO found {folder:?}")).unwrap();
    let draft = Draft {
        save: true,
        ..draft()
    };
    assert_eq!(stage.send(draft), Ok(27));
    let came = taker.came();
    let fields = &came[0];
    assert_eq!(came.len(), 1);
    for (name, value) in [
        ("form", "1"),
        ("game", "arcanum"),
        ("kind", "bug"),
        ("text", "Пропала музыка & 100% + «ё»\nи звук"),
        ("contact", "@anna"),
        ("version", "0.1.0"),
        ("launcher", "0.1.0"),
        ("crash", "ended with an error: 101 (0x00000065)"),
        ("log_before", "(none)"),
        ("launcher_log_before", "(none)"),
        ("save", &base64(b"{\"a\": 1}")),
    ] {
        assert_eq!(of(fields, name), value, "{name}");
    }
    let log = fs::read(stage.report("0001/game.log")).unwrap();
    assert_eq!(of(fields, "log"), base64(&log));
    assert!(String::from_utf8(log).unwrap().contains("%USERPROFILE%"));
    let log = fs::read_to_string(stage.report("0001/launcher.log")).unwrap();
    assert_eq!(of(fields, "launcher_log"), base64(log.as_bytes()));
    assert!(
        log.starts_with("INFO found \"%USERPROFILE%") && log.contains("Games"),
        "{log}"
    );
    assert_eq!(of(fields, "id").len(), 32);
    // it is there, and does not go again
    assert!(!stage.is_waiting("0001") && stage.report("0001/sent.toml").is_file());
    stage.engine.send_waiting();
    assert_eq!(taker.came().len(), 1);
}

#[test]
fn what_was_not_sent_goes_the_next_time() {
    let taker = Taker::new(Way::HangsUp);
    let stage = stage("mail-later", &taker.address);
    let kept = Err((stage.report("0001"), NotSent::NoConnection));
    assert_eq!(stage.send(draft()), kept);
    assert!(stage.is_waiting("0001"));
    // nothing is said of what does not get through
    stage.engine.send_waiting();
    taker.turns(Way::Says("taken 5"));
    stage.engine.run(Task::SendWaiting);
    assert!(matches!(stage.next(), Event::SentLate(5)));
    assert!(!stage.is_waiting("0001"));
    // the one that takes it knows it again
    let came = taker.came();
    assert_eq!(came.len(), 3);
    assert!(came.iter().all(|it| it == &came[0]));
}

#[test]
fn without_a_connection_the_feedback_is_kept() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/", listener.local_addr().unwrap());
    drop(listener);
    let stage = stage("mail-off", &address);
    let kept = Err((stage.report("0001"), NotSent::NoConnection));
    assert_eq!(stage.send(draft()), kept);
    assert!(stage.is_waiting("0001") && stage.report("0001/letter.txt").is_file());
}

/// The list was on the disk under its first name, and the power went before it had the other.
#[test]
fn feedback_that_a_power_cut_left_half_named_is_sent() {
    let taker = Taker::new(Way::Says("full"));
    let stage = stage("mail-cut", &taker.address);
    for _ in 0..2 {
        assert!(stage.send(draft()).is_err());
    }
    let list = |number: &str| stage.report(number).join("to-send.toml");
    for number in ["0001", "0002"] {
        fs::rename(list(number), list(number).with_extension("new")).unwrap();
    }
    fs::write(list("0002").with_extension("new"), "id = \"half").unwrap();
    let (home, ports) = (stage.engine.0.home.clone(), stage.engine.0.ports.clone());
    let online = Online::default();
    let version = "0.1.0".parse().unwrap();
    Engine::new(home, ports, version, Beside::default(), online, |_| ());
    assert!(stage.is_waiting("0001") && !stage.is_waiting("0002"));
}

#[test]
fn what_is_not_taken_is_kept() {
    let taker = Taker::new(Way::Says("full"));
    let stage = stage("mail-refused", &taker.address);
    for (number, way, why) in [
        ("0001", Way::Says("full"), NotSent::Full),
        ("0002", Way::Says("failed"), NotSent::Refused),
        ("0003", Way::Says("<!DOCTYPE html>"), NotSent::Refused),
        ("0004", Way::Fails("404 Not Found"), NotSent::Refused),
        ("0005", Way::Fails("503 Busy"), NotSent::NoConnection),
    ] {
        taker.turns(way);
        assert_eq!(stage.send(draft()), Err((stage.report(number), why)));
        assert!(stage.is_waiting(number));
    }
    let ids: std::collections::BTreeSet<String> = (taker.came().iter())
        .map(|it| of(it, "id").to_owned())
        .collect();
    assert_eq!(ids.len(), 5);
    // one that cannot be read does not stand in the way of the others
    taker.turns(Way::Says("taken 9"));
    fs::remove_file(stage.report("0001/letter.txt")).unwrap();
    fs::write(stage.report("0002/to-send.toml"), "no parcel").unwrap();
    stage.engine.send_waiting();
    assert!(matches!(stage.next(), Event::SentLate(9)));
    let waiting = ["0001", "0002", "0003", "0004", "0005"].map(|it| stage.is_waiting(it));
    assert_eq!(waiting, [false, true, false, false, false]);
}

/// The script is switched off, or something else stands at its address: all go there, so the others are not even tried.
#[test]
fn what_is_not_the_table_gets_one_piece_and_no_more() {
    let taker = Taker::new(Way::Says("full"));
    let stage = stage("mail-stranger", &taker.address);
    for _ in 0..3 {
        assert!(stage.send(draft()).is_err());
    }
    let sends = |way: Way| {
        let before = taker.came().len();
        taker.turns(way);
        stage.engine.send_waiting();
        taker.came().len() - before
    };
    assert_eq!(sends(Way::Says("<!DOCTYPE html>")), 1);
    assert_eq!(sends(Way::Fails("404 Not Found")), 1);
    // these are words of the script about one piece
    assert_eq!(sends(Way::Says("failed")), 3);
    assert_eq!(sends(Way::Says("wrong")), 3);
}

#[test]
fn a_save_that_is_too_large_is_told_of_and_not_sent() {
    let taker = Taker::new(Way::Says("taken 1"));
    let stage = stage("mail-large", &taker.address);
    let saves = stage.engine.0.home.saves("arcanum");
    fs::create_dir_all(&saves).unwrap();
    let file = File::create(saves.join("1.json")).unwrap();
    file.set_len(9 * 1024 * 1024).unwrap();
    let draft = Draft {
        save: true,
        ..draft()
    };
    assert_eq!(stage.send(draft), Ok(1));
    let came = taker.came();
    assert_eq!(of(&came[0], "save"), "(none)");
    assert_eq!(of(&came[0], "left_out"), "1.json: 9 MB");
    assert!(stage.report("0001/1.json").is_file());
}

/// One large piece that does not get through does not stand in the way of the small ones, and a file that is gone not in that of the words.
#[test]
fn the_small_ones_go_first() {
    let taker = Taker::new(Way::Fails("503 Busy"));
    let stage = stage("mail-order", &taker.address);
    let log = stage.engine.log(0);
    fs::create_dir_all(log.parent().unwrap()).unwrap();
    fs::write(&log, "x".repeat(100_000)).unwrap();
    stage.send(draft()).unwrap_err();
    let small = Draft {
        text: "small".to_owned(),
        log: false,
        ..draft()
    };
    stage.send(small).unwrap_err();
    fs::write(stage.report("0002/rest.txt"), "").unwrap();
    taker.turns(Way::Says("taken 3"));
    stage.engine.send_waiting();
    assert!(matches!(stage.next(), Event::SentLate(3)));
    let came = taker.came();
    assert_eq!(of(&came[2], "text"), "small");
    assert_ne!(of(&came[3], "log"), "(none)");

    taker.turns(Way::Says("full"));
    stage.send(draft()).unwrap_err();
    fs::remove_file(stage.report("0003/game.log")).unwrap();
    taker.turns(Way::Says("taken 4"));
    stage.engine.send_waiting();
    assert!(matches!(stage.next(), Event::SentLate(4)));
    let came = taker.came();
    assert_eq!(of(came.last().unwrap(), "left_out"), "game.log: gone");
}

/// Feedback that was only saved is not sent, though there is an address since.
#[test]
fn what_was_only_saved_stays() {
    let taker = Taker::new(Way::Says("taken 1"));
    let stage = stage("mail-saved", &taker.address);
    stage.engine.run(Task::Save(0, draft(), Lang::Ru));
    assert!(matches!(stage.next(), Event::Saved(Ok(_))));
    stage.engine.send_waiting();
    assert!(taker.came().is_empty());
}

#[test]
fn how_the_last_run_ended_is_told_only_when_it_was_not_well() {
    let taker = Taker::new(Way::Says("taken 1"));
    let stage = stage("mail-crash", &taker.address);
    let log = stage.engine.log(0);
    fs::create_dir_all(log.parent().unwrap()).unwrap();
    let head = "[launcher] Arcanum 0.2.0, built ?\n";
    let profile = launcher_platform::system::profile();
    let not_started = format!("[launcher] did not start: {profile}\\a.exe\n");
    for (n, (kind, end, told)) in [
        (Kind::Bug, "[launcher] ended well\n", ""),
        (Kind::Bug, "it goes on\n", ""),
        (
            Kind::Bug,
            not_started.as_str(),
            "did not start: %USERPROFILE%\\a.exe",
        ),
        (
            Kind::Bug,
            "[launcher] was stopped by the system\n",
            "was stopped by the system",
        ),
        (Kind::Idea, "[launcher] was stopped by the system\n", ""),
    ]
    .into_iter()
    .enumerate()
    {
        fs::write(&log, format!("{head}{end}")).unwrap();
        stage.send(Draft { kind, ..draft() }).unwrap();
        assert_eq!(of(&taker.came()[n], "crash"), told, "{end}");
    }
}

#[test]
fn what_waits_can_be_read() {
    let taker = Taker::new(Way::Says("full"));
    let stage = stage("mail-parcel", &taker.address);
    stage.send(draft()).unwrap_err();
    let text = fs::read_to_string(stage.report("0001/to-send.toml")).unwrap();
    assert_eq!(Parcel::read(&text).unwrap().contact, "@anna");
}

/// Writes two rows into the table of the owner: only with their knowledge.
#[test]
#[ignore = "sends to the real table"]
fn the_real_table_takes_feedback() {
    // the ignored tests are run together, and by others too
    if std::env::var_os("LAUNCHER_REAL_TABLE").is_none() {
        return;
    }
    let port = Port::read(include_str!("../../../../ports/arcanum/port.toml")).unwrap();
    let stage = stage("mail-real", &port.feedback.unwrap());
    let build = stage.install("0.2.0", "@echo a trial of the log\r\n@exit 101\r\n");
    stage.play(&build);
    let saves = stage.engine.0.home.saves("arcanum");
    fs::write(saves.join("Пробное.json"), "{\"trial\": true}").unwrap();
    let first = stage.send(Draft {
        text: "=1+1 Пробный отзыв, его можно удалить.\nВторая строка: «ё», & и 100%.".to_owned(),
        contact: "+1 000 000".to_owned(),
        save: true,
        ..Draft::default()
    });
    let number = first.unwrap();
    // the same once more, as when the answer was lost
    let sent = stage.report("0001/sent.toml");
    fs::rename(&sent, sent.with_file_name("to-send.toml")).unwrap();
    stage.engine.send_waiting();
    assert!(matches!(stage.next(), Event::SentLate(again) if again == number));
    let second = stage.send(Draft {
        kind: Kind::Idea,
        text: "Пробная идея без файлов, её можно удалить.".to_owned(),
        log: false,
        ..Draft::default()
    });
    assert_eq!(second, Ok(number + 1));
}

/// The script the owner's table has, with as much of Google as it needs.
#[test]
#[ignore = "runs node"]
fn feedback_reaches_the_table() {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../feedback/serve.mjs");
    let mut node = Command::new("node")
        .arg(script)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut address = String::new();
    let out = node.stdout.take().unwrap();
    io::BufReader::new(out).read_line(&mut address).unwrap();
    let address = address.trim();
    let done = std::panic::catch_unwind(|| {
        let stage = stage("mail-table", address);
        fs::create_dir_all(stage.engine.log(0).parent().unwrap()).unwrap();
        fs::write(stage.engine.log(0), "журнал ".repeat(50_000)).unwrap();
        assert_eq!(stage.send(draft()), Ok(1));
        let idea = Draft {
            kind: Kind::Idea,
            log: false,
            ..draft()
        };
        assert_eq!(stage.send(idea), Ok(2));
        // the answer was lost: the same comes again and is no new row
        let sent = stage.report("0001/sent.toml");
        fs::rename(&sent, sent.with_file_name("to-send.toml")).unwrap();
        stage.engine.send_waiting();
        assert!(matches!(stage.next(), Event::SentLate(1)));

        let place = address.trim_start_matches("http://").trim_end_matches('/');
        let mut stream = TcpStream::connect(place).unwrap();
        write!(
            stream,
            "GET /table HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
        let mut told = String::new();
        stream.read_to_string(&mut told).unwrap();
        assert!(
            told.contains("| новый | ошибка | Пропала музыка & 100% + «ё»\nи звук | @anna |"),
            "{told:.900}"
        );
        assert_eq!(told.matches("| новый |").count(), 2);
        assert!(told.contains("0001/game.log: журнал журнал"));
    });
    node.kill().unwrap();
    node.wait().unwrap();
    done.unwrap();
}

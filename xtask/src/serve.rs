//! A place on the internet for a trial, on this computer: it gives the files of a folder to who asks for them.

use std::fs;
use std::io::{BufRead as _, BufReader, Write as _};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};

use launcher_core::release::is_inside;

/// Gives out `folder` until the program ends, and says at which address.
pub fn folder(folder: PathBuf) -> Result<String, String> {
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    let address = listener.local_addr().map_err(|e| e.to_string())?;
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            if let Err(e) = answer(stream, &folder) {
                eprintln!("{e}");
            }
        }
    });
    Ok(format!("http://{address}/"))
}

fn answer(mut stream: TcpStream, folder: &Path) -> std::io::Result<()> {
    let mut lines = BufReader::new(stream.try_clone()?).lines();
    let first = lines.next().transpose()?.unwrap_or_default();
    // the rest of what is asked is read, or the answer would be cut off
    while lines
        .next()
        .transpose()?
        .is_some_and(|line| !line.is_empty())
    {}
    let name = first.split(' ').nth(1).unwrap_or_default();
    let name = name.trim_start_matches('/');
    // a whole path would take the place of the folder
    let file = is_inside(name).then(|| fs::read(folder.join(name)));
    let (status, body) = match file {
        Some(Ok(body)) => ("200 OK", body),
        _ => ("404 Not Found", vec![]),
    };
    println!("{first}: {status}");
    let long = body.len();
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Length: {long}\r\nConnection: close\r\n\r\n"
    )?;
    stream.write_all(&body)
}

#[cfg(test)]
mod tests {
    use std::io::Read as _;

    use super::*;

    #[test]
    fn nothing_but_the_files_of_the_folder_is_given_out() {
        let all = std::env::temp_dir().join(format!("launcher-serve-{}", std::process::id()));
        let given = all.join("given");
        fs::create_dir_all(given.join("launcher")).unwrap();
        fs::write(given.join("launcher/versions.toml"), "a list").unwrap();
        let secret = all.join("secret.key");
        fs::write(&secret, "a secret").unwrap();
        let address = folder(given).unwrap();
        let place = address.trim_start_matches("http://").trim_end_matches('/');
        let ask = |name: &str| {
            let mut stream = TcpStream::connect(place).unwrap();
            write!(stream, "GET {name} HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
            let mut said = String::new();
            stream.read_to_string(&mut said).unwrap();
            said
        };
        assert!(ask("/launcher/versions.toml").ends_with("a list"));
        let whole = secret.display().to_string();
        let slashes = whole.replace('\\', "/");
        for name in [
            &format!("/{whole}"),
            &format!("/{slashes}"),
            &slashes,
            "/../secret.key",
            "/launcher/../../secret.key",
            "/launcher\\..\\..\\secret.key",
            "/launcher",
            "/",
            "",
        ] {
            let said = ask(name);
            assert!(said.starts_with("HTTP/1.1 404"), "{name:?}: {said}");
        }
        fs::remove_dir_all(all).unwrap();
    }
}

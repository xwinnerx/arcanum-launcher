//! A place on the internet for a trial, on this computer: it gives the files of a folder to who asks for them.

use std::fs;
use std::io::{BufRead as _, BufReader, Write as _};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};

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
    let file = (!name.contains("..")).then(|| fs::read(folder.join(name)));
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

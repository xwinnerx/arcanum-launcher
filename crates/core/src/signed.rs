//! A list of versions as it comes from the internet: signed by the owner. The list names the files with their SHA-256, so the signature
//! stands for them too, wherever they lie.
//!
//! The signature is the first line of the list itself and not a file beside it: the two cannot come from different days. To what does not
//! ask for it, that line is a remark.

use ed25519_dalek::{Signature, Signer as _, SigningKey, VerifyingKey};

/// The public half of a key.
pub type Key = [u8; 32];

/// The keys that are built into the launcher.
const KEYS: &str = include_str!("../release.pub");
const MARK: &str = "# signed: ";

/// The keys of the owner; none before the first one is made.
pub fn keys() -> Vec<Key> {
    keys_in(KEYS)
}

pub fn keys_in(text: &str) -> Vec<Key> {
    text.lines().filter_map(|line| bytes(line.trim())).collect()
}

/// The public half of a secret key.
pub fn public(secret: &[u8; 32]) -> Key {
    SigningKey::from_bytes(secret).verifying_key().to_bytes()
}

/// The list with the signature on top. A signature it has already is replaced.
pub fn sign(list: &str, of: &str, secret: &[u8; 32]) -> String {
    let list = match list.strip_prefix(MARK).and_then(|it| it.split_once('\n')) {
        Some((_, list)) => list,
        None => list,
    };
    let signature = SigningKey::from_bytes(secret).sign(&message(list, of));
    format!("{MARK}{}\n{list}", hex(&signature.to_bytes()))
}

/// The list, when one of the keys has signed it as that of the versions `of`.
pub fn read<'a>(text: &'a str, of: &str, keys: &[Key]) -> Result<&'a str, String> {
    let signed = text.strip_prefix(MARK).and_then(|it| it.split_once('\n'));
    let (signature, list) = signed.ok_or("it is not signed")?;
    let signature = bytes(signature.trim_end()).ok_or("its signature cannot be read")?;
    let signature = Signature::from_bytes(&signature);
    let message = message(list, of);
    let is_of = |key: &Key| {
        VerifyingKey::from_bytes(key)
            .is_ok_and(|key| key.verify_strict(&message, &signature).is_ok())
    };
    match keys.iter().any(is_of) {
        true => Ok(list),
        false => Err("it is not signed by the owner".to_owned()),
    }
}

/// What is signed. It names whose list it is: that of the game is not taken for that of the launcher.
fn message(list: &str, of: &str) -> Vec<u8> {
    format!("versions of {of}\n{list}").into_bytes()
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// So many bytes, written by two digits each.
pub fn bytes<const N: usize>(digits: &str) -> Option<[u8; N]> {
    let digits = digits.as_bytes();
    if digits.len() != 2 * N || !digits.iter().all(u8::is_ascii_hexdigit) {
        return None;
    }
    let digit = |b: u8| char::from(b).to_digit(16).unwrap_or(0) as u8;
    let mut out = [0; N];
    for (byte, two) in out.iter_mut().zip(digits.chunks(2)) {
        *byte = digit(two[0]) << 4 | digit(two[1]);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: [u8; 32] = [7; 32];
    const LIST: &str = "[[version]]\nversion = \"0.2.0\"\n";

    #[test]
    fn a_signed_list_is_read() {
        let text = sign(LIST, "launcher", &SECRET);
        let keys = [public(&[1; 32]), public(&SECRET)];
        assert_eq!(read(&text, "launcher", &keys), Ok(LIST));
        // signed again it has one signature, not two
        assert_eq!(sign(&text, "launcher", &SECRET), text);
        // and where no one asks for it, it is a list all the same
        assert!(text.parse::<toml::Table>().is_ok());
    }

    #[test]
    fn a_list_of_another_is_refused() {
        let text = sign(LIST, "launcher", &SECRET);
        let keys = [public(&SECRET)];
        let changed = text.replace("0.2.0", "0.3.0");
        let (first, rest) = text.split_at(MARK.len() + 1);
        let other = if first.ends_with('0') { "1" } else { "0" };
        let bent = format!("{MARK}{other}{rest}");
        let long = format!("{MARK}00{}", &text[MARK.len()..]);
        for wrong in [LIST, "", MARK, &changed, &bent, &long, "# signed: \n"] {
            assert!(read(wrong, "launcher", &keys).is_err(), "{wrong:?}");
        }
        assert!(read(&text, "arcanum", &keys).is_err());
        assert!(read(&text, "launcher", &[public(&[8; 32])]).is_err());
        assert!(read(&text, "launcher", &[]).is_err());
        // with a key of small order anyone could sign, without a secret: it is refused
        assert!(read(&text, "launcher", &[[0; 32]]).is_err());
    }

    /// The first example of RFC 8032: other programs sign in the same way.
    #[test]
    fn it_is_ed25519() {
        let secret =
            bytes("9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60").unwrap();
        let key = "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a";
        assert_eq!(hex(&public(&secret)), key);
        let signature = SigningKey::from_bytes(&secret).sign(b"");
        assert!(hex(&signature.to_bytes()).starts_with("e5564300c360ac729086e2cc806e828a"));
    }

    #[test]
    fn every_line_of_the_keys_is_a_key_or_a_remark() {
        let is_key = |line: &str| bytes::<32>(line).is_some();
        for line in KEYS.lines() {
            assert!(line.starts_with('#') || is_key(line), "{line:?}");
        }
        let two = format!("# a remark\n{}\n\n{}\n", "ab".repeat(32), "0C".repeat(32));
        assert_eq!(keys_in(&two), [[0xAB; 32], [0x0C; 32]]);
    }
}

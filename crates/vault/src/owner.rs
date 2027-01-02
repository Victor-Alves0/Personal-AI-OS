//! Whose vault this is.
//!
//! The header and the seals are signed with keys that come from the vault key,
//! so whoever reaches the folders can destroy a copy but not fake one. Each
//! computer also remembers the owner it knows, and refuses another vault put
//! in the same place before asking for the password.

use crate::recovery::LETTERS;
use crate::{Error, FORMAT, Random, Result, files};
use paios_core::base64;
use paios_core::json::{Json, object};
use paios_crypto::blake2b;
use paios_crypto::owner::{self, Owner};
use std::path::Path;

const KNOWN: &str = "owners.json";
pub const SEAL: &str = "seal.json";

/// A text with its signature as the last field, or nothing if anything in it
/// is not exactly what was signed.
pub fn read_signed(text: &str, purpose: &str) -> Option<(Json, Vec<u8>)> {
    let Json::Obj(mut all) = Json::parse(text).ok()? else { return None };
    let (name, signature) = all.pop()?;
    let get = |k| signature.get(k).and_then(Json::str);
    if name != "signature" || get("algorithm")? != owner::SIGNATURE_ALGORITHM {
        return None;
    }
    let (public, value) = (base64::decode(get("owner")?)?, base64::decode(get("value")?)?);
    let body = Json::Obj(all);
    let intact = with_signature(&body, &public, &value) == text.trim_end()
        && owner::verify(&public, purpose, body.to_string().as_bytes(), &value);
    intact.then_some((body, public))
}

pub fn sign(body: &Json, owner: &Owner, purpose: &str, random: Random) -> Result<String> {
    let mut noise = [0; 32];
    random(&mut noise)?;
    Ok(with_signature(body, owner.public(), &owner.sign(purpose, body.to_string().as_bytes(), &noise)) + "\n")
}

fn with_signature(body: &Json, public: &[u8], value: &[u8]) -> String {
    let Json::Obj(mut all) = body.clone() else { unreachable!("only objects are signed") };
    let signature = object([
        ("algorithm", owner::SIGNATURE_ALGORITHM.into()),
        ("owner", base64::encode(public).into()),
        ("value", base64::encode(value).into()),
    ]);
    all.push(("signature".into(), signature));
    Json::Obj(all).to_string()
}

/// What a person compares to know that a vault is theirs: 80 bits.
pub fn code(public: &[u8]) -> String {
    let mut hash = [0; 10];
    blake2b(&[], public, &mut hash);
    let bits = hash.iter().fold(0u128, |all, b| all << 8 | u128::from(*b));
    let letters = (0..16).rev().map(|i| LETTERS[(bits >> (5 * i) & 31) as usize] as char);
    letters.enumerate().fold(String::new(), |mut out, (i, c)| {
        if i > 0 && i % 4 == 0 {
            out.push('-');
        }
        out.push(c);
        out
    })
}

/// The owner this computer knows for a vault folder, and the last header seen.
#[derive(Clone, PartialEq)]
pub struct Known {
    pub owner: String,
    pub revision: u64,
}

pub fn fingerprint(public: &[u8]) -> String {
    let mut hash = [0; 32];
    blake2b(&[], public, &mut hash);
    hash.iter().map(|b| format!("{b:02x}")).collect()
}

fn all_known(state: &Path) -> Result<Vec<(String, Json)>> {
    let path = state.join(KNOWN);
    match std::fs::read_to_string(&path) {
        Ok(text) => match Json::parse(&text) {
            Ok(Json::Obj(all)) => Ok(all),
            _ => Err(Error::Damaged(format!("{} is damaged", path.display()))),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e.into()),
    }
}

fn place(root: &Path) -> Result<String> {
    Ok(root.canonicalize()?.to_string_lossy().into_owned())
}

pub fn known(state: &Path, root: &Path) -> Result<Option<Known>> {
    let place = place(root)?;
    let found = all_known(state)?.into_iter().find(|(p, _)| *p == place);
    Ok(found.and_then(|(_, j)| {
        Some(Known { owner: j.get("owner")?.str()?.into(), revision: j.get("rev").and_then(Json::int).unwrap_or(0) })
    }))
}

pub fn remember(state: &Path, root: &Path, new: Known) -> Result<()> {
    if known(state, root)?.as_ref() == Some(&new) {
        return Ok(());
    }
    let place = place(root)?;
    let mut all = all_known(state)?;
    all.retain(|(p, _)| *p != place);
    all.push((place, object([("owner", new.owner.into()), ("rev", new.revision.into())])));
    files::private_dir(state)?;
    Ok(files::replace(&state.join(KNOWN), Json::Obj(all).to_string().as_bytes())?)
}

/// How far a device had written at some moment. Each device signs its own, and
/// that shows when a copy is old or incomplete.
#[derive(Clone, Debug, PartialEq)]
pub struct Seal {
    /// Number of the last record.
    pub last: u64,
    pub at: u64,
}

impl Seal {
    fn body(&self, id: &str, device: u64) -> Json {
        object([
            ("paios", FORMAT.into()),
            ("vault", id.into()),
            ("device", format!("{device:016x}").into()),
            ("last", self.last.into()),
            ("at", self.at.into()),
        ])
    }

    pub fn write(&self, id: &str, device: u64, owner: &Owner, random: Random) -> Result<String> {
        sign(&self.body(id, device), owner, SEAL, random)
    }

    /// Only if signed by this owner, for this vault and this device.
    pub fn read(text: &[u8], id: &str, device: u64, public: &[u8]) -> Option<Seal> {
        let (body, by) = read_signed(std::str::from_utf8(text).ok()?, SEAL)?;
        let seal = Seal { last: body.get("last")?.int()?, at: body.get("at")?.int()? };
        (by == public && body.to_string() == seal.body(id, device).to_string()).then_some(seal)
    }
}

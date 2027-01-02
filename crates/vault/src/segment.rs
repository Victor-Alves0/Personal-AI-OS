//! One log file: a header line and one encrypted record per line.

use crate::{Random, files};
use paios_core::base64;
use paios_core::json::Json;
use paios_crypto::{self as crypto, Key, SALT, TAG};
use std::fs::File;
use std::io::{Result, Seek, SeekFrom, Write};
use std::path::Path;

/// Ties a record to its file and position.
fn context(header: &str, seq: u64) -> Vec<u8> {
    let mut c = vec![0; 32];
    crypto::blake2b(&[], header.as_bytes(), &mut c);
    c.extend_from_slice(&seq.to_le_bytes());
    c
}

type Tag = [u8; TAG];

fn write_line(
    key: &Key,
    context: &mut [u8],
    seq: u64,
    previous: &mut Tag,
    data: &[u8],
    random: Random,
) -> Result<String> {
    let mut salt = [0; SALT];
    random(&mut salt)?;
    context[32..].copy_from_slice(&seq.to_le_bytes());
    // The mark of the previous record goes inside, and reveals gaps.
    let mut plain = previous.to_vec();
    plain.extend_from_slice(data);
    let sealed = crypto::seal(key, &salt, context, &plain);
    crypto::wipe(&mut plain);
    previous.copy_from_slice(&sealed[sealed.len() - TAG..]);
    Ok(format!("{{\"n\":{seq},\"s\":\"{}\",\"d\":\"{}\"}}\n", base64::encode(&salt), base64::encode(&sealed)))
}

pub fn build(key: &Key, header: &str, records: &[(u64, Vec<u8>)], random: Random) -> Result<Vec<u8>> {
    let mut out = format!("{header}\n");
    let (mut c, mut previous) = (context(header, 0), [0; TAG]);
    for (seq, data) in records {
        out.push_str(&write_line(key, &mut c, *seq, &mut previous, data, random)?);
    }
    Ok(out.into_bytes())
}

pub struct Writer {
    file: File,
    context: Vec<u8>,
    previous: Tag,
    /// Everything up to here is complete and on the disk.
    size: u64,
}

impl Writer {
    pub fn create(path: &Path, header: &str) -> Result<Writer> {
        let mut file = files::private_file(path)?;
        let line = format!("{header}\n");
        let size = line.len() as u64;
        let begun = file.write_all(line.as_bytes()).and_then(|()| file.sync_all());
        let dir = path.parent().expect("files always have a folder");
        let dirs = || {
            files::sync_dir(dir)?;
            dir.parent().map_or(Ok(()), files::sync_dir)?;
            dir.parent().and_then(Path::parent).map_or(Ok(()), files::sync_dir)
        };
        if let Err(e) = begun.and_then(|()| dirs()) {
            let _ = std::fs::remove_file(path);
            return Err(e);
        }
        Ok(Writer { file, context: context(header, 0), previous: [0; TAG], size })
    }

    pub fn size(&self) -> u64 {
        self.size
    }

    pub fn append(&mut self, key: &Key, first: u64, records: &[Vec<u8>], random: Random) -> Result<()> {
        let mut lines = String::new();
        let mut previous = self.previous;
        for (i, data) in records.iter().enumerate() {
            lines.push_str(&write_line(key, &mut self.context, first + i as u64, &mut previous, data, random)?);
        }
        self.file.write_all(lines.as_bytes())?;
        self.file.sync_data()?;
        self.size += lines.len() as u64;
        self.previous = previous;
        Ok(())
    }

    /// Goes back to the last good state after a failure.
    pub fn undo(&mut self) -> bool {
        self.file
            .set_len(self.size)
            .and_then(|()| self.file.seek(SeekFrom::End(0)))
            .and_then(|_| self.file.sync_all())
            .is_ok()
    }
}

pub struct Segment {
    pub records: Vec<(u64, Vec<u8>)>,
    pub problems: Vec<String>,
    /// How many times the file was rewritten.
    pub revision: u64,
    context: Vec<u8>,
    previous: Tag,
    /// Size up to the end of the last healthy line.
    pub healthy: u64,
    /// What comes after it, if anything.
    tail: Tail,
}

#[derive(PartialEq)]
enum Tail {
    Clean,
    /// Cut in the middle of a line: a write that was never confirmed.
    Cut,
    /// Whole lines that cannot be read.
    Broken,
}

enum Line {
    Good(u64, Tag, Tag, Vec<u8>),
    Bad,
}

fn read_line(key: &Key, context: &mut [u8], line: &str) -> Line {
    let parsed = Json::parse(line).ok().and_then(|j| {
        let salt: [u8; SALT] = base64::decode(j.get("s")?.str()?)?.try_into().ok()?;
        Some((j.get("n")?.int()?, salt, base64::decode(j.get("d")?.str()?)?))
    });
    let Some((seq, salt, sealed)) = parsed else { return Line::Bad };
    context[32..].copy_from_slice(&seq.to_le_bytes());
    match crypto::open(key, &salt, context, &sealed) {
        Some(mut plain) if plain.len() >= TAG => {
            let data = plain.split_off(TAG);
            let tag = sealed[sealed.len() - TAG..].try_into().expect("size checked");
            Line::Good(seq, plain.try_into().expect("size checked"), tag, data)
        }
        _ => Line::Bad,
    }
}

/// Reads everything that can be read.
pub fn read(path: &Path, key: &Key, header: &dyn Fn(u64) -> String) -> std::result::Result<Segment, String> {
    parse(&std::fs::read(path).map_err(|e| e.to_string())?, key, header)
}

/// `header` gives the first line that a file in this place must have, for each
/// revision.
pub fn parse(bytes: &[u8], key: &Key, header: &dyn Fn(u64) -> String) -> std::result::Result<Segment, String> {
    let end = bytes.iter().position(|b| *b == b'\n');
    let first = end.and_then(|n| Json::parse(std::str::from_utf8(&bytes[..n]).ok()?).ok());
    let revision = first.and_then(|j| j.get("rev")?.int()).unwrap_or(0);
    let header = &header(revision);
    let mut s = Segment {
        revision,
        records: Vec::new(),
        problems: Vec::new(),
        context: context(header, 0),
        previous: [0; TAG],
        healthy: 0,
        tail: Tail::Clean,
    };
    let Some(first) = end else {
        // Interrupted at birth: no record was ever confirmed here.
        return if header.as_bytes().starts_with(bytes) {
            s.tail = Tail::Cut;
            Ok(s)
        } else {
            Err("the first line is damaged".into())
        };
    };
    if bytes[..first] != *header.as_bytes() {
        return Err("does not belong here, or is from a newer version".into());
    }
    s.healthy = first as u64 + 1;

    let end = bytes.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
    if end < bytes.len() {
        s.tail = Tail::Cut;
    }
    let body = &bytes[first + 1..end.max(first + 1)];
    let lines: Vec<&[u8]> = body.split_inclusive(|b| *b == b'\n').collect();
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get()).min(8);
    let size = lines.len().div_ceil(workers).max(256);
    let read: Vec<Line> = std::thread::scope(|scope| {
        let parts: Vec<_> = lines
            .chunks(size)
            .map(|part| {
                let mut context = s.context.clone();
                scope.spawn(move || -> Vec<Line> {
                    part.iter()
                        .map(|l| match std::str::from_utf8(&l[..l.len() - 1]) {
                            Ok(l) => read_line(key, &mut context, l),
                            Err(_) => Line::Bad,
                        })
                        .collect()
                })
            })
            .collect();
        parts.into_iter().flat_map(|p| p.join().expect("reading does not panic")).collect()
    });

    let mut last = 0;
    let mut after_bad = false;
    let mut at = s.healthy;
    for (i, (line, raw)) in read.into_iter().zip(&lines).enumerate() {
        at += raw.len() as u64;
        match line {
            Line::Good(seq, previous, tag, data) if seq > last => {
                if previous != s.previous && !after_bad {
                    s.problems.push(format!("records are missing before number {seq}"));
                }
                s.records.push((seq, data));
                (s.previous, last, after_bad) = (tag, seq, false);
                s.healthy = at;
                if s.tail == Tail::Broken {
                    s.tail = Tail::Clean;
                }
            }
            Line::Good(seq, ..) => {
                s.problems.push(format!("line {}: number {seq} is out of order", i + 2));
                after_bad = true;
            }
            Line::Bad => {
                s.problems.push(format!("line {} cannot be read", i + 2));
                after_bad = true;
                s.tail = Tail::Broken;
            }
        }
    }
    if s.tail == Tail::Clean && end < bytes.len() {
        s.tail = Tail::Cut;
    }
    Ok(s)
}

impl Segment {
    /// Gets a file ready to continue. Only for files of this device. Whatever cannot be read
    /// at the end is set aside, never just erased.
    pub fn writer(&self, path: &Path, problems: &mut Vec<String>, name: &str) -> Result<Option<Writer>> {
        if self.healthy == 0 {
            // Not even the header was finished.
            std::fs::remove_file(path)?;
            return Ok(None);
        }
        if self.tail == Tail::Broken {
            let copy = path.with_extension("damaged");
            std::fs::copy(path, &copy)?;
            problems.push(format!("{name}: the unreadable end was set aside in {}", copy.display()));
        }
        let mut file = File::options().write(true).open(path)?;
        if self.tail != Tail::Clean {
            file.set_len(self.healthy)?;
            file.sync_all()?;
        }
        file.seek(SeekFrom::End(0))?;
        Ok(Some(Writer { file, context: self.context.clone(), previous: self.previous, size: self.healthy }))
    }
}

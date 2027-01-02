//! Files that are text already: only the encoding and the escapes change.

use crate::encoding::Decoded;
use crate::input::Res;
use crate::markup::entities;
use crate::out::Out;
use std::io::Read;

pub fn text(from: Box<dyn Read + '_>, kind: &str, out: &mut Out) -> Res<()> {
    let json = kind.ends_with("json");
    let xml = kind.ends_with("xml");
    let mut from = Decoded::new(from, None);
    let (mut buf, mut clean, mut more) = (String::new(), String::new(), true);
    while more {
        more = from.more(&mut buf)?;
        // What may continue in the next piece waits for it.
        let mut end = buf.len();
        if more {
            let start = buf.floor_char_boundary(end.saturating_sub(12));
            if let Some(i) = buf[start..].find(if json { '\\' } else { '&' }).filter(|_| json || xml) {
                end = start + i;
                // An escape may have started just before.
                while json && buf[..end].ends_with('\\') {
                    end -= 1;
                }
            }
            end -= buf[..end].ends_with('\r') as usize;
        }
        clean.clear();
        if json {
            unescape(&buf[..end], &mut clean);
        } else if xml {
            entities(&buf[..end], false, &mut clean);
        }
        out.raw(if json || xml { &clean } else { &buf[..end] })?;
        buf.drain(..end);
    }
    Ok(())
}

/// JSON may write its letters as `\u00e9`, which nobody would find.
fn unescape(text: &str, out: &mut String) {
    let mut rest = text;
    let code = |s: &str| {
        let h = s.strip_prefix("\\u")?.get(..4).filter(|h| h.bytes().all(|b| b.is_ascii_hexdigit()))?;
        u16::from_str_radix(h, 16).ok().filter(|n| *n >= 0x80)
    };
    while let Some(i) = crate::input::find(rest.as_bytes(), b"\\") {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let first = code(rest);
        let second = first.and_then(|_| code(&rest[6..]));
        let pair = |a, b| char::decode_utf16([a, b]).next().and_then(|c| c.ok());
        if let Some(c) = first.and_then(|a| char::from_u32(a as u32)).filter(|c| !c.is_control()) {
            out.push(c);
            rest = &rest[6..];
        } else if let Some(c) = first.zip(second).and_then(|(a, b)| pair(a, b)) {
            out.push(c);
            rest = &rest[12..];
        } else {
            let n = rest.chars().take(2).map(char::len_utf8).sum();
            out.push_str(&rest[..n]);
            rest = &rest[n..];
        }
    }
    out.push_str(rest);
}

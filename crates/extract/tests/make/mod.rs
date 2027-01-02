//! Makes small files of each kind, so that none has to be kept here.

/// Deflate with fixed codes, and the repeats that are near.
pub fn deflate(data: &[u8]) -> Vec<u8> {
    let (mut out, mut bits, mut held) = (Vec::new(), 0u64, 0);
    let mut put = |v: u32, n: u32| {
        bits |= (v as u64) << held;
        held += n;
        while held >= 8 {
            out.push(bits as u8);
            bits >>= 8;
            held -= 8;
        }
    };
    let code = |s: u32| {
        let (c, n) = match s {
            0..144 => (0x30 + s, 8),
            144..256 => (0x190 + s - 144, 9),
            256..280 => (s - 256, 7),
            _ => (0xc0 + s - 280, 8),
        };
        (c.reverse_bits() >> (32 - n), n)
    };
    put(1, 1);
    put(1, 2);
    let mut last = std::collections::HashMap::new();
    let mut i = 0;
    while i < data.len() {
        let mut length = 0;
        if let Some(key) = data.get(i..i + 3) {
            if let Some(from) = last.insert(key, i).filter(|f| i - f <= 4096) {
                while length < 258 && data.get(i + length) == data.get(from + length) && i + length < data.len() {
                    length += 1;
                }
                let distance = (i - from - 1) as u32;
                // Only the lengths that need no search: 3 to 10, and 258.
                length = if length >= 258 { 258 } else { length.min(10) };
                let (c, n) = code(if length == 258 { 285 } else { 254 + length as u32 });
                put(c, n);
                let (symbol, extra) = match distance {
                    0..4 => (distance, 0),
                    d => {
                        let top = d.ilog2();
                        (top * 2 + (d >> (top - 1) & 1), top - 1)
                    }
                };
                put(symbol.reverse_bits() >> 27, 5);
                put(distance & ((1 << extra) - 1), extra);
            }
        }
        if length == 0 {
            let (c, n) = code(data[i] as u32);
            put(c, n);
            length = 1;
        }
        i += length;
    }
    let (c, n) = code(256);
    put(c, n);
    put(0, 7);
    out
}

pub fn zlib(data: &[u8]) -> Vec<u8> {
    [&[0x78, 0x9c][..], &deflate(data), &[0; 4]].concat()
}

#[derive(Clone, Copy, PartialEq)]
pub enum Zip {
    Stored,
    Packed,
    /// The sizes come after the data, as in a file written to a pipe.
    Later,
    /// Sizes and places in 64 bits.
    Big,
}

pub fn zip(files: &[(&str, &[u8])], how: Zip) -> Vec<u8> {
    let (mut out, mut index) = (Vec::new(), Vec::new());
    let w = |v: &mut Vec<u8>, n: usize| v.extend((n as u16).to_le_bytes());
    let d = |v: &mut Vec<u8>, n: usize| v.extend((n as u32).to_le_bytes());
    for (name, data) in files {
        // This one goes as it is, so that the type of the file is in clear.
        let stored = how == Zip::Stored || *name == "mimetype";
        let packed = if stored { data.to_vec() } else { deflate(data) };
        let (method, flags) = (if stored { 0 } else { 8 }, if how == Zip::Later { 8 } else { 0 });
        let place = out.len();
        out.extend(b"PK\x03\x04");
        [45, flags, method, 0, 0].iter().for_each(|n| w(&mut out, *n));
        d(&mut out, 0);
        d(&mut out, if how == Zip::Later { 0 } else { packed.len() });
        d(&mut out, if how == Zip::Later { 0 } else { data.len() });
        w(&mut out, name.len());
        w(&mut out, 0);
        out.extend(name.as_bytes());
        out.extend(&packed);
        if how == Zip::Later {
            out.extend(b"PK\x07\x08");
            [0, packed.len(), data.len()].iter().for_each(|n| d(&mut out, *n));
        }
        let big = how == Zip::Big;
        let size = |n: usize| if big { u32::MAX as usize } else { n };
        index.extend(b"PK\x01\x02");
        [45, 45, flags, method, 0, 0].iter().for_each(|n| w(&mut index, *n));
        [0, size(packed.len()), size(data.len())].iter().for_each(|n| d(&mut index, *n));
        [name.len(), if big { 28 } else { 0 }, 0, 0, 0].iter().for_each(|n| w(&mut index, *n));
        d(&mut index, 0);
        d(&mut index, size(place));
        index.extend(name.as_bytes());
        if big {
            w(&mut index, 1);
            w(&mut index, 24);
            [data.len(), packed.len(), place].iter().for_each(|n| index.extend((*n as u64).to_le_bytes()));
        }
    }
    let (place, size) = (out.len(), index.len());
    out.extend(index);
    if how == Zip::Big {
        let end = out.len() as u64;
        out.extend(b"PK\x06\x06");
        out.extend(44u64.to_le_bytes());
        [45, 45].iter().for_each(|n| w(&mut out, *n));
        [0, 0].iter().for_each(|n| d(&mut out, *n));
        [files.len(), files.len(), size, place].iter().for_each(|n| out.extend((*n as u64).to_le_bytes()));
        out.extend(b"PK\x06\x07");
        d(&mut out, 0);
        out.extend(end.to_le_bytes());
        d(&mut out, 1);
    }
    let big = how == Zip::Big;
    out.extend(b"PK\x05\x06");
    [0, 0, files.len(), files.len()].iter().for_each(|n| w(&mut out, *n));
    d(&mut out, if big { u32::MAX as usize } else { size });
    d(&mut out, if big { u32::MAX as usize } else { place });
    w(&mut out, 0);
    out
}

/// The container of the old Office files, with small streams where they are small.
pub fn ole(files: &[(&str, Vec<u8>)]) -> Vec<u8> {
    const END: u32 = 0xffff_fffe;
    let mut table: Vec<u32> = Vec::new();
    let mut body: Vec<u8> = Vec::new();
    let mut add = |data: &[u8], table: &mut Vec<u32>| -> u32 {
        if data.is_empty() {
            return END;
        }
        let first = table.len() as u32;
        let n = data.len().div_ceil(512) as u32;
        table.extend((1..=n).map(|i| if i == n { END } else { first + i }));
        body.extend(data);
        body.resize(table.len() * 512, 0);
        first
    };
    let (mut small, mut small_table): (Vec<u8>, Vec<u32>) = (Vec::new(), Vec::new());
    let mut starts = Vec::new();
    for (_, data) in files {
        if data.len() >= 4096 {
            starts.push(add(data, &mut table));
        } else {
            let first = small_table.len() as u32;
            let n = data.len().div_ceil(64) as u32;
            small_table.extend((1..=n).map(|i| if i == n { END } else { first + i }));
            small.extend(data);
            small.resize(small_table.len() * 64, 0);
            starts.push(if n == 0 { END } else { first });
        }
    }
    let root = add(&small, &mut table);
    let small_table: Vec<u8> = small_table.iter().flat_map(|n| n.to_le_bytes()).collect();
    let mut padded = small_table.clone();
    padded.resize(small_table.len().div_ceil(512) * 512, 0xff);
    let small_first = add(&padded, &mut table);
    let mut folder = Vec::new();
    let mut entry = |name: &str, kind: u8, start: u32, size: usize| {
        let mut e = vec![0u8; 128];
        for (i, c) in name.encode_utf16().enumerate() {
            e[i * 2..i * 2 + 2].copy_from_slice(&c.to_le_bytes());
        }
        e[64] = (name.encode_utf16().count() * 2 + 2) as u8;
        e[66] = kind;
        e[68..80].fill(0xff);
        e[116..120].copy_from_slice(&start.to_le_bytes());
        e[120..124].copy_from_slice(&(size as u32).to_le_bytes());
        folder.extend(e);
    };
    entry("Root Entry", 5, root, small.len());
    for ((name, data), start) in files.iter().zip(starts) {
        entry(name, 2, start, data.len());
    }
    let folder_first = add(&folder, &mut table);
    let sectors = (1..).find(|n| n * 128 >= table.len() + n).unwrap();
    let first = table.len() as u32;
    table.extend((0..sectors).map(|_| 0xffff_fffdu32));
    table.resize(sectors * 128, 0xffff_ffff);
    let mut out = vec![0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1];
    out.resize(24, 0);
    [0x3eu16, 3, 0xfffe, 9, 6].iter().for_each(|n| out.extend(n.to_le_bytes()));
    out.resize(44, 0);
    let (small_sectors, none) = ((padded.len() / 512) as u32, END);
    for n in [sectors as u32, folder_first, 0, 4096, small_first, small_sectors, none, 0] {
        out.extend(n.to_le_bytes());
    }
    (0..109).for_each(|i| {
        let n = if i < sectors { first + i as u32 } else { u32::MAX };
        out.extend(n.to_le_bytes())
    });
    out.extend(body);
    out.extend(table.iter().flat_map(|n| n.to_le_bytes()));
    out
}

/// A PDF from its objects, numbered from 1. The first is the root.
pub fn pdf(objects: &[Vec<u8>], trailer: &str) -> Vec<u8> {
    let mut out = b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let mut places = Vec::new();
    for (i, o) in objects.iter().enumerate() {
        places.push(out.len());
        out.extend(format!("{} 0 obj\n", i + 1).bytes());
        out.extend(o);
        out.extend(b"\nendobj\n");
    }
    let start = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).bytes());
    places.iter().for_each(|p| out.extend(format!("{p:010} 00000 n \n").bytes()));
    let size = objects.len() + 1;
    out.extend(format!("trailer\n<< /Size {size} /Root 1 0 R {trailer} >>\nstartxref\n{start}\n%%EOF\n").bytes());
    out
}

pub fn stream(dict: &str, data: &[u8]) -> Vec<u8> {
    let mut out = format!("<< {dict} /Length {} >>\nstream\n", data.len()).into_bytes();
    out.extend(data);
    out.extend(b"\nendstream");
    out
}

/// One page for each text of operators, with the same fonts.
pub fn pages(contents: &[&[u8]], fonts: &str, others: &[Vec<u8>]) -> Vec<u8> {
    let first = 3 + others.len();
    let kids: String = (0..contents.len()).map(|i| format!("{} 0 R ", first + i * 2)).collect();
    let mut all = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        format!("<< /Type /Pages /Kids [ {kids}] /Count {} /Resources << {fonts} >> >>", contents.len()).into_bytes(),
    ];
    all.extend(others.iter().cloned());
    for (i, c) in contents.iter().enumerate() {
        let contents = first + i * 2 + 1;
        all.push(format!("<< /Type /Page /Parent 2 0 R /Contents {contents} 0 R >>").into_bytes());
        all.push(stream("/Filter /FlateDecode", &zlib(c)));
    }
    pdf(&all, "")
}

/// A record of the old Excel.
pub fn biff(id: u16, data: &[u8]) -> Vec<u8> {
    [&id.to_le_bytes()[..], &(data.len() as u16).to_le_bytes(), data].concat()
}

pub fn wide(s: &str) -> Vec<u8> {
    s.encode_utf16().flat_map(|c| c.to_le_bytes()).collect()
}

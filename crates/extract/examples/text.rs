//! Shows what is read from a file: `cargo run --release -p paios-extract --example text FILE [LIMIT]`.

use std::io::{Read, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let path = args.next().ok_or("which file?")?;
    let limit = args.next().map_or(Ok(usize::MAX), |n| n.parse())?;
    let mut file = std::fs::File::open(&path)?;
    let mut head = Vec::new();
    (&mut file).take(paios_extract::HEAD as u64).read_to_end(&mut head)?;
    let kind = paios_extract::kind(&head, &path);
    let (mut size, start) = (0, std::time::Instant::now());
    let result = paios_extract::text(&mut file, kind, &path, limit, &mut |s| {
        size += s.len();
        let _ = std::io::stdout().write_all(s.as_bytes());
    });
    eprintln!("\n{kind}: {size} bytes in {:?}, {result:?}", start.elapsed());
    Ok(())
}

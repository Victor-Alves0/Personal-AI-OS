//! The private channel between programs of the same person.
//!
//! Linux and macOS use a local socket inside a folder only the person can
//! open. Elsewhere, a port on this machine and a secret kept in such a folder.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// A longer message is refused.
pub const MAX_MESSAGE: u64 = 64 * 1024 * 1024;
const PATIENCE: Duration = Duration::from_secs(60);

pub trait Stream: Read + Write + Send {}
impl<T: Read + Write + Send> Stream for T {}

/// One line each way.
pub struct Connection(BufReader<Box<dyn Stream>>);

impl Connection {
    fn new(s: impl Stream + 'static) -> Self {
        Connection(BufReader::new(Box::new(s)))
    }

    pub fn send(&mut self, line: &str) -> io::Result<()> {
        debug_assert!(!line.contains('\n'));
        let s = self.0.get_mut();
        s.write_all(line.as_bytes())?;
        s.write_all(b"\n")?;
        s.flush()
    }

    /// Nothing means the other side is gone.
    pub fn receive(&mut self) -> io::Result<Option<String>> {
        let mut line = String::new();
        let n = (&mut self.0).take(MAX_MESSAGE).read_line(&mut line)?;
        if line.pop() == Some('\n') {
            return Ok(Some(line));
        }
        if n == 0 { Ok(None) } else { Err(io::Error::other("message cut short or too long")) }
    }
}

pub enum Listener {
    #[cfg(unix)]
    Socket(std::os::unix::net::UnixListener, PathBuf),
    Port(TcpListener, String, PathBuf),
}

impl Listener {
    /// `dir` must be private to the person.
    pub fn bind(dir: &Path, random: fn(&mut [u8]) -> io::Result<()>) -> io::Result<Listener> {
        #[cfg(unix)]
        {
            let path = dir.join("channel");
            // The caller holds the vault's lock, so an old socket is garbage.
            let _ = std::fs::remove_file(&path);
            match std::os::unix::net::UnixListener::bind(&path) {
                Ok(l) => return Ok(Listener::Socket(l, path)),
                // The path of a socket has a limit near 100 bytes, which a
                // long home folder may exceed.
                Err(e) if e.kind() == io::ErrorKind::InvalidInput => {}
                Err(e) => return Err(e),
            }
        }
        Self::bind_port(dir, random)
    }

    pub fn bind_port(dir: &Path, random: fn(&mut [u8]) -> io::Result<()>) -> io::Result<Listener> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let mut secret = [0; 32];
        random(&mut secret)?;
        let secret: String = secret.iter().map(|b| format!("{b:02x}")).collect();
        let path = dir.join("port");
        let mut o = std::fs::File::options();
        o.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
        o.open(&path)?.write_all(format!("{} {secret}", listener.local_addr()?.port()).as_bytes())?;
        Ok(Listener::Port(listener, secret, path))
    }

    /// Waits for the next client. Nothing means it did not prove itself.
    pub fn accept(&self) -> io::Result<Option<Connection>> {
        match self {
            #[cfg(unix)]
            Listener::Socket(l, _) => {
                let (s, _) = l.accept()?;
                s.set_read_timeout(Some(PATIENCE))?;
                s.set_write_timeout(Some(PATIENCE))?;
                Ok(Some(Connection::new(s)))
            }
            Listener::Port(l, secret, _) => {
                let (s, _) = l.accept()?;
                // Whoever has the secret sends it at once. A stranger must not
                // hold up the others.
                s.set_read_timeout(Some(Duration::from_secs(2)))?;
                s.set_write_timeout(Some(PATIENCE))?;
                s.set_nodelay(true)?;
                let mut first = vec![0; secret.len() + 1];
                if (&s).read_exact(&mut first).is_err() || !same(&first[..secret.len()], secret.as_bytes()) {
                    return Ok(None);
                }
                s.set_read_timeout(Some(PATIENCE))?;
                Ok(Some(Connection::new(s)))
            }
        }
    }
}

impl Listener {
    /// Stops being found by new clients.
    pub fn remove(&self) {
        let _ = std::fs::remove_file(match self {
            #[cfg(unix)]
            Listener::Socket(_, p) => p,
            Listener::Port(_, _, p) => p,
        });
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.remove();
    }
}

/// Compares without revealing where the difference is.
pub fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0, |n, (x, y)| std::hint::black_box(n | (x ^ y))) == 0
}

/// Nothing means that nobody is listening.
pub fn connect(dir: &Path) -> io::Result<Option<Connection>> {
    #[cfg(unix)]
    {
        use io::ErrorKind::{ConnectionRefused, InvalidInput, NotFound};
        match std::os::unix::net::UnixStream::connect(dir.join("channel")) {
            Ok(s) => return Ok(Some(Connection::new(s))),
            Err(e) if matches!(e.kind(), NotFound | ConnectionRefused | InvalidInput) => {}
            Err(e) => return Err(e),
        }
    }
    connect_port(dir)
}

pub fn connect_port(dir: &Path) -> io::Result<Option<Connection>> {
    let Ok(text) = std::fs::read_to_string(dir.join("port")) else { return Ok(None) };
    let Some((port, secret)) = text.split_once(' ') else { return Ok(None) };
    let Ok(port) = port.parse::<u16>() else { return Ok(None) };
    let Ok(s) = TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, port).into(), Duration::from_secs(5)) else {
        return Ok(None);
    };
    s.set_nodelay(true)?;
    let mut c = Connection::new(s);
    c.send(secret)?;
    Ok(Some(c))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn talk(listener: Listener, connect: fn(&Path) -> io::Result<Option<Connection>>, dir: &Path) {
        std::thread::scope(|s| {
            s.spawn(|| {
                let mut c = loop {
                    if let Some(c) = listener.accept().unwrap() {
                        break c;
                    }
                };
                assert_eq!(c.receive().unwrap().unwrap(), "olá 日本");
                c.send("ok").unwrap();
                assert!(c.receive().unwrap().is_none());
            });
            let mut c = connect(dir).unwrap().unwrap();
            c.send("olá 日本").unwrap();
            assert_eq!(c.receive().unwrap().unwrap(), "ok");
        });
        drop(listener);
        assert!(connect(dir).unwrap().is_none());
    }

    #[test]
    fn both_kinds_work_and_strangers_are_refused() {
        let dir = std::env::temp_dir().join(format!("paios-ch-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        talk(Listener::bind(&dir, crate::random).unwrap(), connect, &dir);

        let l = Listener::bind_port(&dir, crate::random).unwrap();
        let text = std::fs::read_to_string(dir.join("port")).unwrap();
        let port: u16 = text.split(' ').next().unwrap().parse().unwrap();
        let mut stranger = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        stranger.write_all(format!("{}\n", "0".repeat(64)).as_bytes()).unwrap();
        assert!(l.accept().unwrap().is_none());
        talk(l, connect_port, &dir);

        // Too long for a socket.
        let long = dir.join("x".repeat(120));
        std::fs::create_dir_all(&long).unwrap();
        talk(Listener::bind(&long, crate::random).unwrap(), connect, &long);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

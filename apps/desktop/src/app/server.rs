//! A small web server for the page of the app. It only answers this computer.

use std::collections::BTreeMap;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::thread;
use std::time::Duration;

use serde::Serialize;

/// Most bytes of a request that are read before its content.
const LONGEST: u64 = 16_384;

/// Most bytes of the content of a request.
const LARGEST: u64 = 4 << 20;

/// How long the server waits for the next request.
const PATIENCE: Duration = Duration::from_secs(10);

/// The header that only the page of the app sends. Pages of others would need a permission for it, which the
/// server never gives.
const OWN_HEADER: &str = "x-aimport";

/// What the page may load: only what is from the server itself, and the icons that are in its styles.
const POLICY: &str = "default-src 'self'; img-src 'self' data:; frame-ancestors 'none'; base-uri 'none'; form-action 'none'";

/// A request of a browser.
#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    /// Its method.
    pub method: String,
    /// Its path without the part after the question mark.
    pub path: String,
    /// The numbers after the question mark.
    numbers: BTreeMap<String, f64>,
    /// Whether the page of the app sent it.
    pub is_from_page: bool,
    /// Its content.
    pub content: Vec<u8>,
}

impl Request {
    /// Reads a request, unless it is damaged or for another host.
    fn read(stream: &mut impl BufRead, port: u16) -> Option<Self> {
        let mut lines = stream.take(LONGEST).lines();
        let first = lines.next()?.ok()?;
        let mut words = first.split(' ');
        let (method, target) = (words.next()?, words.next()?);
        let mut headers = BTreeMap::new();
        loop {
            let line = lines.next()?.ok()?;
            if line.is_empty() {
                break;
            }
            let (name, value) = line.split_once(':')?;
            headers.insert(name.to_ascii_lowercase(), value.trim().to_owned());
        }
        let length = headers.get("content-length");
        let length: u64 = length.map_or(Some(0), |length| length.parse().ok())?;
        let is_short = length <= LARGEST && !headers.contains_key("transfer-encoding");
        let mut content = vec![0; if is_short { length as usize } else { 0 }];
        stream.read_exact(&mut content).ok()?;
        let hosts = ["127.0.0.1", "localhost"].map(|host| format!("{host}:{port}"));
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        let pairs = query.split('&').filter_map(|pair| pair.split_once('='));
        let numbers = pairs.filter_map(|(name, value)| {
            let number = value.parse().ok().filter(|it: &f64| it.is_finite())?;
            Some((name.to_owned(), number))
        });
        let is_valid = is_short && hosts.contains(headers.get("host")?);
        is_valid.then(|| Self {
            method: method.to_owned(),
            path: path.to_owned(),
            numbers: numbers.collect(),
            is_from_page: headers.contains_key(OWN_HEADER),
            content,
        })
    }

    /// Builds a request of the page, for tests.
    #[cfg(test)]
    pub fn for_page(target: &str, content: &[u8]) -> Self {
        let head = format!(
            "POST {target} HTTP/1.1\r\nHost: localhost:80\r\nX-Aimport: 1\r\nContent-Length: {}\r\n\r\n",
            content.len()
        );
        let text = [head.as_bytes(), content].concat();
        Self::read(&mut text.as_slice(), 80).expect("the request is valid")
    }

    /// Returns a number after the question mark.
    pub fn number(&self, name: &str) -> Option<f64> {
        self.numbers.get(name).copied()
    }
}

/// The answer to a request.
pub struct Answer {
    /// Its number and what that means.
    status: &'static str,
    /// The type of its content.
    kind: &'static str,
    /// Its content.
    content: Vec<u8>,
}

impl Answer {
    /// Sends a file of the page.
    pub fn file(kind: &'static str, content: &[u8]) -> Self {
        Self {
            status: "200 OK",
            kind,
            content: content.to_vec(),
        }
    }

    /// Sends data.
    pub fn json(data: &impl Serialize) -> Self {
        match serde_json::to_vec(data) {
            Ok(content) => Self {
                status: "200 OK",
                kind: "application/json",
                content,
            },
            Err(error) => Self::error(&error.to_string()),
        }
    }

    /// Sends data or what went wrong.
    pub fn result(data: Result<impl Serialize, String>) -> Self {
        data.map_or_else(|message| Self::error(&message), |data| Self::json(&data))
    }

    /// Says what went wrong.
    pub fn error(message: &str) -> Self {
        let content = serde_json::json!({ "error": message });
        Self {
            status: "500 Internal Server Error",
            kind: "application/json",
            content: content.to_string().into_bytes(),
        }
    }

    /// Says that there is nothing.
    pub fn missing() -> Self {
        Self::error("there is nothing here").with_status("404 Not Found")
    }

    /// Changes the number.
    pub fn with_status(self, status: &'static str) -> Self {
        Self { status, ..self }
    }

    /// Writes it at once.
    fn write(&self, stream: &mut impl Write) -> io::Result<()> {
        let mut all = Vec::with_capacity(self.content.len() + 512);
        write!(
            all,
            "HTTP/1.1 {}\r\nContent-Type: {}; charset=utf-8\r\nContent-Length: {}\r\n\
             Content-Security-Policy: {POLICY}\r\nX-Content-Type-Options: nosniff\r\n\
             Cache-Control: no-store\r\n\r\n",
            self.status,
            self.kind,
            self.content.len()
        )?;
        all.extend_from_slice(&self.content);
        stream.write_all(&all)
    }
}

/// Opens the chosen port, or else the usual one or any free one.
pub fn listen(chosen: Option<u16>, usual: u16) -> Result<TcpListener, String> {
    let open = |port| TcpListener::bind((Ipv4Addr::LOCALHOST, port));
    let listener = match chosen {
        Some(port) => open(port),
        None => open(usual).or_else(|_| open(0)),
    };
    let port = chosen.unwrap_or(usual);
    listener.map_err(|error| format!("the port {port} cannot be used: {error}"))
}

/// Answers requests from this computer until the program ends. It says the address of the page as soon as
/// that can be opened.
pub fn serve(
    listener: TcpListener,
    started: impl FnOnce(&str),
    answer: impl Fn(&Request) -> Answer + Sync,
) -> Result<String, String> {
    let address = listener.local_addr();
    let port = address.map_err(|error| error.to_string())?.port();
    started(&format!("http://127.0.0.1:{port}"));
    thread::scope(|scope| {
        for stream in listener.incoming().flatten() {
            let answer = &answer;
            scope.spawn(move || _ = talk(stream, port, answer));
        }
    });
    Ok(String::new())
}

/// Answers the requests of a connection until it ends or sends something else.
fn talk(mut stream: TcpStream, port: u16, answer: &impl Fn(&Request) -> Answer) -> io::Result<()> {
    stream.set_read_timeout(Some(PATIENCE))?;
    stream.set_nodelay(true)?;
    let mut reader = BufReader::new(stream.try_clone()?);
    while !reader.fill_buf()?.is_empty() {
        let Some(request) = Request::read(&mut reader, port) else {
            let refusal = Answer::error("this is no request for the app");
            return refusal.with_status("400 Bad Request").write(&mut stream);
        };
        answer(&request).write(&mut stream)?;
    }
    Ok(())
}

/// Tests for the server.
#[cfg(test)]
mod tests {
    use super::*;

    /// A port that is taken is only exchanged for a free one if nobody has chosen it.
    #[test]
    fn taken_ports_are_exchanged() {
        let port = |listener: &TcpListener| listener.local_addr().expect("it is open").port();
        let first = listen(Some(0), 0).expect("there is a free port");
        let taken = port(&first);
        assert!(listen(Some(taken), 0).is_err());
        let second = listen(None, taken).expect("there is a free port");
        assert_ne!(port(&second), taken);
    }

    /// Reads a request with some headers.
    fn read(first: &str, headers: &str) -> Option<Request> {
        let text = format!("{first} HTTP/1.1\r\n{headers}\r\n\r\nabc");
        Request::read(&mut text.as_bytes(), 80)
    }

    /// Only requests for this computer are answered, so no other page can use its own name for it.
    #[test]
    fn other_hosts_are_refused() {
        assert!(read("GET /", "Host: 127.0.0.1:80").is_some());
        assert!(read("GET /", "host: localhost:80").is_some());
        for headers in ["Host: example.com:80", "Host: 127.0.0.1:81", "Accept: */*"] {
            assert_eq!(read("GET /", headers), None, "{headers}");
        }
    }

    /// The content is as long as the request says, and too much of it is refused.
    #[test]
    fn contents_are_read() {
        let read = |length| {
            read(
                "POST /",
                &format!("Host: localhost:80\r\nContent-Length: {length}"),
            )
        };
        assert_eq!(read("2").map(|it| it.content), Some(b"ab".to_vec()));
        for length in ["4", "-1", "x", "99999999999999"] {
            assert_eq!(read(length), None, "{length}");
        }
    }

    /// The path, the numbers and the own header are read, and anything else is ignored.
    #[test]
    fn requests_are_read() {
        let request = read(
            "POST /api/install?id=12&life=0.5&time=NaN&x&name=a",
            "Host: localhost:80\r\nX-Aimport: 1",
        );
        let request = request.expect("the request is valid");
        assert_eq!(request.method, "POST");
        assert_eq!(request.path, "/api/install");
        assert_eq!(request.number("id"), Some(12.0));
        assert_eq!(request.number("life"), Some(0.5));
        assert_eq!(request.number("time"), None);
        assert_eq!(request.number("name"), None);
        assert!(request.is_from_page);
        let other = read("GET /", "Host: localhost:80").expect("the request is valid");
        assert!(!other.is_from_page);
    }
}

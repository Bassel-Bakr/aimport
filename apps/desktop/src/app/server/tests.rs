//! Tests for the server.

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

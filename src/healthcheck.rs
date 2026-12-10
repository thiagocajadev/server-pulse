//! `server-pulse --healthcheck`: the container's health check, with no shell or curl in the image.
//! Server only.

use std::{
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpStream},
    time::Duration,
};

/// Longest the check waits to connect, send or read.
const TIMEOUT: Duration = Duration::from_secs(3);
const REQUEST: &[u8] = b"GET /api/health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n";

/// Asks the server on this machine for /api/health. Healthy means it answered:
/// 200 with a reading, or 503 while the first reading is still on its way.
pub fn is_healthy(addr: SocketAddr) -> bool {
    // why: the server listens on 0.0.0.0 in the container, which is not an address to connect to
    let target = if addr.ip().is_unspecified() {
        SocketAddr::from((Ipv4Addr::LOCALHOST, addr.port()))
    } else {
        addr
    };
    let Ok(mut stream) = TcpStream::connect_timeout(&target, TIMEOUT) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(TIMEOUT));
    let _ = stream.set_write_timeout(Some(TIMEOUT));
    let mut status_line = [0u8; 12];
    if stream.write_all(REQUEST).is_err() || stream.read_exact(&mut status_line).is_err() {
        return false;
    }
    &status_line == b"HTTP/1.1 200" || &status_line == b"HTTP/1.1 503"
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{net::TcpListener, thread};

    /// A one-shot server that answers with `status_line` and returns its address.
    fn answer_once(status_line: &'static str) -> SocketAddr {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let addr = listener.local_addr().unwrap();
        thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0u8; REQUEST.len()];
            stream.read_exact(&mut request).unwrap();
            stream
                .write_all(format!("{status_line}\r\ncontent-length: 0\r\n\r\n").as_bytes())
                .unwrap();
        });
        addr
    }

    #[test]
    fn test_200_and_503_are_healthy() {
        assert!(is_healthy(answer_once("HTTP/1.1 200 OK")));
        assert!(is_healthy(answer_once("HTTP/1.1 503 Service Unavailable")));
    }

    #[test]
    fn test_500_is_not_healthy() {
        assert!(!is_healthy(answer_once(
            "HTTP/1.1 500 Internal Server Error"
        )));
    }

    #[test]
    fn test_nobody_listening_is_not_healthy() {
        let addr = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .unwrap()
            .local_addr()
            .unwrap();
        // The listener is dropped, so nothing answers on that port.
        assert!(!is_healthy(addr));
    }
}

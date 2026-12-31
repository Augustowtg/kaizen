//! Comunicação com outros apps. Por enquanto só sobe um servidor local e isolado.
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;

/// Porta combinada para o Terra falar com outros apps.
pub const PORT: u16 = 9981;

/// Sobe o servidor em segundo plano, só em localhost. Não compartilha estado do app.
pub fn start() -> std::io::Result<()> {
    start_on(PORT)
}

pub fn start_on(port: u16) -> std::io::Result<()> {
    let listener = TcpListener::bind(("127.0.0.1", port))?;
    thread::Builder::new().name("terra-api".into()).spawn(move || serve(listener))?;
    Ok(())
}

fn serve(listener: TcpListener) {
    for stream in listener.incoming().flatten() {
        let _ = reply(stream);
    }
}

fn reply(mut stream: TcpStream) -> std::io::Result<()> {
    let mut buf = [0u8; 1024];
    let _ = stream.read(&mut buf);
    let body = "terra-api";
    write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpStream;
    use std::time::Duration;

    #[test]
    fn sobe_isolado_e_responde() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        thread::spawn(move || serve(listener));
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        stream.write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n").unwrap();
        let mut body = String::new();
        stream.read_to_string(&mut body).unwrap();
        assert!(body.contains("terra-api"));
    }
}

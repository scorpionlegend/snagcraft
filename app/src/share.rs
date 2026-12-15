use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// A tiny localhost HTTP server serving one PNG (the local "Share Link").
pub struct ShareServer {
    pub url: String,
    stop: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl ShareServer {
    pub fn start(png: Vec<u8>, title: &str) -> Result<ShareServer, String> {
        let listener = TcpListener::bind("127.0.0.1:0")
            .map_err(|e| format!("could not start the share server: {e}"))?;
        listener
            .set_nonblocking(true)
            .map_err(|e| format!("could not configure the share server: {e}"))?;
        let port = listener
            .local_addr()
            .map_err(|e| e.to_string())?
            .port();
        let stop = Arc::new(AtomicBool::new(false));
        let stop_thread = stop.clone();
        let title = title.to_string();
        let handle = std::thread::spawn(move || {
            while !stop_thread.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let png = png.clone();
                        let title = title.clone();
                        std::thread::spawn(move || serve_conn(&mut stream, &png, &title));
                    }
                    Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(60));
                    }
                    Err(_) => break,
                }
            }
        });
        Ok(ShareServer {
            url: format!("http://127.0.0.1:{port}/"),
            stop,
            handle: Some(handle),
        })
    }

    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

impl Drop for ShareServer {
    fn drop(&mut self) {
        self.stop();
    }
}

fn serve_conn(stream: &mut std::net::TcpStream, png: &[u8], title: &str) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let mut buf = [0u8; 2048];
    let n = stream.read(&mut buf).unwrap_or(0);
    let req = String::from_utf8_lossy(&buf[..n]);
    let path = req
        .split_whitespace()
        .nth(1)
        .unwrap_or("/")
        .split('?')
        .next()
        .unwrap_or("/")
        .to_string();

    let (status, content_type, body): (&str, &str, Vec<u8>) = if path == "/img.png" {
        ("200 OK", "image/png", png.to_vec())
    } else {
        let html = format!(
            "<!doctype html><html><head><title>{title}</title></head><body style=\"font-family:sans-serif;background:#111;color:#eee;text-align:center\">\
             <h2>{title}</h2><img src=\"/img.png\" style=\"max-width:96vw;height:auto\" alt=\"shared image\">\
             <p><a style=\"color:#8ab4ff\" href=\"/img.png\">Download PNG</a></p>\
             <p style=\"color:#888\">Served locally by SnagCraft on this machine.</p></body></html>"
        );
        ("200 OK", "text/html; charset=utf-8", html.into_bytes())
    };
    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(&body);
    let _ = stream.flush();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read as _;
    use std::io::Write as _;

    #[test]
    fn serves_png_and_page() {
        let png = vec![0x89, b'P', b'N', b'G', 1, 2, 3];
        let mut server = ShareServer::start(png.clone(), "Test shot").unwrap();
        let url = server.url.clone();
        let port: u16 = url.trim_end_matches('/').rsplit(':').next().unwrap().parse().unwrap();
        let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.write_all(b"GET /img.png HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        let mut resp = Vec::new();
        s.read_to_end(&mut resp).unwrap();
        assert!(resp.windows(3).any(|w| w == b"200"), "expected 200 response");
        assert!(resp.windows(png.len()).any(|w| w == png.as_slice()));
        server.stop();
    }
}

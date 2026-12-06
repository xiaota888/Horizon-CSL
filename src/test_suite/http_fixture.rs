// SPDX-License-Identifier: GPL-3.0-only
use std::{
    io::{self, Read},
    net::{SocketAddr, TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

const IO: Duration = Duration::from_secs(3);

pub struct Server<T> {
    stop: Arc<AtomicBool>,
    result: mpsc::Receiver<Result<Vec<T>, String>>,
    worker: Option<thread::JoinHandle<()>>,
}
impl<T: Send + 'static> Server<T> {
    pub fn start(
        expected: usize,
        mut reply: impl FnMut(usize, &mut TcpStream) -> T + Send + 'static,
    ) -> (SocketAddr, Self) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = listener.local_addr().unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let closing = stop.clone();
        let (tx, result) = mpsc::channel();
        let worker = thread::spawn(move || {
            let run = || -> Result<Vec<T>, String> {
                let mut requests = Vec::new();
                for index in 0..expected {
                    let deadline = Instant::now() + Duration::from_secs(10);
                    let mut stream = loop {
                        match listener.accept() {
                            Ok((s, _)) => break s,
                            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                                if closing.load(Ordering::Acquire) || Instant::now() >= deadline {
                                    return Err(format!(
                                        "{address}: received {index}/{expected}, waiting for request {}",
                                        index + 1
                                    ));
                                }
                                thread::park_timeout(Duration::from_millis(2));
                            }
                            Err(e) => {
                                return Err(format!("{address} accept {index}/{expected}: {e}"));
                            }
                        }
                    };
                    stream.set_nonblocking(false).unwrap();
                    stream.set_read_timeout(Some(IO)).unwrap();
                    stream.set_write_timeout(Some(IO)).unwrap();
                    requests.push(reply(index, &mut stream));
                }
                Ok(requests)
            };
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(run))
                .unwrap_or_else(|e| {
                    Err(format!(
                        "{address}: {}",
                        e.downcast_ref::<String>()
                            .map(String::as_str)
                            .or_else(|| e.downcast_ref::<&str>().copied())
                            .unwrap_or("fixture panic")
                    ))
                });
            drop(listener);
            let _ = tx.send(outcome);
        });
        (
            address,
            Self {
                stop,
                result,
                worker: Some(worker),
            },
        )
    }
}
impl<T> Server<T> {
    fn close(&mut self) -> Result<Vec<T>, String> {
        let worker = self.worker.take().expect("already closed");
        self.stop.store(true, Ordering::Release);
        worker.thread().unpark();
        let outcome = self
            .result
            .recv_timeout(IO * 3)
            .map_err(|e| format!("HTTP worker shutdown: {e}"))?;
        // Listener 和处理函数的 IO 均已结束。
        worker
            .join()
            .map_err(|_| "fixture worker panic".to_owned())?;
        outcome
    }
    pub fn join(mut self) -> Result<Vec<T>, String> {
        self.close()
    }
}
impl<T> Drop for Server<T> {
    fn drop(&mut self) {
        if self.worker.is_some() {
            let _ = self.close();
        }
    }
}

pub fn request(stream: &mut TcpStream) -> String {
    let deadline = Instant::now() + IO;
    let mut bytes = Vec::new();
    let mut buf = [0; 2048];
    loop {
        let remaining = deadline
            .checked_duration_since(Instant::now())
            .filter(|d| !d.is_zero())
            .expect("request deadline");
        stream.set_read_timeout(Some(remaining)).unwrap();
        let count = stream.read(&mut buf).expect("fixture read");
        assert!(count > 0, "early EOF after {} bytes", bytes.len());
        bytes.extend_from_slice(&buf[..count]);
        assert!(bytes.len() <= 65536, "fixture request exceeds 64 KiB");
        if let Some(end) = bytes.windows(4).position(|b| b == b"\r\n\r\n") {
            let headers = std::str::from_utf8(&bytes[..end]).unwrap();
            let length = headers
                .lines()
                .filter_map(|l| l.split_once(':'))
                .find(|(k, _)| k.eq_ignore_ascii_case("Content-Length"))
                .map(|(_, v)| v.trim().parse::<usize>().unwrap())
                .unwrap_or(0);
            if bytes.len() - end - 4 >= length {
                return String::from_utf8(bytes).unwrap();
            }
        }
    }
}

#[test]
fn missing_request_reports_count_and_releases_port() {
    let (addr, s) = Server::start(1, |_, _| ());
    assert!(s.join().unwrap_err().contains("received 0/1"));
    TcpListener::bind(addr).unwrap();
}
#[test]
fn early_eof_reports_error() {
    let (addr, s) = Server::start(1, |_, s| request(s));
    drop(TcpStream::connect_timeout(&addr, IO).unwrap());
    assert!(s.join().unwrap_err().contains("early EOF"));
}

//! One Cardinal per user: a second launch hands its files to the window already open and exits.
//!
//! The first instance listens on a loopback port and writes the port and a random token to `instance.json` in the
//! data folder; only a process that can read that file (the same user) can send it paths. A launch that finds a
//! live instance sends `{"token", "paths"}` as one JSON line and waits for `ok`; anything else (no file, a closed
//! port, a port another program took over, a wrong reply) makes it the first instance instead.

use std::hash::{BuildHasher, Hasher};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

const FILE: &str = "instance.json";
/// Longer than any path list a launch carries, so a stray client cannot make the listener buffer without end.
const MAX_REQUEST: u64 = 1 << 20;
const REPLY: &str = "ok";

#[derive(Serialize, Deserialize, Debug, PartialEq)]
struct Address {
    port: u16,
    token: String,
    pid: u32,
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
struct Request {
    token: String,
    paths: Vec<PathBuf>,
}

/// What a running instance received: files to open, or none to just come to the front.
pub type Paths = Vec<PathBuf>;

/// Hands `paths` to a running instance. `true` means it took them and this process should exit.
pub fn forward(dir: &Path, paths: &[PathBuf]) -> bool {
    let Some(address) = read_address(dir) else {
        return false;
    };
    let paths: Vec<PathBuf> = paths
        .iter()
        .map(|p| std::fs::canonicalize(p).unwrap_or_else(|_| p.clone()))
        .collect();
    allow_foreground(address.pid);
    send(address.port, &address.token, paths).is_some()
}

/// Becomes the instance others forward to; each request is sent on `sender`. `false` if nothing listens.
pub fn listen(dir: &Path, sender: async_channel::Sender<Paths>) -> bool {
    listen_inner(dir, sender).is_some()
}

fn listen_inner(dir: &Path, sender: async_channel::Sender<Paths>) -> Option<()> {
    let listener = TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0))).ok()?;
    let address = Address {
        port: listener.local_addr().ok()?.port(),
        token: token(),
        pid: std::process::id(),
    };
    write_address(dir, &address)?;
    let token = address.token;
    std::thread::Builder::new()
        .name("cardinal-instance".into())
        .spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { continue };
                if let Some(paths) = serve(stream, &token) {
                    if sender.send_blocking(paths).is_err() {
                        return;
                    }
                }
            }
        })
        .ok()?;
    Some(())
}

/// Removes `instance.json` if it still names this process, so the next launch does not try a dead port first.
pub fn forget(dir: &Path) {
    if read_address(dir).is_some_and(|a| a.pid == std::process::id()) {
        // A file left behind only costs the next launch one refused connection.
        std::fs::remove_file(dir.join(FILE)).ok();
    }
}

/// The paths a platform "open these URLs" event names, skipping anything that is not a local file.
pub fn paths_from_urls(urls: &[String]) -> Paths {
    urls.iter()
        .filter_map(|url| url.strip_prefix("file://"))
        .map(|rest| {
            PathBuf::from(percent_decode(
                rest.strip_prefix("localhost").unwrap_or(rest),
            ))
        })
        .collect()
}

fn send(port: u16, token: &str, paths: Vec<PathBuf>) -> Option<()> {
    let timeout = Duration::from_millis(1500);
    let mut stream =
        TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, port)), timeout).ok()?;
    stream.set_read_timeout(Some(timeout)).ok()?;
    stream.set_write_timeout(Some(timeout)).ok()?;
    let mut line = serde_json::to_string(&Request {
        token: token.to_string(),
        paths,
    })
    .ok()?;
    line.push('\n');
    stream.write_all(line.as_bytes()).ok()?;
    let mut reply = String::new();
    BufReader::new(stream).read_line(&mut reply).ok()?;
    (reply.trim() == REPLY).then_some(())
}

fn serve(stream: TcpStream, token: &str) -> Option<Paths> {
    stream.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    let mut reader = BufReader::new(stream.try_clone().ok()?.take(MAX_REQUEST));
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let paths = accept(&line, token)?;
    let mut stream = stream;
    stream.write_all(format!("{REPLY}\n").as_bytes()).ok()?;
    Some(paths)
}

/// The paths of a request line, if it carries this instance's token.
fn accept(line: &str, token: &str) -> Option<Paths> {
    let request: Request = serde_json::from_str(line.trim()).ok()?;
    (request.token == token).then_some(request.paths)
}

fn read_address(dir: &Path) -> Option<Address> {
    serde_json::from_slice(&std::fs::read(dir.join(FILE)).ok()?).ok()
}

fn write_address(dir: &Path, address: &Address) -> Option<()> {
    let bytes = serde_json::to_vec(address).ok()?;
    cardinal_core::atomic::write_atomic(&dir.join(FILE), &bytes).ok()
}

/// 128 random bits from two independently seeded std hashers, as hex.
fn token() -> String {
    let half = || {
        let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
        hasher.write_u128(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos()),
        );
        hasher.write_u32(std::process::id());
        hasher.finish()
    };
    format!("{:016x}{:016x}", half(), half())
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while let Some(&byte) = bytes.get(i) {
        let hex = bytes
            .get(i + 1..i + 3)
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        if let (b'%', Some(value)) = (byte, hex) {
            out.push(value);
            i += 3;
        } else {
            out.push(byte);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Lets the running instance take the foreground: Windows only lets the process the user just launched do that.
#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
fn allow_foreground(pid: u32) {
    use windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;
    // SAFETY: AllowSetForegroundWindow takes a plain process id and touches no memory of ours; an id that names no
    // process only makes the call fail, which leaves the window where it was.
    unsafe { AllowSetForegroundWindow(pid) };
}

#[cfg(not(target_os = "windows"))]
fn allow_foreground(_: u32) {}

/// Restores and raises `window`. On Windows this skips GPUI's `activate_window`, which fakes an Alt key press to get
/// the foreground; the launch that forwarded the files already granted it with `AllowSetForegroundWindow`.
#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
pub fn bring_to_front(window: &mut gpui::Window) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        IsIconic, SetForegroundWindow, ShowWindow, SW_RESTORE,
    };
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::Win32(win32) = handle.as_raw() else {
        return;
    };
    let hwnd = win32.hwnd.get() as windows_sys::Win32::Foundation::HWND;
    // SAFETY: `hwnd` is this window's own live handle, read from GPUI while the window is borrowed; the three calls
    // take it by value and fail harmlessly if Windows refuses the foreground.
    unsafe {
        if IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
        }
        SetForegroundWindow(hwnd);
    }
}

#[cfg(not(target_os = "windows"))]
pub fn bring_to_front(window: &mut gpui::Window) {
    window.activate_window();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("cardinal-instance-{name}-{}", std::process::id()));
        // A folder left by an earlier run with the same pid would only hold an old instance.json.
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).ok();
        dir
    }

    #[test]
    fn a_request_with_the_token_yields_its_paths_and_any_other_is_refused() {
        let line = serde_json::to_string(&Request {
            token: "abc".into(),
            paths: vec![PathBuf::from("C:/a b/ç.cardinal")],
        })
        .unwrap_or_default();
        assert_eq!(
            accept(&line, "abc"),
            Some(vec![PathBuf::from("C:/a b/ç.cardinal")])
        );
        assert_eq!(accept(&line, "abd"), None);
        assert_eq!(accept("GET / HTTP/1.1", "abc"), None);
    }

    #[test]
    fn a_second_launch_hands_its_files_to_the_first_and_is_told_to_exit() {
        let dir = temp_dir("forward");
        let (sender, receiver) = async_channel::unbounded();
        assert!(listen(&dir, sender), "the first instance could not listen");
        let file = dir.join("loja.cardinal");
        std::fs::write(&file, "{}").ok();
        assert!(forward(&dir, std::slice::from_ref(&file)));
        let got = receiver.recv_blocking().unwrap_or_default();
        assert_eq!(got.len(), 1);
        assert_eq!(
            got.first().and_then(|p| p.file_name()),
            Some(std::ffi::OsStr::new("loja.cardinal"))
        );
        assert!(forward(&dir, &[]));
        assert_eq!(
            receiver.recv_blocking().unwrap_or_default(),
            Vec::<PathBuf>::new()
        );
        forget(&dir);
        assert!(!dir.join(FILE).exists());
    }

    #[test]
    fn a_stale_or_foreign_address_makes_the_launch_the_first_instance() {
        let dir = temp_dir("stale");
        assert!(!forward(&dir, &[]));
        let closed = TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))
            .ok()
            .and_then(|l| l.local_addr().ok())
            .map_or(1, |a| a.port());
        write_address(
            &dir,
            &Address {
                port: closed,
                token: "t".into(),
                pid: 1,
            },
        );
        assert!(!forward(&dir, &[]));
        let foreign = TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)));
        if let Ok(foreign) = foreign {
            let port = foreign.local_addr().map_or(1, |a| a.port());
            std::thread::spawn(move || {
                if let Ok((mut stream, _)) = foreign.accept() {
                    // The test only needs the launch to see a reply that is not Cardinal's.
                    stream.write_all(b"HTTP/1.1 400 Bad Request\r\n\r\n").ok();
                }
            });
            write_address(
                &dir,
                &Address {
                    port,
                    token: "t".into(),
                    pid: 1,
                },
            );
            assert!(!forward(&dir, &[]));
        }
    }

    #[test]
    fn file_urls_become_paths_and_other_urls_are_skipped() {
        let urls = vec![
            "file:///Users/ana/Meus%20diagramas/loja.cardinal".to_string(),
            "file://localhost/tmp/a%C3%A7%C3%A3o.drawio".to_string(),
            "https://example.com/x.cardinal".to_string(),
        ];
        assert_eq!(
            paths_from_urls(&urls),
            vec![
                PathBuf::from("/Users/ana/Meus diagramas/loja.cardinal"),
                PathBuf::from("/tmp/ação.drawio"),
            ]
        );
    }

    #[gpui::test]
    fn forwarded_files_open_as_tabs_in_the_running_window(cx: &mut gpui::TestAppContext) {
        let (cx, workspace) = crate::shell::modal::tests::window(cx);
        let dir = temp_dir("open");
        let file = dir.join("fluxo.mmd");
        std::fs::write(&file, "flowchart TD\n  A[Pedido] --> B[Entrega]\n").ok();
        let before = workspace.read_with(cx, |this, _| this.docs.len());
        for _ in 0..2 {
            cx.cx
                .update(|cx| crate::open_forwarded(vec![file.clone()], cx));
            crate::shell::modal::tests::settle(cx);
        }
        let after = workspace.read_with(cx, |this, _| this.docs.len());
        assert_eq!(
            after,
            before + 1,
            "a file forwarded again goes back to its tab"
        );
    }

    #[gpui::test]
    fn files_dropped_on_the_window_open_as_tabs(cx: &mut gpui::TestAppContext) {
        let (cx, workspace) = crate::shell::modal::tests::window(cx);
        crate::shell::modal::tests::settle(cx);
        let dir = temp_dir("drop");
        let file = dir.join("pedidos.mmd");
        std::fs::write(&file, "flowchart TD\n  A[Pedido] --> B[Entrega]\n").ok();
        let before = workspace.read_with(cx, |this, _| this.docs.len());
        let position = gpui::point(gpui::px(400.0), gpui::px(300.0));
        cx.simulate_event(gpui::FileDropEvent::Entered {
            position,
            paths: gpui::ExternalPaths(vec![file].into()),
        });
        assert!(cx.update(|_, cx| cx.has_active_drag()));
        cx.simulate_event(gpui::FileDropEvent::Pending { position });
        cx.simulate_event(gpui::FileDropEvent::Submit { position });
        crate::shell::modal::tests::settle(cx);
        let after = workspace.read_with(cx, |this, _| this.docs.len());
        assert_eq!(after, before + 1);
    }
}

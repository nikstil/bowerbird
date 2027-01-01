//! Send to phone: a QR code for a link or some words, or for a file, which your phone then fetches straight from this computer
//! over your own network. A file is only offered while the code is on the screen, at an address with a long random part.
use crate::{app::*, gfx::*, sounds::Sound, ui::*};
use std::{
    fs::File,
    hash::BuildHasher,
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket},
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    time::{Duration, Instant},
};

/// How long a file stays on offer at most.
const OFFERED: Duration = Duration::from_secs(600);

struct Offer {
    stop: Arc<AtomicBool>,
    /// How often it was fetched.
    fetched: Arc<AtomicU32>,
}
impl Drop for Offer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

#[derive(Default)]
pub struct PhonePage {
    /// What the code says.
    text: String,
    title: String,
    pic: Option<std::rc::Rc<Pic>>,
    offer: Option<Offer>,
    begun: bool,
}

/// This computer's address on the network it's on. (Nothing is sent to find it.)
fn my_address() -> Option<Ipv4Addr> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.168.255.255:9").ok().or_else(|| s.connect("10.255.255.255:9").ok())?;
    match s.local_addr().ok()? {
        SocketAddr::V4(a) if a.ip().is_private() => Some(*a.ip()),
        _ => None,
    }
}

/// A name safe to put in an address and a header.
fn plain_name(name: &str) -> String {
    name.chars().map(|c| if c.is_ascii_alphanumeric() || ".-_".contains(c) { c } else { '_' }).collect()
}

fn answer(mut to: TcpStream, path: &str, file: &PathBuf, name: &str) -> std::io::Result<bool> {
    to.set_read_timeout(Some(Duration::from_secs(5)))?;
    to.set_write_timeout(Some(Duration::from_secs(30)))?;
    let mut head = [0u8; 2048];
    let n = to.read(&mut head)?;
    let asked = String::from_utf8_lossy(&head[..n]);
    let mut words = asked.split_whitespace();
    let get = words.next() == Some("GET");
    if !get || words.next() != Some(path) {
        to.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")?;
        return Ok(false);
    }
    let mut f = File::open(file)?;
    let long = f.metadata()?.len();
    write!(
        to,
        "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {long}\r\nContent-Disposition: attachment; filename=\"{name}\"\r\nConnection: close\r\n\r\n"
    )?;
    std::io::copy(&mut f, &mut to)?;
    Ok(true)
}

/// Offers one file on the network until told to stop. Returns its address.
fn serve(file: PathBuf, wake: Arc<dyn Fn() + Send + Sync>) -> Option<(String, Offer)> {
    let ip = my_address()?;
    let listener = TcpListener::bind((ip, 0)).ok()?;
    listener.set_nonblocking(true).ok()?;
    let port = listener.local_addr().ok()?.port();
    let random = |n: u8| std::collections::hash_map::RandomState::new().hash_one(n);
    let path = format!("/{:016x}{:016x}/{}", random(1), random(2), plain_name(&file.file_name()?.to_string_lossy()));
    let url = format!("http://{ip}:{port}{path}");
    let offer = Offer { stop: Default::default(), fetched: Default::default() };
    let (stop, fetched) = (offer.stop.clone(), offer.fetched.clone());
    std::thread::spawn(move || {
        let began = Instant::now();
        let name = plain_name(&file.file_name().unwrap_or_default().to_string_lossy());
        while !stop.load(Ordering::Relaxed) && began.elapsed() < OFFERED {
            match listener.accept() {
                Ok((conn, from)) => {
                    // Only the network at home.
                    let near = matches!(from, SocketAddr::V4(a) if a.ip().is_private());
                    let _ = conn.set_nonblocking(false);
                    if near && answer(conn, &path, &file, &name).unwrap_or(false) {
                        fetched.fetch_add(1, Ordering::Relaxed);
                        wake();
                    }
                }
                Err(_) => std::thread::sleep(Duration::from_millis(150)),
            }
        }
    });
    Some((url, offer))
}

impl App {
    /// A link or some words, for your phone to scan.
    pub fn open_phone(&mut self, text: &str) {
        self.s.add("phone");
        let title = if text.starts_with("http") { "Scan it to open the link" } else { "Scan it to get the words" };
        self.open(PhonePage { text: text.to_string(), title: title.into(), ..Default::default() });
    }
    /// A file, fetched from this computer.
    pub fn open_phone_file(&mut self, file: PathBuf) {
        self.s.add("phone");
        let name = file.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
        // A test never opens the network.
        let served = if self.os.real {
            serve(file, self.wake.clone())
        } else {
            Some(("http://192.168.1.2:5000/test".into(), Offer { stop: Default::default(), fetched: Default::default() }))
        };
        match served {
            Some((url, offer)) => {
                self.open(PhonePage { text: url, title: format!("Scan it to fetch {name}"), offer: Some(offer), ..Default::default() })
            }
            None => self.toasts.problem("This computer doesn't seem to be on a home network, so your phone can't reach it."),
        }
    }
    pub fn choose_for_phone(&mut self) {
        let files = self.os.choose("Choose a file for your phone", false, &[("Everything", "*.*")], false, None);
        if let Some(f) = files.into_iter().next() {
            self.open_phone_file(PathBuf::from(f));
        }
    }
}

/// The code as a picture: dark squares on white, with the quiet border readers need.
fn picture(code: &crate::qr::Code, side: u32) -> crate::pics::Px {
    let n = code.size + 8;
    let k = (side as usize / n).max(1);
    let w = n * k;
    let mut px = vec![255u8; w * w * 4];
    for y in 0..w {
        for x in 0..w {
            let (cx, cy) = ((x / k) as isize - 4, (y / k) as isize - 4);
            if cx >= 0 && cy >= 0 && (cx as usize) < code.size && (cy as usize) < code.size && code.dark(cx as usize, cy as usize) {
                let o = (y * w + x) * 4;
                px[o..o + 3].fill(0);
            }
        }
    }
    crate::pics::Px { px, w: w as u32, h: w as u32 }
}

impl View for PhonePage {
    fn name(&self) -> &'static str {
        "phone"
    }
    fn state(&self) -> String {
        format!("{} {}", self.title, self.text)
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Back, "Done")]
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h) = (a.u, a.g.w, a.g.h);
        let side = (h * 0.55).min(w * 0.7);
        if !std::mem::replace(&mut self.begun, true) {
            self.pic = crate::qr::encode(self.text.as_bytes()).and_then(|c| crate::pics::at_once(&a.g, &picture(&c, (side * 2.0) as u32)));
        }
        let y = a.page_head("Send to phone", "", vec![]);
        a.ui.fallback = id("page back");
        let top = y + 6.0 * u;
        match &self.pic {
            Some(p) => {
                let b = r((w - side) / 2.0, top, side, side);
                a.g.shadow(b, 30.0 * u, 0.4);
                a.g.image(p, b, 14.0 * u, 1.0, (0.5, 0.5));
                let t = font(a.m(16.0, 22.0)).weight(700).centre().lines(2);
                a.g.text(&self.title, w * 0.1, b.bottom() + 18.0 * u, t, w * 0.8, white(1.0));
                let fetched = self.offer.as_ref().map(|o| o.fetched.load(Ordering::Relaxed));
                let under = match fetched {
                    Some(0) => {
                        "Your phone has to be on the same Wi-Fi. If Windows asks, allow Bowerbird on private networks only.".to_string()
                    }
                    Some(_) => "Your phone got it.".to_string(),
                    None => self.text.clone(),
                };
                a.g.text(&under, w * 0.15, b.bottom() + a.m(46.0, 60.0), font(a.m(12.5, 16.0)).centre().lines(2), w * 0.7, QUIET);
            }
            None => {
                a.g.text("That's too long for a code.", a.edge(), top, font(a.m(15.0, 20.0)), w, QUIET);
            }
        }
        a.draw_hints(&self.hints(a));
    }
    fn press(&mut self, a: &mut App, _n: u32) {
        a.sound(Sound::Tick);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_right_address_gets_the_file() {
        let file = std::env::temp_dir().join(format!("bb phone {}.txt", std::process::id()));
        std::fs::write(&file, "hello").unwrap();
        // Over this computer's own loopback, so nothing is opened to the network.
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = l.local_addr().unwrap();
        let ask = |path: &str| {
            let mut c = TcpStream::connect(at).unwrap();
            write!(c, "GET {path} HTTP/1.1\r\n\r\n").unwrap();
            let (conn, _) = l.accept().unwrap();
            answer(conn, "/right/a.txt", &file, "a.txt").unwrap();
            let mut got = String::new();
            c.read_to_string(&mut got).unwrap();
            got
        };
        assert!(ask("/wrong").starts_with("HTTP/1.1 404"));
        let right = ask("/right/a.txt");
        assert!(right.starts_with("HTTP/1.1 200") && right.ends_with("hello"), "{right}");
        std::fs::remove_file(&file).unwrap();
        assert_eq!(plain_name("my \"file\"?.png"), "my__file__.png");
    }
}

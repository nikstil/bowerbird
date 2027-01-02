//! What the app asks of Windows: open something, copy and paste, choose a file, the battery. In tests it only writes down what it would
//! have done.
use crate::base::Within;
use std::path::{Path, PathBuf};
use windows::Win32::{
    Foundation::*,
    Graphics::Gdi::BITMAPINFOHEADER,
    Storage::FileSystem::*,
    System::{
        Com::*,
        DataExchange::*,
        Memory::*,
        Ole::{CF_DIB, CF_UNICODETEXT},
        Power::*,
        Registry::*,
    },
    UI::{
        Shell::{Common::COMDLG_FILTERSPEC, *},
        WindowsAndMessaging::*,
    },
};
use windows::core::*;

/// Something for the app to do as soon as it can.
pub type Wake = std::sync::Arc<dyn Fn() + Send + Sync>;
/// A picture from the clipboard: a PNG file, or only its pixels.
pub enum CopiedPicture {
    File(Vec<u8>),
    Pixels(Vec<u8>),
}
impl CopiedPicture {
    pub fn png(self) -> Option<Vec<u8>> {
        match self {
            CopiedPicture::File(f) => Some(f),
            CopiedPicture::Pixels(p) => crate::pics::png(&crate::pics::unpack(&bitmap_file(&p)?)?),
        }
    }
}
/// A picture on its way to the clipboard: as a PNG file, and as plain rows from the bottom up for programs that only take those. Making it
/// takes a moment for a large picture, so do it on the side (see `App::copy_png`).
pub struct ForClipboard {
    png: Vec<u8>,
    rows: Option<(u32, u32, Vec<u8>)>,
}
impl ForClipboard {
    pub fn new(png: Vec<u8>) -> ForClipboard {
        let rows = crate::pics::unpack(&png).map(|p| {
            let mut rows = Vec::with_capacity(p.px.len());
            p.px.chunks_exact(p.w as usize * 4).rev().for_each(|r| rows.extend_from_slice(r));
            (p.w, p.h, rows)
        });
        ForClipboard { png, rows }
    }
}
/// The pixels of the clipboard are a .bmp file without its first 14 bytes.
fn bitmap_file(dib: &[u8]) -> Option<Vec<u8>> {
    let number = |i: usize| dib.get(i..i + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let (head, bits, packed, colours) = (number(0)?, number(12)? >> 16, number(16)?, number(32)?);
    if !(40..=200).contains(&head) || bits > 32 {
        return None;
    }
    let masks = match packed {
        3 if head == 40 => 12,
        6 if head == 40 => 16,
        _ => 0,
    };
    let colours = if colours == 0 && bits <= 8 { 1 << bits } else { colours.min(256) };
    let at = 14 + head + masks + colours * 4;
    if dib.len() + 14 <= at as usize {
        return None;
    }
    let mut file = b"BM".to_vec();
    file.extend((dib.len() as u32 + 14).to_le_bytes());
    file.extend([0; 4]);
    file.extend(at.to_le_bytes());
    file.extend_from_slice(dib);
    Some(file)
}
#[derive(Default)]
pub struct Os {
    /// Wakes the app up when something happened elsewhere.
    pub wake: Option<Wake>,
    /// What couldn't be opened.
    pub failed: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
    pub real: bool,
    pub window: HWND,
    pub log: Vec<String>,
    pub clip: String,
    /// In tests: what the next question for a file answers.
    pub answer: Vec<String>,
    pub bar: Option<ITaskbarList3>,
    /// In tests: the keys that are held down.
    pub held: Vec<i32>,
    /// The computer that tests play with.
    pub pc: crate::pc::Pretend,
}
fn wide(s: &str) -> HSTRING {
    HSTRING::from(s)
}

impl Os {
    /// Whether a key is held down right now, by the number Windows gives it.
    pub fn down(&self, key: i32) -> bool {
        if self.real { unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(key) < 0 } } else { self.held.contains(&key) }
    }
    /// Opens a file, folder, program or address, like a double-click would.
    pub fn open(&mut self, target: &str, args: &str) -> bool {
        self.log.push(format!("open {target} {args}").trim().to_string());
        if !self.real {
            if target.contains("nothing-here")
                && let Ok(mut l) = self.failed.lock()
            {
                l.push(target.into());
            }
            return true;
        }
        // Starting something can take a moment. That happens on the side, so nothing here stands still meanwhile.
        let (target, args, failed, wake) = (target.to_string(), args.to_string(), self.failed.clone(), self.wake.clone());
        std::thread::spawn(move || unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
            let _ = AllowSetForegroundWindow(ASFW_ANY);
            let folder = Path::new(&target)
                .parent()
                .filter(|p| target.to_lowercase().ends_with(".exe") && p.is_dir())
                .map(|p| wide(&p.to_string_lossy()));
            let (t, a) = (wide(&target), wide(&args));
            let of = |s: &HSTRING| if s.is_empty() { PCWSTR::null() } else { PCWSTR(s.as_ptr()) };
            let mut i = SHELLEXECUTEINFOW {
                cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
                fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
                lpVerb: w!("open"),
                lpFile: of(&t),
                lpParameters: of(&a),
                lpDirectory: folder.as_ref().map_or(PCWSTR::null(), of),
                nShow: SW_SHOWNORMAL.0,
                ..Default::default()
            };
            let mut did = ShellExecuteExW(&mut i);
            if did.as_ref().is_err_and(|e| e.code() == ERROR_NO_ASSOCIATION.to_hresult()) {
                i.lpVerb = w!("openas");
                did = ShellExecuteExW(&mut i);
            } // Windows asks what to open it with
            if let Err(e) = did {
                let said = if e.code() == ERROR_CANCELLED.to_hresult() { String::new() } else { target };
                if let Ok(mut l) = failed.lock() {
                    l.push(said);
                }
                if let Some(w) = wake {
                    w();
                }
            }
        });
        true
    }
    /// Brings a program that's already open to the front.
    pub fn front(&mut self, id: &str) -> bool {
        if !self.real {
            self.log.push(format!("front {id}"));
            return true;
        }
        let Some(w) = window_of(id) else { return false };
        unsafe {
            if IsIconic(w).as_bool() {
                let _ = ShowWindow(w, SW_RESTORE);
            }
            SetForegroundWindow(w).as_bool()
        }
    }
    /// How far something is, on the program's picture on the taskbar. 0: work, 1: a break, 2: paused.
    pub fn progress(&mut self, now: Option<(u32, u8)>) {
        self.log.push(now.map_or("bar off".into(), |n| format!("bar {}{}", n.0, ["", " break", " paused"][n.1 as usize])));
        if !self.real {
            return;
        }
        unsafe {
            if self.bar.is_none() {
                self.bar = CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER).ok().filter(|b: &ITaskbarList3| b.HrInit().is_ok());
            }
            let Some(b) = &self.bar else { return };
            let _ = match now {
                None => b.SetProgressState(self.window, TBPF_NOPROGRESS),
                Some((n, how)) => {
                    let _ = b.SetProgressValue(self.window, n.max(1) as u64, 100);
                    b.SetProgressState(self.window, if how == 2 { TBPF_PAUSED } else { TBPF_NORMAL })
                }
            };
        }
    }
    /// Tries both with a window that nobody ever sees. For tests.
    #[cfg(debug_assertions)]
    pub fn try_bar() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let h = CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!(""), WS_POPUP, -30000, -30000, 10, 10, None, None, None, None)
                .unwrap();
            let mut os = Os { real: true, window: h, ..Default::default() };
            for n in [Some((30, 0)), Some((60, 1)), Some((80, 2)), None] {
                os.progress(n);
            }
            if let Some(b) = &os.bar {
                println!(
                    "there: value {:?}, normal {:?}, paused {:?}, off {:?}",
                    b.SetProgressValue(h, 50, 100),
                    b.SetProgressState(h, TBPF_NORMAL),
                    b.SetProgressState(h, TBPF_PAUSED),
                    b.SetProgressState(h, TBPF_NOPROGRESS)
                );
            } else {
                println!("the taskbar doesn't answer");
            }
            os.flash();
            println!("asked for: {}. seen by anyone: {}", os.log.join(", "), IsWindowVisible(h).as_bool());
            let _ = DestroyWindow(h);
        }
    }
    /// Its picture on the taskbar lights up until you look.
    pub fn flash(&mut self) {
        self.log.push("flash".into());
        if self.real {
            unsafe {
                let _ = FlashWindowEx(&FLASHWINFO {
                    cbSize: size_of::<FLASHWINFO>() as u32,
                    hwnd: self.window,
                    dwFlags: FLASHW_TRAY | FLASHW_TIMERNOFG,
                    uCount: 0,
                    dwTimeout: 0,
                });
            }
        }
    }
    /// Shows a file in its folder.
    pub fn reveal(&mut self, path: &Path) {
        self.log.push(format!("reveal {}", path.display()));
        if self.real {
            let p = path.to_path_buf();
            std::thread::spawn(move || unsafe {
                let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
                let _ = AllowSetForegroundWindow(ASFW_ANY);
                if let Ok(i) = parse_display_name(&p) {
                    let _ = SHOpenFolderAndSelectItems(i, None, 0);
                    CoTaskMemFree(Some(i as _));
                }
            });
        }
    }
    pub fn copy(&mut self, text: &str) -> bool {
        self.clip = text.into();
        if !self.real {
            return true;
        }
        unsafe {
            if !self.clipboard() {
                return false;
            }
            let _ = EmptyClipboard();
            let t: Vec<u16> = text.replace("\r\n", "\n").replace('\n', "\r\n").encode_utf16().chain([0]).collect();
            let ok = GlobalAlloc(GMEM_MOVEABLE, t.len() * 2)
                .ok()
                .and_then(|m| {
                    let p = GlobalLock(m) as *mut u16;
                    if p.is_null() {
                        return None;
                    }
                    p.copy_from_nonoverlapping(t.as_ptr(), t.len());
                    let _ = GlobalUnlock(m);
                    SetClipboardData(CF_UNICODETEXT.0 as u32, Some(HANDLE(m.0))).ok()
                })
                .is_some();
            let _ = CloseClipboard();
            ok
        }
    }
    pub fn paste(&mut self) -> String {
        if !self.real {
            return self.clip.clone();
        }
        unsafe {
            if !self.clipboard() {
                return String::new();
            }
            let t = GetClipboardData(CF_UNICODETEXT.0 as u32)
                .ok()
                .and_then(|h| {
                    let g = HGLOBAL(h.0);
                    let p = GlobalLock(g) as *const u16;
                    if p.is_null() {
                        return None;
                    }
                    let most = GlobalSize(g) / 2;
                    let mut n = 0;
                    while n < most && *p.add(n) != 0 {
                        n += 1;
                    }
                    let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
                    let _ = GlobalUnlock(g);
                    Some(s)
                })
                .unwrap_or_default();
            let _ = CloseClipboard();
            t.replace("\r\n", "\n")
        }
    }
    /// Takes hold of the clipboard. Another program may have it for a moment, so it's tried a few times.
    fn clipboard(&self) -> bool {
        (0..7).any(|i| {
            if i > 0 {
                std::thread::sleep(std::time::Duration::from_millis(3));
            }
            unsafe { OpenClipboard(Some(self.window)) }.is_ok()
        })
    }
    /// A picture on the clipboard, as a PNG file.
    pub fn paste_picture(&mut self) -> Option<Vec<u8>> {
        self.copied_picture()?.png()
    }
    /// The picture on the clipboard as it lies there. Making a PNG file of it can take a moment, so that's for another thread.
    pub fn copied_picture(&mut self) -> Option<CopiedPicture> {
        if !self.real {
            return None;
        }
        unsafe {
            self.clipboard().then_some(())?;
            let take = |kind: u32| {
                GetClipboardData(kind).ok().and_then(|h| {
                    let g = HGLOBAL(h.0);
                    let p = GlobalLock(g) as *const u8;
                    if p.is_null() {
                        return None;
                    }
                    let v = std::slice::from_raw_parts(p, GlobalSize(g)).to_vec();
                    let _ = GlobalUnlock(g);
                    Some(v)
                })
            };
            let text = IsClipboardFormatAvailable(CF_UNICODETEXT.0 as u32).is_ok();
            let got = if text {
                None
            } else {
                // Many programs, and the Print Screen key, only leave plain pixels.
                take(RegisterClipboardFormatW(w!("PNG")))
                    .map(CopiedPicture::File)
                    .or_else(|| take(CF_DIB.0 as u32).map(CopiedPicture::Pixels))
            };
            let _ = CloseClipboard();
            got
        }
    }
    /// Puts a picture on the clipboard, given as a PNG file: as that, and as plain pixels for programs that only know those.
    pub fn copy_picture(&mut self, p: &ForClipboard) -> bool {
        self.clip = format!("a picture of {} KB", p.png.len() / 1024);
        if !self.real {
            return true;
        }
        let give = |kind: u32, parts: &[&[u8]]| unsafe {
            let size = parts.iter().map(|p| p.len()).sum();
            GlobalAlloc(GMEM_MOVEABLE, size)
                .ok()
                .and_then(|m| {
                    let mut p = GlobalLock(m) as *mut u8;
                    if p.is_null() {
                        return None;
                    }
                    for s in parts {
                        p.copy_from_nonoverlapping(s.as_ptr(), s.len());
                        p = p.add(s.len());
                    }
                    let _ = GlobalUnlock(m);
                    SetClipboardData(kind, Some(HANDLE(m.0))).ok()
                })
                .is_some()
        };
        unsafe {
            if !self.clipboard() {
                return false;
            }
            let _ = EmptyClipboard();
            let mut ok = give(RegisterClipboardFormatW(w!("PNG")), &[&p.png]);
            if let Some((w, h, rows)) = &p.rows {
                let head = BITMAPINFOHEADER {
                    biSize: 40,
                    biWidth: *w as i32,
                    biHeight: *h as i32,
                    biPlanes: 1,
                    biBitCount: 32,
                    biSizeImage: w * h * 4,
                    ..Default::default()
                };
                ok |= give(CF_DIB.0 as u32, &[std::slice::from_raw_parts(&head as *const _ as *const u8, 40), rows]);
            }
            let _ = CloseClipboard();
            ok
        }
    }
    /// Password managers mark what they copy, so nobody keeps it.
    pub fn copied_secret(&self) -> bool {
        self.real
            && unsafe {
                [w!("ExcludeClipboardContentFromMonitorProcessing"), w!("Clipboard Viewer Ignore")]
                    .into_iter()
                    .any(|n| IsClipboardFormatAvailable(RegisterClipboardFormatW(n)).is_ok())
            }
    }
    pub fn has_picture(&self) -> bool {
        self.real
            && unsafe {
                (IsClipboardFormatAvailable(RegisterClipboardFormatW(w!("PNG"))).is_ok()
                    || IsClipboardFormatAvailable(CF_DIB.0 as u32).is_ok())
                    && IsClipboardFormatAvailable(CF_UNICODETEXT.0 as u32).is_err()
            }
    }
    /// Asks for files or a folder with Windows' own window.
    pub fn choose(&mut self, title: &str, folder: bool, kinds: &[(&str, &str)], many: bool, start: Option<&Path>) -> Vec<String> {
        self.log.push(format!("choose {title}"));
        if !self.real {
            return std::mem::take(&mut self.answer);
        }
        unsafe {
            (|| -> Result<Vec<String>> {
                let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
                let mut o = d.GetOptions()? | FOS_FORCEFILESYSTEM | FOS_NODEREFERENCELINKS;
                if folder {
                    o |= FOS_PICKFOLDERS;
                }
                if many {
                    o |= FOS_ALLOWMULTISELECT;
                }
                d.SetOptions(o)?;
                d.SetTitle(&wide(title))?;
                let names: Vec<(HSTRING, HSTRING)> = kinds.iter().map(|k| (wide(k.0), wide(k.1))).collect();
                let specs: Vec<COMDLG_FILTERSPEC> =
                    names.iter().map(|n| COMDLG_FILTERSPEC { pszName: PCWSTR(n.0.as_ptr()), pszSpec: PCWSTR(n.1.as_ptr()) }).collect();
                if !specs.is_empty() {
                    d.SetFileTypes(&specs)?;
                }
                if let Some(s) = start
                    && let Ok(i) = SHCreateItemFromParsingName::<_, _, IShellItem>(&wide(&s.to_string_lossy()), None)
                {
                    let _ = d.SetFolder(&i);
                }
                d.Show(Some(self.window))?;
                let l = d.GetResults()?;
                (0..l.GetCount()?).map(|i| path_of(&l.GetItemAt(i)?)).collect()
            })()
            .unwrap_or_default()
        }
    }
    /// Puts a file in the Recycle Bin.
    pub fn bin(&mut self, path: &Path) -> bool {
        self.log.push(format!("bin {}", path.display()));
        if !self.real {
            return std::fs::remove_file(path).is_ok();
        } // tests work on copies
        unsafe {
            (|| -> Result<bool> {
                let f: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_INPROC_SERVER)?;
                f.SetOperationFlags(FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI | FOFX_RECYCLEONDELETE)?;
                let i: IShellItem = SHCreateItemFromParsingName(&wide(&path.to_string_lossy()), None)?;
                f.DeleteItem(&i, None)?;
                f.PerformOperations()?;
                Ok(!f.GetAnyOperationsAborted()?.as_bool())
            })()
            .unwrap_or(false)
        }
    }
    /// How full the battery is and whether it's charging. None without one.
    pub fn battery(&self) -> Option<(u8, bool)> {
        let mut s = SYSTEM_POWER_STATUS::default();
        unsafe {
            GetSystemPowerStatus(&mut s).ok()?;
        }
        (s.BatteryFlag & 128 == 0 && s.BatteryLifePercent <= 100).then_some((s.BatteryLifePercent, s.ACLineStatus == 1))
    }
    pub fn calm(&self) -> bool {
        let mut on = BOOL(1);
        unsafe {
            let _ =
                SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut on as *mut _ as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
        }
        !on.as_bool()
    }
}
/// Whether a path leads to another computer, which can take long to answer or be away.
pub fn far(p: &Path) -> bool {
    let s = p.to_string_lossy();
    if s.starts_with("\\\\") || s.starts_with("//") {
        return true;
    }
    s.as_bytes().get(1) == Some(&b':') && unsafe { GetDriveTypeW(&wide(&format!("{}\\", &s[..2]))) } == 4
}
/// Where Windows keeps your pictures, videos and so on. People move these folders, so never guess.
pub fn known_folder(id: &GUID) -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        s.filter(|s| !s.is_empty()).map(PathBuf::from)
    }
}
/// How wide, high and long a film is, as Windows reads it from the file.
pub fn film_facts(p: &Path) -> Option<((u32, u32), f32)> {
    use windows::Win32::{Foundation::PROPERTYKEY, UI::Shell::PropertiesSystem::*};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        let s: IPropertyStore = SHGetPropertyStoreFromParsingName(&HSTRING::from(p.as_os_str()), None, GPS_DEFAULT).ok()?;
        let of = |group: u32, pid: u32| -> u64 {
            let k = PROPERTYKEY { fmtid: GUID::from_values(group, 0x4c8b, 0x11d1, [0x8b, 0x70, 0x08, 0x00, 0x36, 0xb1, 0x1a, 0x03]), pid };
            s.GetValue(&k).ok().and_then(|v| u64::try_from(&v).ok()).unwrap_or(0)
        };
        let mut turned = PROPERTYKEY::default();
        let turn = PSGetPropertyKeyFromName(w!("System.Video.Orientation"), &mut turned)
            .and_then(|_| s.GetValue(&turned))
            .ok()
            .and_then(|v| u64::try_from(&v).ok())
            .unwrap_or(0);
        let (length, w, h) = (of(0x64440490, 3), of(0x64440491, 3) as u32, of(0x64440491, 4) as u32);
        if w == 0 || h == 0 {
            return None;
        }
        Some((if turn == 90 || turn == 270 { (h, w) } else { (w, h) }, (length as f64 / 1e7) as f32))
    }
}
/// Presses the key for "play or pause" that many keyboards have.
pub fn media_key() {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    let key = |up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VK_MEDIA_PLAY_PAUSE,
                wScan: 0,
                dwFlags: if up { KEYEVENTF_KEYUP | KEYEVENTF_EXTENDEDKEY } else { KEYEVENTF_EXTENDEDKEY },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    unsafe {
        SendInput(&[key(false), key(true)], size_of::<INPUT>() as i32);
    }
}
/// What a sound file says about itself: its title, who made it, the album, and how long it is.
pub fn song_facts(p: &Path) -> (String, String, String, f32) {
    use windows::Win32::{System::Com::StructuredStorage::PropVariantToStringAlloc, UI::Shell::PropertiesSystem::*};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        // Windows wants the whole name, with backslashes.
        let p = std::path::absolute(p).unwrap_or(p.into());
        let Ok(s) = SHGetPropertyStoreFromParsingName::<_, _, IPropertyStore>(&HSTRING::from(p.as_os_str()), None, GPS_DEFAULT) else {
            return Default::default();
        };
        let of = |name: PCWSTR| {
            let mut k = Default::default();
            PSGetPropertyKeyFromName(name, &mut k).and_then(|_| s.GetValue(&k))
        };
        let text = |name: PCWSTR| {
            of(name)
                .ok()
                .filter(|v| !v.is_empty())
                .and_then(|v| {
                    let p = PropVariantToStringAlloc(&v).ok()?;
                    let t = p.to_string().ok();
                    CoTaskMemFree(Some(p.0 as _));
                    t
                })
                .unwrap_or_default()
                .trim()
                .to_string()
        };
        let long = of(w!("System.Media.Duration")).ok().and_then(|v| u64::try_from(&v).ok()).unwrap_or(0);
        (
            text(w!("System.Title")),
            text(w!("System.Music.Artist")).replace("; ", ", "),
            text(w!("System.Music.AlbumTitle")),
            (long as f64 / 1e7) as f32,
        )
    }
}
/// The time as Windows' own functions count it: in steps of 100 nanoseconds.
pub fn file_time_now() -> i64 {
    let t = unsafe { windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime() };
    ((t.dwHighDateTime as i64) << 32) | t.dwLowDateTime as i64
}
/// The name of a program that Windows only knows by its id, and where its file is.
pub fn app_known_as(id: &str) -> Option<(String, String)> {
    unsafe {
        let i: IShellItem2 = SHCreateItemFromParsingName(&wide(&format!("shell:AppsFolder\\{id}")), None).ok()?;
        let name = take(i.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?);
        let mut k = windows::Win32::Foundation::PROPERTYKEY::default();
        let path = PropertiesSystem::PSGetPropertyKeyFromName(w!("System.Link.TargetParsingPath"), &mut k)
            .and_then(|_| i.GetString(&k))
            .map(|p| take(p))
            .unwrap_or_default();
        (!name.is_empty()).then_some((name, path))
    }
}
/// The window of a program you'd see first.
fn window_of(id: &str) -> Option<HWND> {
    unsafe {
        use windows::Win32::System::Threading::*;
        let file = app_known_as(id).map(|a| a.1).filter(|p| !p.is_empty()).unwrap_or(id.to_string()).to_lowercase();
        if !file.ends_with(".exe") {
            return None;
        }
        let whole = file.contains('\\');
        let mut found: Option<HWND> = None;
        let mut h = GetTopWindow(None).ok();
        while let Some(w) = h {
            if IsWindowVisible(w).as_bool() && GetWindowTextLengthW(w) > 0 && GetWindow(w, GW_OWNER).is_err() {
                let mut pid = 0;
                GetWindowThreadProcessId(w, Some(&mut pid));
                if let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
                    let mut b = [0u16; 1024];
                    let mut n = b.len() as u32;
                    let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n).is_ok();
                    let _ = CloseHandle(p);
                    if ok {
                        let path = String::from_utf16_lossy(&b[..n as usize]).to_lowercase();
                        if path == file || !whole && path.rsplit('\\').next() == Some(&file) {
                            found = Some(w);
                            break;
                        }
                    }
                }
            }
            h = GetWindow(w, GW_HWNDNEXT).ok();
        }
        found
    }
}
/// Some programs put a part of themselves into every program that opens a window, such as the sound software of many laptops. Here that
/// took 40 ms before the window could appear.
/// Windows lets a program keep them out of itself. Not where someone types with an older input method, because those come in the same way.
pub fn keep_out() {
    use windows::Win32::{
        System::Threading::*,
        UI::Input::{Ime::ImmGetIMEFileNameW, KeyboardAndMouse::*},
    };
    unsafe {
        let mut l = [HKL::default(); 32];
        let n = GetKeyboardLayoutList(Some(&mut l)).within(0, 32) as usize;
        if l[..n].iter().any(|k| ImmGetIMEFileNameW(*k, None) > 0) {
            return;
        }
        let on = 1u32;
        let _ = SetProcessMitigationPolicy(ProcessExtensionPointDisablePolicy, &on as *const u32 as _, 4);
    }
}
/// Whether they stay out.
#[cfg(debug_assertions)]
pub fn keeps_out() -> bool {
    use windows::Win32::System::Threading::*;
    unsafe {
        let mut on = 0u32;
        let _ = GetProcessMitigationPolicy(GetCurrentProcess(), ProcessExtensionPointDisablePolicy, &mut on as *mut u32 as _, 4);
        on & 1 == 1
    }
}
/// If a part of the app breaks, that's written down and the app starts again by itself.
pub fn guard(data: PathBuf) {
    std::panic::set_hook(Box::new(move |i| {
        static ONCE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        if ONCE.swap(true, std::sync::atomic::Ordering::SeqCst) {
            return;
        }
        let what = i
            .payload()
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| i.payload().downcast_ref::<String>().cloned())
            .unwrap_or_default();
        note_problem(&data, &format!("{what}\nin {}", i.location().map_or(String::new(), |l| format!("{}, line {}", l.file(), l.line()))));
        if since_start() > 20_000.0 {
            start_again(true);
        }
    }));
}
/// Writes down what went wrong, the latest at the top.
pub fn note_problem(data: &Path, what: &str) {
    let f = data.join("problem.txt");
    let old = std::fs::read_to_string(&f).unwrap_or_default();
    let t = crate::base::now();
    let _ = std::fs::create_dir_all(data);
    let _ = std::fs::write(
        &f,
        format!(
            "{} {}, version {}\n{what}\n\n{}",
            crate::base::iso(t),
            crate::base::clock(t),
            env!("CARGO_PKG_VERSION"),
            old.chars().take(6000).collect::<String>()
        ),
    );
}
/// Starts the app once more, as soon as this one has closed. broke: it tells you that something went wrong.
pub fn start_again(broke: bool) {
    let Ok(exe) = std::env::current_exe() else { return };
    let mut c = std::process::Command::new(exe);
    let mut l = std::env::args().skip(1);
    while let Some(x) = l.next() {
        if x.starts_with("--")
            && let Some(v) = l.next()
            && x != "--after"
            && x != "--broke"
        {
            c.args([x, v]);
        }
    }
    if broke {
        c.args(["--broke", "yes"]);
    }
    let _ = c.args(["--after", &std::process::id().to_string()]).spawn();
}
/// A shortcut at `path` that starts `target`.
pub fn make_shortcut(path: &Path, target: &Path) -> bool {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        (|| -> Result<()> {
            let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            l.SetPath(&wide(&target.to_string_lossy()))?;
            if let Some(folder) = target.parent() {
                l.SetWorkingDirectory(&wide(&folder.to_string_lossy()))?;
            }
            l.cast::<IPersistFile>()?.Save(&wide(&path.to_string_lossy()), true)
        })()
        .is_ok()
    }
}
/// Writes one word of your own part of the registry.
pub fn set_registry(key: &str, name: &str, value: &str) {
    let v: Vec<u16> = value.encode_utf16().chain([0]).collect();
    unsafe {
        let _ = RegSetKeyValueW(HKEY_CURRENT_USER, &wide(key), &wide(name), REG_SZ.0, Some(v.as_ptr().cast()), v.len() as u32 * 2);
    }
}
pub fn drop_registry(key: &str) {
    unsafe {
        let _ = RegDeleteKeyW(HKEY_CURRENT_USER, &wide(key));
    }
}
/// A question from Windows, for before the app is up. With `yes_no` off it only says something.
pub fn ask_box(text: &str, yes_no: bool) -> bool {
    let kind = if yes_no { MB_YESNO | MB_ICONQUESTION } else { MB_OK | MB_ICONINFORMATION };
    unsafe { MessageBoxW(None, &wide(text), w!("Bowerbird"), kind | MB_SETFOREGROUND) != IDNO }
}
/// A plain message from Windows, for when the app itself can't show anything.
pub fn say_box(text: &str) {
    unsafe {
        MessageBoxW(None, &wide(text), w!("Bowerbird"), MB_ICONERROR | MB_OK | MB_SETFOREGROUND);
    }
}
unsafe fn parse_display_name(p: &Path) -> Result<*mut Common::ITEMIDLIST> {
    unsafe {
        let mut i = std::ptr::null_mut();
        SHParseDisplayName(&wide(&p.to_string_lossy()), None, &mut i, 0, None)?;
        Ok(i)
    }
}
unsafe fn take(p: PWSTR) -> String {
    unsafe {
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as _));
        s
    }
}
pub unsafe fn path_of(i: &IShellItem) -> Result<String> {
    unsafe { Ok(take(i.GetDisplayName(SIGDN_FILESYSPATH)?)) }
}

/// Whether an entry of the Start menu leads to a program that has been removed. Windows sometimes keeps those. A drive that isn't plugged
/// in doesn't count.
fn left_behind(name: &str) -> bool {
    let p = if let Some((g, rest)) = name.strip_prefix('{').and_then(|r| r.split_once("}\\")) {
        let Some(f) = GUID::try_from(g).ok().and_then(|g| known_folder(&g)) else { return false };
        f.join(rest)
    } else if name.get(1..3) == Some(":\\") {
        PathBuf::from(name)
    } else {
        return false;
    };
    p.ancestors().last().is_some_and(|root| root.exists()) && matches!(p.try_exists(), Ok(false))
}
/// Everything in the Start menu: its name, and the name Windows knows it by.
pub fn programs() -> Vec<(String, String)> {
    unsafe {
        (|| -> Result<Vec<(String, String)>> {
            let f: IShellItem = SHCreateItemFromParsingName(w!("shell:AppsFolder"), None)?;
            let e: IEnumShellItems = f.BindToHandler(None, &BHID_EnumItems)?;
            let mut out = vec![];
            loop {
                let mut one = [None];
                let mut n = 0;
                if e.Next(&mut one, Some(&mut n)).is_err() || n == 0 {
                    break;
                }
                let Some(i) = one[0].take() else { break };
                if let (Ok(a), Ok(b)) = (i.GetDisplayName(SIGDN_NORMALDISPLAY), i.GetDisplayName(SIGDN_PARENTRELATIVEPARSING)) {
                    let (a, b) = (take(a), take(b));
                    if !left_behind(&b) {
                        out.push((a, format!("shell:AppsFolder\\{b}")));
                    }
                }
            }
            Ok(out)
        })()
        .unwrap_or_default()
    }
}
/// Where a shortcut leads, and what it adds.
pub fn shortcut(path: &str) -> Option<(String, String)> {
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        l.cast::<IPersistFile>().ok()?.Load(&wide(path), STGM_READ).ok()?;
        let mut b = vec![0u16; 2048];
        l.GetPath(&mut b, std::ptr::null_mut::<WIN32_FIND_DATAW>(), 0).ok()?;
        let text = |b: &[u16]| String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]);
        let target = text(&b);
        b.fill(0);
        let _ = l.GetArguments(&mut b);
        (!target.is_empty()).then(|| (target, text(&b)))
    }
}
pub fn registry(user: bool, key: &str, name: &str) -> Option<String> {
    unsafe {
        let mut b = vec![0u16; 1024];
        let mut n = (b.len() * 2) as u32;
        RegGetValueW(
            if user { HKEY_CURRENT_USER } else { HKEY_LOCAL_MACHINE },
            &wide(key),
            &wide(name),
            RRF_RT_REG_SZ | RRF_SUBKEY_WOW6432KEY,
            None,
            Some(b.as_mut_ptr() as _),
            Some(&mut n),
        )
        .ok()
        .ok()?;
        Some(String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)]))
    }
}
pub fn registry_keys(key: &str) -> Vec<String> {
    unsafe {
        let mut h = HKEY::default();
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, &wide(key), None, KEY_READ | KEY_WOW64_32KEY, &mut h).is_err() {
            return vec![];
        }
        let mut out = vec![];
        for i in 0.. {
            let mut b = [0u16; 256];
            let mut n = 256;
            if RegEnumKeyExW(h, i, Some(PWSTR(b.as_mut_ptr())), &mut n, None, None, None, None).is_err() {
                break;
            }
            out.push(String::from_utf16_lossy(&b[..n as usize]));
        }
        let _ = RegCloseKey(h);
        out
    }
}
pub fn env_path(name: &str, rest: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(name).unwrap_or_default()).join(rest)
}
/// Memory that only this program uses, in MB: the same number as in the Task Manager.
pub fn memory_now() -> f64 {
    use windows::Win32::System::{ProcessStatus::*, Threading::GetCurrentProcess};
    let mut m = PROCESS_MEMORY_COUNTERS_EX2 { cb: size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32, ..Default::default() };
    unsafe {
        let _ = GetProcessMemoryInfo(GetCurrentProcess(), &mut m as *mut _ as *mut _, m.cb);
    }
    m.PrivateWorkingSetSize as f64 / 1048576.0
}
/// For tests: what this program has asked Windows for altogether, and what its heaps hold and really use, in MB. Windows also counts memory
/// that was given back to a heap but not to Windows.
pub fn memory_asked() -> (f64, f64, f64) {
    use windows::Win32::{
        Foundation::HANDLE,
        System::{Memory::*, ProcessStatus::*, Threading::GetCurrentProcess},
    };
    unsafe {
        let mut m = PROCESS_MEMORY_COUNTERS_EX2 { cb: size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32, ..Default::default() };
        let _ = GetProcessMemoryInfo(GetCurrentProcess(), &mut m as *mut _ as *mut _, m.cb);
        let mut list = [HANDLE::default(); 64];
        let n = GetProcessHeaps(&mut list) as usize;
        let (mut held, mut used) = (0usize, 0usize);
        for h in &list[..n.min(64)] {
            let mut s = HEAP_SUMMARY { cb: size_of::<HEAP_SUMMARY>() as u32, ..Default::default() };
            if HeapSummary(*h, 0, &mut s).as_bool() {
                held += s.cbCommitted;
                used += s.cbAllocated;
            }
        }
        let mb = |n: usize| n as f64 / 1048576.0;
        (mb(m.PrivateUsage), mb(held), mb(used))
    }
}
/// How long the screen under a window shows one picture, in seconds.
pub fn every(h: HWND) -> f64 {
    use windows::Win32::Graphics::Gdi::*;
    unsafe {
        let mut i = MONITORINFOEXW::default();
        i.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        let mut m = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
        let ok = GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut i as *mut _ as _).as_bool()
            && EnumDisplaySettingsW(PCWSTR(i.szDevice.as_ptr()), ENUM_CURRENT_SETTINGS, &mut m).as_bool();
        1.0 / if ok && (24..=1000).contains(&m.dmDisplayFrequency) { m.dmDisplayFrequency as f64 } else { 60.0 }
    }
}
/// Gives memory back to Windows that was used once and isn't needed now. What's still needed comes back by itself, within a few milliseconds.
pub fn give_back() {
    unsafe {
        use windows::Win32::System::Threading::*;
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}
/// Whether the computer isn't running on its battery.
pub fn plugged_in() -> bool {
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut s).is_err() || s.ACLineStatus != 0 }
}
/// How long the processor has worked for the app, in seconds.
pub fn worked() -> f64 {
    use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
    let mut f = [FILETIME::default(); 4];
    let [a, b, k, u] = &mut f;
    let _ = unsafe { GetProcessTimes(GetCurrentProcess(), a, b, k, u) };
    [k, u].iter().map(|f| ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) as f64 / 1e7).sum()
}
/// Milliseconds since Windows started this program.
pub fn since_start() -> f64 {
    use windows::Win32::{
        Foundation::FILETIME,
        System::{SystemInformation::GetSystemTimePreciseAsFileTime, Threading::*},
    };
    let mut f = [FILETIME::default(); 4];
    let [a, b, k, u] = &mut f;
    let n = |f: &FILETIME| ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) as f64 / 1e4;
    unsafe {
        let _ = GetProcessTimes(GetCurrentProcess(), a, b, k, u);
        n(&GetSystemTimePreciseAsFileTime()) - n(&f[0])
    }
}
#[cfg(test)]
mod tests {
    /// What Print Screen leaves: 32 bits, the lowest row first. And 24 bits, with rows that are filled up to four bytes.
    #[test]
    fn plain_pixels_become_a_picture() {
        let head = |w: i32, h: i32, bits: u16, packed: u32| {
            let mut d = vec![];
            d.extend(40u32.to_le_bytes());
            d.extend(w.to_le_bytes());
            d.extend(h.to_le_bytes());
            d.extend(1u16.to_le_bytes());
            d.extend(bits.to_le_bytes());
            d.extend(packed.to_le_bytes());
            d.extend([0; 20]);
            d
        };
        let (red, blue) = ([0u8, 0, 255, 0], [255u8, 0, 0, 0]);
        let mut d = head(2, 2, 32, 0);
        for c in [blue, blue, red, blue] {
            d.extend(c);
        }
        let mut masked = head(2, 2, 32, 3);
        for m in [0x00ff_0000u32, 0xff00, 0xff] {
            masked.extend(m.to_le_bytes());
        }
        masked.extend(&d[40..]);
        let mut small = head(2, 2, 24, 0);
        for row in [[blue, blue], [red, blue]] {
            for c in row {
                small.extend(&c[..3]);
            }
            small.extend([0, 0]);
        }
        for d in [d, masked, small] {
            let png = super::CopiedPicture::Pixels(d).png().unwrap();
            let p = crate::pics::unpack(&png).unwrap();
            assert_eq!((p.w, p.h), (2, 2));
            assert_eq!([&p.px[..4], &p.px[4..8]], [&[0, 0, 255, 255], &[255, 0, 0, 255]]);
        }
        assert!(super::bitmap_file(&[40, 0, 0, 0]).is_none());
    }
    /// Programs that were removed are left out, everything else stays.
    #[test]
    fn leftovers() {
        for (n, gone) in [
            (r"{6D809377-6AF0-444B-8957-A3773F02200E}\nothing here\nothing.exe", true),
            (r"C:\nothing here\nothing.exe", true),
            (r"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\cmd.exe", false),
            ("Microsoft.Windows.Explorer", false),
            (r"{no guid}\x.exe", false),
            ("ü", false),
            (r"C:\Windows\explorer.exe", false),
        ] {
            assert_eq!(super::left_behind(n), gone, "{n}");
        }
        let _ = unsafe { super::CoInitializeEx(None, super::COINIT_APARTMENTTHREADED) };
        let l = super::programs();
        assert!(l.len() > 10 && l.iter().any(|p| p.1.ends_with("Microsoft.Windows.Explorer")));
    }
    #[test]
    fn says_what_cant_be_opened() {
        let mut o = super::Os { real: true, ..Default::default() };
        assert!(o.open(r"C:\nothing here at all\nothing.exe", ""));
        let start = std::time::Instant::now();
        while o.failed.lock().unwrap().is_empty() && start.elapsed().as_secs() < 10 {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(*o.failed.lock().unwrap(), [r"C:\nothing here at all\nothing.exe"]);
    }
}

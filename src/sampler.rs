//! Only in test builds: looks a thousand times a second at what the main thread is doing, and counts which functions it's in.
//! The step "sample 3" in a script for a window prints what the next three seconds went into.
use std::{
    collections::HashMap,
    ffi::c_void,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
use windows::Win32::System::{Diagnostics::Debug::*, Threading::*};

windows_core::link!("kernel32.dll" "system" fn GetThreadContext(of: windows::Win32::Foundation::HANDLE, to: *mut CONTEXT) -> i32);
windows_core::link!("kernel32.dll" "system" fn RtlLookupFunctionEntry(at: u64, base: *mut u64, table: *mut c_void) -> *mut c_void);
windows_core::link!("kernel32.dll" "system" fn RtlVirtualUnwind(kind: u32, base: u64, at: u64, entry: *mut c_void, c: *mut CONTEXT, data: *mut *mut c_void, frame: *mut u64, more: *mut c_void) -> *mut c_void);

#[repr(align(16))]
struct Aligned(CONTEXT);

pub struct Sampler {
    stop: Arc<AtomicBool>,
    work: std::thread::JoinHandle<Vec<Vec<u64>>>,
}
impl Sampler {
    /// Watches the thread that calls this.
    pub fn start() -> Sampler {
        let me = unsafe { GetCurrentThreadId() };
        let stop = Arc::new(AtomicBool::new(false));
        let over = stop.clone();
        let work = std::thread::spawn(move || unsafe {
            let mut all: Vec<Vec<u64>> = Vec::with_capacity(20_000);
            let Ok(h) = OpenThread(THREAD_SUSPEND_RESUME | THREAD_GET_CONTEXT | THREAD_QUERY_INFORMATION, false, me) else { return all };
            let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
            let mut stack = [0u64; 96];
            while !over.load(Ordering::Relaxed) {
                let next = std::time::Instant::now() + std::time::Duration::from_micros(500);
                let mut n = 0;
                // While it's halted nothing may be asked of the memory manager: the thread might be in the middle of it.
                if SuspendThread(h) != u32::MAX {
                    let mut c = Aligned(CONTEXT { ContextFlags: CONTEXT_FULL_AMD64, ..Default::default() });
                    if GetThreadContext(h, &mut c.0) != 0 {
                        while n < stack.len() && c.0.Rip != 0 {
                            stack[n] = c.0.Rip;
                            n += 1;
                            let mut base = 0;
                            let entry = RtlLookupFunctionEntry(c.0.Rip, &mut base, std::ptr::null_mut());
                            if entry.is_null() {
                                // A function without a stack of its own: the way back lies on top.
                                c.0.Rip = (c.0.Rsp as *const u64).read_volatile();
                                c.0.Rsp += 8;
                            } else {
                                let (mut data, mut frame) = (std::ptr::null_mut(), 0);
                                RtlVirtualUnwind(0, base, c.0.Rip, entry, &mut c.0, &mut data, &mut frame, std::ptr::null_mut());
                            }
                        }
                    }
                    ResumeThread(h);
                }
                all.push(stack[..n].to_vec());
                while std::time::Instant::now() < next {
                    std::hint::spin_loop();
                }
            }
            all
        });
        Sampler { stop, work }
    }
    /// Says where the time went. Moments in which the thread only waited don't count.
    pub fn end(self) {
        self.stop.store(true, Ordering::Relaxed);
        let all = self.work.join().unwrap_or_default();
        unsafe {
            let me = GetCurrentProcess();
            SymSetOptions(SYMOPT_UNDNAME | SYMOPT_DEFERRED_LOADS | SYMOPT_LOAD_LINES);
            let _ = SymInitializeW(me, None, true);
            let mut names: HashMap<u64, (String, String)> = HashMap::new();
            let mut name = |at: u64| -> (String, String) {
                names
                    .entry(at)
                    .or_insert_with(|| {
                        let mut m = IMAGEHLP_MODULEW64 { SizeOfStruct: size_of::<IMAGEHLP_MODULEW64>() as u32, ..Default::default() };
                        let _ = SymGetModuleInfoW64(me, at, &mut m);
                        let file = String::from_utf16_lossy(&m.ModuleName).trim_end_matches('\0').to_lowercase();
                        let mut room = [0u64; 160];
                        let s = room.as_mut_ptr() as *mut SYMBOL_INFOW;
                        (*s).SizeOfStruct = size_of::<SYMBOL_INFOW>() as u32;
                        (*s).MaxNameLen = 500;
                        let mut off = 0;
                        let said = if SymFromAddrW(me, at, Some(&mut off), s).is_ok() {
                            String::from_utf16_lossy(std::slice::from_raw_parts((*s).Name.as_ptr(), (*s).NameLen as usize))
                        } else {
                            "?".into()
                        };
                        (file, said)
                    })
                    .clone()
            };
            let (mut own, mut with, mut files): (HashMap<String, u32>, HashMap<String, u32>, HashMap<String, u32>) = Default::default();
            let mut ours: HashMap<String, u32> = HashMap::new();
            let mut chains: HashMap<String, u32> = HashMap::new();
            let mut busy = 0;
            for stack in &all {
                let Some(top) = stack.first() else { continue };
                let (file, said) = name(*top);
                let waits = ["NtWaitFor", "MsgWait", "NtUserMsgWait", "ZwWait", "NtUserGetMessage", "NtUserPeek", "NtDelay"];
                if waits.iter().any(|w| said.contains(w)) && stack.iter().take(12).any(|a| name(*a).1.contains("MsgWaitForMultipleObjects"))
                {
                    continue;
                }
                busy += 1;
                *own.entry(format!("{file}  {said}")).or_default() += 1;
                // Who asked for it: the way from the deepest function up to the first one of ours.
                let mut chain: Vec<String> = vec![];
                for a in stack {
                    let (file, said) = name(*a);
                    let ours = file.starts_with("bowerbird") || file.starts_with("cw-") || file.starts_with("cm-");
                    let step = if ours { said.chars().take(60).collect() } else { format!("{file}!{said}") };
                    if chain.last() != Some(&step) {
                        chain.push(step);
                    }
                    if ours || chain.len() > 13 {
                        break;
                    }
                }
                *chains.entry(chain.join(" < ")).or_default() += 1;
                *files.entry(file).or_default() += 1;
                let mut seen: Vec<String> = stack
                    .iter()
                    .map(|a| name(*a))
                    .filter(|n| n.0.starts_with("console") || n.0.starts_with("cw-") || n.0.starts_with("cm-"))
                    .map(|n| n.1)
                    .collect();
                // Which of our own functions was at work, and who called it.
                *ours.entry(seen.iter().take(7).map(|s| s.replace("bowerbird::", "")).collect::<Vec<_>>().join(" < ")).or_default() += 1;
                seen.sort();
                seen.dedup();
                for s in seen {
                    *with.entry(s).or_default() += 1;
                }
            }
            println!("    looked {} times, {:.1} % of them it was busy", all.len(), busy as f64 / all.len().max(1) as f64 * 100.0);
            let show = |title: &str, l: HashMap<String, u32>, many: usize| {
                let mut l: Vec<_> = l.into_iter().collect();
                l.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
                println!("    {title}");
                for (name, n) in l.into_iter().take(many) {
                    println!(
                        "      {:5.1} %  {}",
                        n as f64 / busy.max(1) as f64 * 100.0,
                        name.chars().take(if title.starts_with("who") { 700 } else { 150 }).collect::<String>()
                    );
                }
            };
            show("by file", files, 10);
            show("our own function at work", ours, 60);
            show("in the function itself", own, 34);
            show("with everything it calls", with, 60);
            show("who asked for it", chains, 14);
        }
    }
}

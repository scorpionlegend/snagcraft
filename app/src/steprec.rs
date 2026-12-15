//! Global mouse-click recorder for step-by-step guides.
//!
//! Windows uses a low-level mouse hook (`WH_MOUSE_LL`) on its own thread.
//! Other platforms report "unsupported" for now.

use std::sync::mpsc;

/// A handle to a running recorder.
pub struct Recorder {
    rx: mpsc::Receiver<(i32, i32)>,
    #[cfg(target_os = "windows")]
    thread_id: u32,
}

/// Start recording mouse clicks (left-button releases, physical screen coords).
pub fn start() -> Result<Recorder, String> {
    #[cfg(target_os = "windows")]
    {
        windows_impl::start()
    }
    #[cfg(not(target_os = "windows"))]
    {
        let (_tx, rx) = mpsc::channel();
        let _ = rx;
        Err("Step recording is currently Windows-only.".into())
    }
}

impl Recorder {
    /// Stop recording and release the hook.
    pub fn stop(&mut self) {
        #[cfg(target_os = "windows")]
        windows_impl::stop(self.thread_id);
    }

    /// Non-blocking drain of clicks recorded since the last call.
    pub fn drain(&self) -> Vec<(i32, i32)> {
        let mut out = Vec::new();
        while let Ok(p) = self.rx.try_recv() {
            out.push(p);
        }
        out
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(target_os = "windows")]
mod windows_impl {
    use std::sync::{mpsc, Mutex, OnceLock};

    use windows_sys::Win32::Foundation::{GetLastError, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, DispatchMessageW, GetMessageW, PostThreadMessageW, SetWindowsHookExW,
        TranslateMessage, UnhookWindowsHookEx, MSG, WH_MOUSE_LL, WM_LBUTTONUP, WM_QUIT,
    };

    use super::Recorder;

    static SENDER: OnceLock<Mutex<Option<mpsc::Sender<(i32, i32)>>>> = OnceLock::new();

    fn sender() -> &'static Mutex<Option<mpsc::Sender<(i32, i32)>>> {
        SENDER.get_or_init(|| Mutex::new(None))
    }

    #[repr(C)]
    struct MouseLlHookStruct {
        pt: Point,
        mouse_data: u32,
        flags: u32,
        time: u32,
        dw_extra_info: usize,
    }

    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }

    unsafe extern "system" fn hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        unsafe {
            if code >= 0 && wparam as u32 == WM_LBUTTONUP {
                let info = &*(lparam as *const MouseLlHookStruct);
                if let Ok(guard) = sender().lock()
                    && let Some(tx) = guard.as_ref()
                {
                    let _ = tx.send((info.pt.x, info.pt.y));
                }
            }
            CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
        }
    }

    pub fn start() -> Result<Recorder, String> {
        let (tx, rx) = mpsc::channel::<(i32, i32)>();
        {
            let mut guard = sender().lock().map_err(|_| "recorder lock poisoned")?;
            *guard = Some(tx);
        }

        let (ready_tx, ready_rx) = mpsc::channel::<Result<u32, String>>();
        std::thread::spawn(move || unsafe {
            let hook = SetWindowsHookExW(WH_MOUSE_LL, Some(hook_proc), std::ptr::null_mut(), 0);
            if hook.is_null() {
                let _ = ready_tx.send(Err(format!(
                    "could not install the mouse hook (error {})",
                    GetLastError()
                )));
                return;
            }
            let tid = GetCurrentThreadId();
            let _ = ready_tx.send(Ok(tid));
            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            UnhookWindowsHookEx(hook);
        });

        match ready_rx.recv_timeout(std::time::Duration::from_secs(5)) {
            Ok(Ok(tid)) => Ok(Recorder {
                rx,
                thread_id: tid,
            }),
            Ok(Err(e)) => Err(e),
            Err(_) => Err("the recorder thread did not start".into()),
        }
    }

    pub fn stop(thread_id: u32) {
        unsafe {
            let _ = PostThreadMessageW(thread_id, WM_QUIT, 0, 0);
        }
        if let Ok(mut guard) = sender().lock() {
            *guard = None;
        }
    }
}

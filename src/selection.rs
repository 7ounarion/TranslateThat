use std::{
    mem::size_of,
    thread::sleep,
    time::{Duration, Instant},
};
use windows::Win32::{
    Foundation::{HANDLE, HGLOBAL, POINT},
    System::{DataExchange::*, Memory::*},
    UI::{
        Input::KeyboardAndMouse::*,
        WindowsAndMessaging::{GetClassNameW, GetCursorPos, GetForegroundWindow},
    },
};
const UNICODE: u32 = 13;
struct Clipboard;
impl Clipboard {
    fn open() -> Result<Self, String> {
        for _ in 0..10 {
            if unsafe { OpenClipboard(None) }.is_ok() {
                return Ok(Self);
            }
            sleep(Duration::from_millis(5));
        }
        Err("Pano şu anda başka bir uygulama tarafından kullanılıyor.".into())
    }
}
impl Drop for Clipboard {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseClipboard();
        }
    }
}
pub fn read_clipboard() -> Result<Option<String>, String> {
    let _guard = Clipboard::open()?;
    unsafe {
        if IsClipboardFormatAvailable(UNICODE).is_err() {
            return Ok(None);
        }
        let h = GetClipboardData(UNICODE).map_err(|_| "Pano okunamadı.")?;
        let global = HGLOBAL(h.0);
        let size = GlobalSize(global) / 2;
        let p = GlobalLock(global) as *const u16;
        if p.is_null() {
            return Err("Pano belleği okunamadı.".into());
        }
        let data = std::slice::from_raw_parts(p, size);
        let end = data.iter().position(|&c| c == 0).unwrap_or(size);
        let text = String::from_utf16_lossy(&data[..end]);
        let _ = GlobalUnlock(global);
        Ok(Some(text))
    }
}
pub fn write_clipboard(text: &str) -> Result<(), String> {
    let _guard = Clipboard::open()?;
    let data: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
    unsafe {
        let h =
            GlobalAlloc(GMEM_MOVEABLE, data.len() * 2).map_err(|_| "Pano belleği ayrılamadı.")?;
        let p = GlobalLock(h) as *mut u16;
        if p.is_null() {
            let _ = windows::Win32::Foundation::GlobalFree(Some(h));
            return Err("Pano belleği kilitlenemedi.".into());
        }
        std::ptr::copy_nonoverlapping(data.as_ptr(), p, data.len());
        let _ = GlobalUnlock(h);
        if EmptyClipboard().is_err() || SetClipboardData(UNICODE, Some(HANDLE(h.0))).is_err() {
            let _ = windows::Win32::Foundation::GlobalFree(Some(h));
            return Err("Panoya yazılamadı.".into());
        }
    }
    Ok(())
}
pub fn capture() -> Result<Option<(String, i32, i32)>, String> {
    let backup = read_clipboard()?;
    let seq = unsafe { GetClipboardSequenceNumber() };
    let start = Instant::now();
    let modifiers = [VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN, VK_CONTROL];
    while modifiers
        .iter()
        .any(|k| unsafe { GetAsyncKeyState(k.0 as i32) } < 0)
    {
        if start.elapsed() >= Duration::from_millis(220) {
            break;
        }
        sleep(Duration::from_millis(10));
    }
    let input = |key: VIRTUAL_KEY, up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                dwFlags: if up {
                    KEYEVENTF_KEYUP
                } else {
                    KEYBD_EVENT_FLAGS(0)
                },
                ..Default::default()
            },
        },
    };
    let mut inputs: Vec<INPUT> = modifiers
        .iter()
        .filter(|k| unsafe { GetAsyncKeyState(k.0 as i32) } < 0)
        .map(|&k| input(k, true))
        .collect();
    let mut class_name = [0u16; 256];
    let class_len = unsafe { GetClassNameW(GetForegroundWindow(), &mut class_name) };
    let class_name = String::from_utf16_lossy(&class_name[..class_len.max(0) as usize]);
    let terminal = matches!(
        class_name.as_str(),
        "ConsoleWindowClass" | "CASCADIA_HOSTING_WINDOW_CLASS"
    );
    inputs.push(input(VK_CONTROL, false));
    if terminal {
        inputs.push(input(VK_SHIFT, false));
    }
    inputs.extend([
        input(VIRTUAL_KEY(0x43), false),
        input(VIRTUAL_KEY(0x43), true),
    ]);
    if terminal {
        inputs.push(input(VK_SHIFT, true));
    }
    inputs.push(input(VK_CONTROL, true));
    let sent = unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
    if sent != inputs.len() as u32 {
        unsafe {
            let mut release = vec![input(VIRTUAL_KEY(0x43), true), input(VK_CONTROL, true)];
            if terminal {
                release.push(input(VK_SHIFT, true));
            }
            SendInput(&release, size_of::<INPUT>() as i32);
        }
        return Err(
            "Seçili metin kopyalanamadı; uygulamaların yetki düzeyini kontrol edin.".into(),
        );
    }
    let start = Instant::now();
    while unsafe { GetClipboardSequenceNumber() } == seq {
        if start.elapsed() >= Duration::from_millis(250) {
            return Ok(None);
        }
        sleep(Duration::from_millis(15));
    }
    let text = read_clipboard();
    if let Some(old) = backup {
        write_clipboard(&old)?;
    } else {
        let _guard = Clipboard::open()?;
        unsafe {
            let _ = EmptyClipboard();
        }
    }
    let mut p = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut p);
    }
    Ok(text?
        .filter(|s| !s.trim().is_empty())
        .map(|s| (s, p.x, p.y)))
}

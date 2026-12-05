use std::sync::{mpsc, Arc, Mutex};
use windows::Win32::{
    Foundation::{LPARAM, WPARAM},
    System::Threading::GetCurrentThreadId,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

pub fn parse_shortcut(s: &str) -> Result<(HOT_KEY_MODIFIERS, u32), String> {
    let mut modifiers = MOD_NOREPEAT;
    let mut key = None;
    let mut has_modifier = false;
    for token in s.split('+').map(|t| t.trim().to_ascii_uppercase()) {
        let m = match token.as_str() {
            "CTRL" | "CONTROL" => Some(MOD_CONTROL),
            "ALT" => Some(MOD_ALT),
            "SHIFT" => Some(MOD_SHIFT),
            "WIN" | "SUPER" => Some(MOD_WIN),
            _ => None,
        };
        if let Some(m) = m {
            modifiers |= m;
            has_modifier = true;
            continue;
        }
        let value = match token.as_str() {
            "PRTSC" | "PRINTSCREEN" | "PRINT" | "SNAPSHOT" => 0x2c,
            "SPACE" => 0x20,
            "TAB" => 9,
            "ENTER" => 13,
            "`" | "BACKQUOTE" => 0xc0,
            t if t.len() == 1 && t.as_bytes()[0].is_ascii_alphanumeric() => t.as_bytes()[0] as u32,
            t if t.starts_with('F') => {
                let n = t[1..]
                    .parse::<u32>()
                    .map_err(|_| "Geçersiz fonksiyon tuşu.")?;
                if !(1..=12).contains(&n) {
                    return Err("F1–F12 kullanın.".into());
                }
                0x6f + n
            }
            _ => return Err("Desteklenmeyen kısayol tuşu.".into()),
        };
        if key.replace(value).is_some() {
            return Err("Yalnızca bir ana tuş seçin.".into());
        }
    }
    if !has_modifier {
        return Err("Ctrl, Alt, Shift veya Win tuşlarından en az biri gerekli.".into());
    }
    Ok((modifiers, key.ok_or("Bir ana tuş gerekli.")?))
}
type Pair = [(HOT_KEY_MODIFIERS, u32); 2];
type Registered = [Option<(HOT_KEY_MODIFIERS, u32)>; 2];
struct Request {
    pair: Option<Pair>,
    test_only: bool,
    reply: mpsc::SyncSender<Result<(), String>>,
}
pub struct Hotkeys {
    id: u32,
    tx: Mutex<mpsc::Sender<Request>>,
}
const UPDATE: u32 = WM_APP + 41;
fn register(pair: Registered, strict: bool) -> (Registered, Result<(), String>) {
    let mut registered = [None; 2];
    let mut errors = Vec::new();
    unsafe {
        let _ = UnregisterHotKey(None, 1);
        let _ = UnregisterHotKey(None, 2);
        for (i, shortcut) in pair.into_iter().enumerate() {
            if let Some((m, k)) = shortcut {
                if RegisterHotKey(None, i as i32 + 1, m, k).is_err() {
                    errors.push(format!("{}. kısayol kaydedilemedi. Başka bir uygulama kullanıyor olabilir; farklı bir kombinasyon seçin.",i+1));
                    if strict {
                        for (index, active) in registered.iter().enumerate() {
                            if active.is_some() {
                                let _ = UnregisterHotKey(None, index as i32 + 1);
                            }
                        }
                        return ([None; 2], Err(errors.join("\n")));
                    }
                } else {
                    registered[i] = Some((m, k));
                }
            }
        }
    }
    let result = if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("\n"))
    };
    (registered, result)
}
impl Hotkeys {
    pub fn start(callback: impl Fn(u32) + Send + 'static) -> Arc<Self> {
        let (tx, rx) = mpsc::channel::<Request>();
        let (ready_tx, ready_rx) = mpsc::sync_channel(1);
        std::thread::spawn(move || unsafe {
            let mut msg = MSG::default();
            let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
            let _ = ready_tx.send(GetCurrentThreadId());
            let mut current: Registered = [None; 2];
            while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                if msg.message == UPDATE {
                    while let Ok(req) = rx.try_recv() {
                        let requested = req.pair.map(|pair| pair.map(Some)).unwrap_or([None; 2]);
                        let (registered, mut result) = register(requested, req.test_only);
                        if req.test_only {
                            let (restored, restore_result) = register(current, false);
                            current = restored;
                            if let Err(error) = restore_result {
                                result = Err(match result {
                                    Ok(()) => {
                                        format!("Önceki kısayollar geri yüklenemedi. {error}")
                                    }
                                    Err(original) => format!(
                                        "{original}\nÖnceki kısayollar geri yüklenemedi. {error}"
                                    ),
                                });
                            }
                        } else {
                            current = registered;
                        }
                        let _ = req.reply.send(result);
                    }
                } else if msg.message == WM_HOTKEY {
                    callback(msg.wParam.0 as u32);
                }
            }
            let _ = register([None; 2], false);
        });
        Arc::new(Self {
            id: ready_rx.recv().expect("Hotkey thread"),
            tx: Mutex::new(tx),
        })
    }
    pub fn apply(&self, selection: &str, ocr: &str, paused: bool) -> Result<(), String> {
        self.request(selection, ocr, paused, false)
    }
    pub fn validate(&self, selection: &str, ocr: &str) -> Result<(), String> {
        self.request(selection, ocr, false, true)
    }
    fn request(
        &self,
        selection: &str,
        ocr: &str,
        paused: bool,
        test_only: bool,
    ) -> Result<(), String> {
        let a = parse_shortcut(selection)?;
        let b = parse_shortcut(ocr)?;
        if a == b {
            return Err("İki işlem için farklı kısayollar seçin.".into());
        }
        let (tx, rx) = mpsc::sync_channel(1);
        self.tx
            .lock()
            .map_err(|_| "Kısayol kilidi alınamadı.")?
            .send(Request {
                pair: if paused { None } else { Some([a, b]) },
                test_only,
                reply: tx,
            })
            .map_err(|_| "Kısayol iş parçacığı durdu.")?;
        unsafe {
            PostThreadMessageW(self.id, UPDATE, WPARAM(0), LPARAM(0))
                .map_err(|_| "Kısayol güncellemesi gönderilemedi.")?;
        }
        rx.recv_timeout(std::time::Duration::from_secs(2))
            .map_err(|_| "Kısayol güncellemesi zaman aşımına uğradı.")?
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn alt_t() {
        assert_eq!(
            parse_shortcut("Alt+T").unwrap(),
            (MOD_ALT | MOD_NOREPEAT, 0x54)
        );
    }
    #[test]
    fn snapshot() {
        for s in ["PrtSc", "PrintScreen", "Print", "Snapshot"] {
            assert_eq!(parse_shortcut(&format!("Alt+{s}")).unwrap().1, 0x2c);
        }
    }
    #[test]
    fn ctrl_shift_f1() {
        assert_eq!(
            parse_shortcut("Ctrl+Shift+F1").unwrap(),
            (MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT, 0x70)
        );
    }
    #[test]
    fn invalid() {
        for s in ["T", "Alt", "Alt+F13", "Alt+T+X", "Alt+Unknown", ""] {
            assert!(parse_shortcut(s).is_err(), "{s}");
        }
    }
    #[test]
    fn remaining_keys_and_aliases() {
        for (key, expected) in [
            ("Space", 0x20),
            ("Tab", 9),
            ("Enter", 13),
            ("Backquote", 0xc0),
            ("`", 0xc0),
            ("0", 0x30),
            ("9", 0x39),
            ("F12", 0x7b),
        ] {
            assert_eq!(
                parse_shortcut(&format!("Control+Super+{key}")).unwrap(),
                (MOD_CONTROL | MOD_WIN | MOD_NOREPEAT, expected)
            );
        }
    }
}

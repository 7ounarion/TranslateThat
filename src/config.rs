use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct AppConfig {
    pub theme: String,
    pub autostart: bool,
    pub paused: bool,
    pub shortcut_selection: String,
    pub shortcut_ocr: String,
    pub engine: String,
    pub gemini_api_key: String,
    pub groq_api_key: String,
    pub local_url: String,
    pub local_model: String,
}
impl Default for AppConfig {
    fn default() -> Self {
        Self {
            theme: "dark".into(),
            autostart: true,
            paused: false,
            shortcut_selection: "Alt+T".into(),
            shortcut_ocr: "Alt+PrtSc".into(),
            engine: "free".into(),
            gemini_api_key: String::new(),
            groq_api_key: String::new(),
            local_url: "http://127.0.0.1:1234/v1".into(),
            local_model: String::new(),
        }
    }
}
fn path() -> Result<PathBuf, String> {
    let root =
        std::env::var("APPDATA").map_err(|_| "APPDATA bulunamadı; ayarlar kaydedilemedi.")?;
    let root = PathBuf::from(root);
    if !root.is_absolute() {
        return Err("APPDATA mutlak bir yol olmalıdır.".into());
    }
    Ok(root.join("TranslateThat").join("config.json"))
}
impl AppConfig {
    pub fn load() -> Result<Self, String> {
        let p = path()?;
        match fs::read(&p) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|_| {
                let backup = p.with_extension("json.bak");
                match fs::copy(&p, &backup) {
                    Ok(_) => "Ayar dosyası geçerli JSON değil. Eski dosya config.json.bak olarak korundu; varsayılan ayarlar kullanılıyor.".to_owned(),
                    Err(_) => "Ayar dosyası geçerli JSON değil ve config.json.bak yedeği oluşturulamadı; başlangıç kaydı değiştirilmedi.".to_owned(),
                }
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(_) => Err("Ayar dosyasına erişilemiyor.".into()),
        }
    }
    pub fn save(&self) -> Result<(), String> {
        let p = path()?;
        fs::create_dir_all(p.parent().unwrap()).map_err(|_| "Ayar klasörü oluşturulamadı.")?;
        let bytes = serde_json::to_vec_pretty(self).map_err(|_| "Ayarlar kodlanamadı.")?;
        // Same-directory rename prevents partially written JSON after interruption.
        let temp = p.with_extension("tmp");
        fs::write(&temp, bytes).map_err(|_| "Ayarlar yazılamadı.")?;
        fs::rename(temp, p).map_err(|_| "Ayarlar kaydedilemedi.".into())
    }
    pub fn view(&self) -> serde_json::Value {
        serde_json::json!({"theme":self.theme,"autostart":self.autostart,"paused":self.paused,
            "shortcut_selection":self.shortcut_selection,"shortcut_ocr":self.shortcut_ocr,
            "engine":self.engine,"local_url":self.local_url,"local_model":self.local_model,
            "has_gemini_key":!self.gemini_api_key.is_empty(),"gemini_key_hint":mask_key(&self.gemini_api_key),
            "has_groq_key":!self.groq_api_key.is_empty(),"groq_key_hint":mask_key(&self.groq_api_key)})
    }
}
pub fn mask_key(key: &str) -> String {
    let chars: Vec<_> = key.chars().collect();
    if chars.is_empty() {
        String::new()
    } else if chars.len() < 12 {
        "••••".into()
    } else {
        format!(
            "{}••••{}",
            chars[..4].iter().collect::<String>(),
            chars[chars.len() - 4..].iter().collect::<String>()
        )
    }
}
pub fn sync_autostart(enabled: bool) -> Result<(), String> {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Run")
        .map_err(|_| "Başlangıç kaydına erişilemiyor.")?;
    if enabled {
        let exe = std::env::current_exe().map_err(|_| "Uygulama yolu bulunamadı.")?;
        key.set_value("TranslateThat", &format!("\"{}\"", exe.display()))
            .map_err(|_| "Başlangıç kaydı yazılamadı.".into())
    } else {
        match key.delete_value("TranslateThat") {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(_) => Err("Başlangıç kaydı silinemedi.".into()),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn defaults() {
        let c: AppConfig = serde_json::from_str("{}").unwrap();
        assert!(c.autostart);
        assert_eq!(c.shortcut_ocr, "Alt+PrtSc");
    }
    #[test]
    fn masking() {
        assert_eq!(mask_key(""), "");
        assert_eq!(mask_key("short"), "••••");
        assert_eq!(mask_key("abcdefghijklmnop"), "abcd••••mnop");
    }
    #[test]
    fn view_never_contains_secrets() {
        let mut c = AppConfig::default();
        c.gemini_api_key = "example-secret-value".into();
        let v = c.view();
        assert!(v.get("gemini_api_key").is_none());
        assert!(!v.to_string().contains("example-secret-value"));
    }
}

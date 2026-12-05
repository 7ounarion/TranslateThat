use crate::snip::Capture;
use windows::{
    core::HSTRING,
    Globalization::Language,
    Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap},
    Media::Ocr::OcrEngine,
    Security::Cryptography::CryptographicBuffer,
};
#[link(name = "combase", kind = "raw-dylib")]
extern "system" {
    fn RoInitialize(kind: u32) -> i32;
    fn RoUninitialize();
}
struct Apartment(bool);
impl Drop for Apartment {
    fn drop(&mut self) {
        if self.0 {
            unsafe {
                RoUninitialize();
            }
        }
    }
}
pub fn recognize(capture: &Capture) -> Result<String, String> {
    let hr = unsafe { RoInitialize(1) };
    let rpc_changed_mode = 0x80010106u32 as i32;
    if hr < 0 && hr != rpc_changed_mode {
        return Err("Windows OCR iş parçacığı başlatılamadı.".into());
    }
    let _apartment = Apartment(hr >= 0);
    let mut bytes = capture.bytes.clone();
    let mut w = capture.width;
    let mut h = capture.height;
    if h < 64 {
        let mut scaled = vec![0; (w * h * 16) as usize];
        for y in 0..h * 2 {
            for x in 0..w * 2 {
                let src = ((y / 2 * w + x / 2) * 4) as usize;
                let dst = ((y * w * 2 + x) * 4) as usize;
                scaled[dst..dst + 4].copy_from_slice(&bytes[src..src + 4]);
            }
        }
        bytes = scaled;
        w *= 2;
        h *= 2;
    }
    let run = || -> windows::core::Result<String> {
        let max = OcrEngine::MaxImageDimension()?;
        if w > max || h > max {
            return Err(windows::core::Error::new(
                windows::core::HRESULT(0x80070057u32 as i32),
                "Seçim OCR boyut sınırını aşıyor; daha küçük alan seçin.",
            ));
        }
        let buffer = CryptographicBuffer::CreateFromByteArray(&bytes)?;
        let bitmap = SoftwareBitmap::CreateCopyWithAlphaFromBuffer(
            &buffer,
            BitmapPixelFormat::Bgra8,
            w as i32,
            h as i32,
            BitmapAlphaMode::Ignore,
        )?;
        let engine = OcrEngine::TryCreateFromUserProfileLanguages().or_else(|_| {
            OcrEngine::TryCreateFromLanguage(&Language::CreateLanguage(&HSTRING::from("en-US"))?)
        })?;
        let result = engine.RecognizeAsync(&bitmap)?.join()?;
        let mut lines = Vec::new();
        for line in result.Lines()? {
            lines.push(line.Text()?.to_string());
        }
        Ok(lines.join("\n").trim().to_owned())
    };
    run().map_err(|e|format!("Windows OCR kullanılamadı. Windows dil ayarlarında İngilizce/Türkçe OCR dil paketini kontrol edin. {}",e.message()))
}

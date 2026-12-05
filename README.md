# TranslateThat

A small Windows tray application for English ↔ Turkish translation. Translate selected text with **Alt+T**, or drag a screen region with **Alt+PrtSc** and recognize it with Windows OCR. The compact result card supports copying, dark/light themes, and explanations of idioms and slang when an AI provider is connected.

## Features

- Selection capture with Unicode clipboard backup and restore.
- Native screen selection across multiple monitors; Escape or right-click cancels.
- Windows OCR runs locally. Only the recognized text is sent to the selected translation provider.
- Automatic EN → TR / TR → EN direction.
- Google GTX without a key, Gemini 3.8 Flash, Groq GPT-OSS 120B, or local LM Studio/Ollama.
- Customizable global shortcuts, pause toggle, and optional startup registration.
- Tray-only windows, compact settings panel, click-to-copy results.

Google GTX is an unofficial endpoint with no availability guarantee. Dictionary alternatives are not a substitute for contextual AI explanations. Cloud providers may enforce quotas, billing requirements, or regional availability; check their terms. A local model can translate without sending text to a cloud provider.

## Run

Windows 10/11 with Microsoft Edge WebView2 Runtime is required. Install an English or Turkish OCR language pack in Windows language settings if recognition is unavailable. Run `translate-that.exe`; right-click its tray icon → **Ayarlar...** to configure it. There is no taskbar window. Launching a second instance opens the existing settings panel.

| Shortcut / action | Behavior |
| --- | --- |
| Alt+T | Translate selected text |
| Alt+PrtSc | Drag a region and translate recognized text |
| Escape / right-click during selection | Cancel screen capture |
| Escape / click outside the result | Hide the result |
| Click the translation | Copy it to the clipboard |

Change shortcuts by clicking their buttons in settings and pressing a combination. Global shortcuts pause while recording; Escape cancels. Elevated applications may require matching application privileges for simulated copy to work. Clipboard restoration preserves Unicode text, not all rich clipboard formats.

## Connect AI

1. Choose **Gemini Flash (Ücretsiz AI)** or **Groq AI (Ücretsiz)** in settings.
2. Click **1. Ücretsiz Anahtar Al ↗** to open [Google AI Studio](https://aistudio.google.com/apikey) or [Groq Console](https://console.groq.com/keys).
3. Create a key on the provider page and copy it.
4. Click **2. Panodan Yapıştır ve Doğrula**. The app tests a real translation before saving it. Alternatively, use **Elle gir**.

For a local model, start the OpenAI-compatible server in LM Studio (port 1234) or Ollama (port 11434), load a model, choose **Yerel AI**, and click **Yerel Modeli Otomatik Bul**. The first responding server with a listed model is saved.

Settings and provider keys are stored in `%APPDATA%\TranslateThat\config.json`. The settings UI receives only masked key hints. Keys are stored as plain text on disk under your Windows account; protect that account and do not share this file. Cloud translation sends the selected/recognized text to the chosen provider. Missing Gemini/Groq credentials fall back to Google GTX with a setup reminder. OCR itself uses no cloud service. Autostart uses the current executable path under the current user's Windows Run registry key; turn it off before moving or deleting the executable.

## Build

Install Rust and the Windows build tools for your Rust target (MSVC Build Tools and Windows SDK for the standard Windows toolchain). WebView2 Runtime is required to run the app. From the repository root:

```powershell
cargo test
cargo build --release
```

Output: `target\release\translate-that.exe`. Unit tests exercise shortcut parsing (including the real `VK_SNAPSHOT` mapping), secret masking, configuration defaults, translation response parsing, local endpoint validation, and clipboard API key prefixes. Live provider and desktop workflows require a Windows session and configured services; they are not contacted by unit tests.

## Türkçe

TranslateThat, Windows sistem tepsisinde çalışan EN ↔ TR çeviri ve ekran OCR aracıdır. **Alt+T** seçili metni, **Alt+PrtSc** fareyle seçilen ekran alanındaki yazıyı çevirir. Windows OCR yerel çalışır; çeviri için yalnızca metin seçili servise gönderilir. Argo, deyim açıklaması ve doğal İngilizce varyantlar için Gemini, Groq veya yerel AI seçin. Google anahtarsız modunda mevcut sözlük alternatifleri gösterilir.

Kurulum: WebView2 Runtime ve uygun Windows OCR dil paketini yükleyin, uygulamayı çalıştırın ve tepsi simgesine sağ tıklayıp **Ayarlar...** seçin. Ücretsiz AI bağlantısı için motoru seçin → **1. Ücretsiz Anahtar Al ↗** → sağlayıcıda anahtar oluşturup kopyalayın → **2. Panodan Yapıştır ve Doğrula**. Sağlayıcıların ücretsiz kullanım kotaları ve koşulları geçerlidir. Yerel AI için LM Studio/Ollama sunucusunu başlatıp **Yerel Modeli Otomatik Bul** tuşuna basın.

Tema, başlangıçta çalıştırma ve kısayollar ayarlardan değişir; tepsi menüsünden kısayollar duraklatılabilir veya uygulamadan çıkılabilir. Ayarlar yalnızca `%APPDATA%\TranslateThat\config.json` içinde tutulur; API anahtarları diskte açık metindir, arayüze maskeli gönderilir. Yukarıdaki PowerShell komutlarıyla test ve release derlemesi yapılır.

## License

[MIT](LICENSE).

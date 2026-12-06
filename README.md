# TranslateThat

TranslateThat, Windows sistem tepsisinde çalışan hafif bir masaüstü çeviri aracıdır. Seçili metni **Alt + T** ile, ekrandaki seçilemeyen görsel yazıları **Alt + PrtSc** ile anında çift yönlü **EN ↔ TR** çevirir.

![TranslateThat Arayüzü](docs/preview.png)

## Hızlı Kurulum (1 Dakika)

**Seçenek A — Tek Tık Kurulum (Önerilen)**

[TranslateThat-Setup-v0.2.0.exe İndir](https://github.com/7ounarion/TranslateThat/releases/latest/download/TranslateThat-Setup-v0.2.0.exe)

İndirip çift tıklayın. Kurulum bittiğinde uygulama sağ alttaki gizli simgelere yerleşir; görev çubuğunda ayrı bir pencere açılmaz. Windows SmartScreen “Bilinmeyen yayıncı” uyarısı çıkarsa **Ek bilgi → Yine de çalıştır** seçin.

**Seçenek B — Kurulumsuz Taşınabilir ZIP**

[TranslateThat-Portable-v0.2.0-win64.zip İndir](https://github.com/7ounarion/TranslateThat/releases/latest/download/TranslateThat-Portable-v0.2.0-win64.zip)

ZIP dosyasını bir klasöre çıkarıp **translate-that.exe** dosyasını çalıştırın. **WebView2Loader.dll aynı klasörde kalmalıdır.**

İlk çeviri için anahtar veya hesap gerekmez: metni seçip **Alt + T** tuşlarına basın.

## Nasıl Kullanılır?

| Kısayol veya işlem | Ne yapar? |
| --- | --- |
| **Alt + T** | Seçili İngilizce metni Türkçeye, Türkçe metni otomatik İngilizceye çevirir. Tek kelimelerde de yönü otomatik belirler. |
| **Alt + PrtSc** | Spotify, video veya resim üzerindeki seçilemeyen yazıyı çerçeveye almanızı sağlar; Windows OCR yazıyı okur ve uygulama çevirir. |
| **EN → TR ⇄** / **TR → EN ⇄** düğmesi veya **Tab** | Çevrilmiş metni tekrar İngilizceye veya ters yönde Türkçeye çevirir. |
| Çeviri metnine **sol tık** | Çeviriyi panoya kopyalar. |
| **Esc** veya kartın dışına tıklama | Çeviri kartını kapatır. |
| Sağ alt tepsi simgesine **sağ tık → Ayarlar...** | Karanlık/aydınlık temayı, başlangıçta çalışmayı, kısayolları ve çeviri motorunu değiştirir. |

Tersine çeviri, karttaki son çeviri metnini kullanır. Örneğin İngilizceden Türkçeye çevirdiğiniz bir cümleyi **⇄** ile doğal İngilizceye geri çevirebilir, yeniden basarak yönü tekrar değiştirebilirsiniz.

Ekran alanı seçerken **Esc** veya **sağ tık** işlemi iptal eder. Kısayolu değiştirmek için Ayarlar'daki ilgili düğmeye tıklayıp yeni tuş birleşimine basın; **Esc** ile vazgeçin. Tepsi menüsünden kısayolları duraklatabilir veya uygulamadan çıkabilirsiniz.

## Argo, Deyim ve Sokak Ağzı İçin Ücretsiz AI Bağlama (İsteğe Bağlı)

Uygulama kurulumdan hemen sonra **anahtarsız Google** moduyla çalışır. Şarkı adları, deyimler ve argo için bağlamı açıklayan, doğal İngilizce alternatifler sunan bir AI motoru seçebilirsiniz.

**Gemini 3.8 Flash veya Groq bağlamak için:**

1. Tepsi simgesine sağ tıklayıp **Ayarlar...** seçin.
2. **Çeviri motoru** alanından **Gemini Flash (Ücretsiz AI)** veya **Groq AI (Ücretsiz)** seçin.
3. **1. Ücretsiz Anahtar Al ↗** düğmesine basın. Açılan sağlayıcı sayfasında hesabınızla giriş yapın, **Create API key** ile anahtar oluşturup kopyalayın.
4. Uygulamaya dönüp **2. Panodan Yapıştır ve Doğrula** düğmesine basın. Uygulama gerçek bir çeviriyle anahtarı doğrular ve kaydeder. “Bağlandı” bilgisini gördüğünüzde kullanıma hazırdır.

Anahtar sayfaları: [Google AI Studio](https://aistudio.google.com/apikey) · [Groq Console](https://console.groq.com/keys). Ücretsiz kullanım sağlayıcının kota ve erişim koşullarına bağlıdır. Anahtarı isterseniz **Elle gir** alanından da ekleyebilirsiniz.

**Tamamen çevrimdışı kullanım — LM Studio / Ollama:**

1. LM Studio veya Ollama'da bir model indirip yükleyin.
2. Yerel sunucuyu başlatın: LM Studio için `http://127.0.0.1:1234/v1`, Ollama için `http://127.0.0.1:11434/v1` adresindeki OpenAI uyumlu hizmet kullanılmalıdır.
3. Ayarlar'da **Yerel AI → Yerel Modeli Otomatik Bul** seçin. Uygulama yanıt veren ilk sunucudaki modeli kaydeder.

Model indirildikten ve yerel sunucu açıldıktan sonra çeviri için internet bağlantısı gerekmez.

## Teknik Bilgiler, Gizlilik ve Kaynaktan Derleme

**Gereksinimler ve mimari:** Windows 10/11 ve Microsoft Edge WebView2 gerekir. Uygulama Rust ve Tauri ile çalışır; kompakt kart ve ayarlar arayüzü HTML, CSS ve JavaScript kullanır. Metin seçimi pano üzerinden alınır; Unicode pano metni yedeklenip geri yüklenir. Zengin biçimli pano içeriklerinin tamamı korunmaz. Ekran alanı seçimi ve Windows OCR yerel çalışır. OCR kullanılamıyorsa Windows dil ayarlarından uygun İngilizce veya Türkçe OCR dil paketini yükleyin.

**Gizlilik:** Ayarlar yalnızca `%APPDATA%\TranslateThat\config.json` dosyasında tutulur; API anahtarları arayüze maskeli gönderilir. Anahtarlar bu dosyada açık metin olarak saklandığından dosyayı paylaşmayın. Google, Gemini veya Groq kullanılırken yalnızca seçilen ya da OCR ile okunan metin ilgili çeviri servisine gönderilir; ekran görüntüsü gönderilmez. Yerel AI seçildiğinde metin bilgisayarınızdaki sunucuda işlenir. Gemini/Groq anahtarı eklenmemişse uygulama Google moduna döner ve bağlantı hatırlatması gösterir.

**Çalışma ayrıntıları:** Anahtarsız Google GTX bağlantısı resmî bir API değildir; hizmetin kullanılabilirliği değişebilir. Başlangıçta çalışma, mevcut çalıştırılabilir dosyanın yolunu Windows kullanıcı başlangıç kaydına ekler. Taşınabilir klasörü taşımadan veya silmeden önce bu ayarı kapatın. Yönetici yetkisiyle çalışan bir uygulamadan metin almak için eşleşen yetkiler gerekebilir.

**Kaynaktan derleme:** Rust, MSVC Build Tools ve Windows SDK kurulu olmalıdır. Proje kökünde çalıştırın:

```powershell
cargo test
cargo build --release
```

Çalıştırılabilir dosya `target\release\translate-that.exe` altında oluşur. Birim testleri dil yönlendirmesini, yanıt ayrıştırmayı, kısayolları ve ayar güvenliğini denetler; canlı servis, OCR ve masaüstü etkileşimleri ayrıca Windows üzerinde denenmelidir.

Lisans: [MIT](LICENSE).

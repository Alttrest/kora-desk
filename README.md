# Kora Desk

[![Windows build](https://github.com/Alttrest/kora-desk/actions/workflows/windows.yml/badge.svg)](https://github.com/Alttrest/kora-desk/actions/workflows/windows.yml)

Windows 11 için Rust ve `iced` ile geliştirilmiş bağımsız bir Codex masaüstü istemcisi. Arayüz yerel olarak çizilir. Sohbet, dosya önizleme ve düzenleme aynı pencerededir.

> Kora Desk, OpenAI'nin resmî Codex uygulaması değildir. Çalışmak için bilgisayarınızda kurulu ve oturum açılmış `codex` komutuna ihtiyaç duyar.

## İndir ve çalıştır

1. [Releases](https://github.com/Alttrest/kora-desk/releases) sayfasından en yeni Windows EXE dosyasını indirin.
2. Codex CLI kurulu olmalı. Terminalde `codex --version` komutu çalışmalıdır.
3. EXE dosyasını açın. Gerekirse uygulamadaki **ChatGPT ile giriş yap** düğmesini kullanın.

Kurulum paketi veya otomatik güncelleme henüz yoktur. İndirilen EXE tek başına çalışır, ancak Codex CLI bağımlılığı vardır.

## Özellikler

- Üç panelli çalışma alanı. Sol tarafta sohbetler, ortada mesajlar, sağda dosyalar bulunur.
- Kalıcı `codex app-server --stdio` bağlantısı, akan yanıtlar, turu durdurma ve işlem onayları.
- Geçmiş sohbetleri okuma ve uygun olduğunda aynı sohbeti sürdürme.
- Hesabın sunduğu modeller ve düşünme düzeyleri arasında seçim.
- Hesabın sunduğu kullanım limitlerini ve kredileri görüntüleme.
- Çoklu dosya sekmeleri, sözdizimi vurgulu önizleme ve yalnızca ihtiyaç duyulduğunda açılan düzenleyici. Kaydetmek için `Ctrl+S` kullanılabilir.
- SVG simgeler, ince kaydırma çubukları ve Windows için özel pencere çubuğu.

Başka bir Codex istemcisi bir sohbetin yazma yetkisini elinde tutuyorsa, Kora Desk o sohbeti salt okunur açar. **Devam et** düğmesi yazma bağlantısını yeniden dener.

## Kaynaktan derle

Windows 11 ve Rust araç zinciri gerekir.

```powershell
cargo build --release
```

EXE dosyası `target/release/kora-desk.exe` konumuna yazılır. Yerel Codex CLI PATH üzerinde bulunmalıdır.

Her `main` güncellemesinde ve pull request'te GitHub Actions, Windows üzerinde biçim kontrolü, release testleri ve EXE derlemesi çalıştırır. Derlenen EXE iş akışının artifact bölümünden alınabilir.

## Test ve performans

```powershell
cargo test --release -- --nocapture
```

2026-12-21 tarihinde Windows 11 üzerinde yapılan tek ölçümde 5 test geçti. Önbelleğe alınmış SVG simgelerinden 100.000 widget oluşturma çağrısı 3,47 ms sürdü. Proje klasöründe 100 sınırlandırılmış dosya ağacı taraması 115,86 ms sürdü. Bu değerler makineye ve klasör içeriğine göre değişir; genel performans garantisi değildir.

SVG kaynakları ilk kullanımda bir kez oluşturulur ve sonraki çizimlerde önbellekten alınır. Dosya düzenleyicisi dosya seçilip **Düzenle** düğmesine basılınca açılır. Dosya ağacı 100 öğe ile sınırlandırılmıştır.

## Proje yapısı

| Dosya | Görevi |
| --- | --- |
| `src/main.rs` | Pencere, uygulama durumu, sohbet ve dosya panelleri |
| `src/backend.rs` | Codex uygulama sunucusuyla iletişim |
| `src/auth.rs` | Tarayıcıda hesap girişi |
| `src/design.rs` | Renkler ve bileşen stilleri |
| `src/icons.rs` | SVG simgeler ve önbellek |

## Bilinen sınırlar

- İkili dosyalar uygulama içinde önizlenmez.
- Görsel ekleri, diff kartları, otomasyonlar ve gerçek zamanlı dosya değişimi henüz uygulanmadı.
- Pencere arayüzü referans uygulamayla birebir aynı değildir.
- Yüksek kontrast görünümünde bazı açık tema ayrıntıları bulunabilir.

Kodun kullanımı için bu depoda bir lisans verilmemiştir.

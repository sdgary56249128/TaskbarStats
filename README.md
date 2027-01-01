# TaskbarStats

[English](#english) | 繁體中文

Windows 11 工具列效能小工具。在工具列以圓環顯示網速、CPU、GPU、VRAM 與 RAM 用量，點擊後向上展開詳細面板。

![預覽](docs/preview-zh.png)

*示意圖，數值與程式名稱為範例資料。*

**[下載最新版](https://github.com/sdgary56249128/TaskbarStats/releases/latest)**

單一執行檔，不需安裝、驅動程式或管理員權限。唯一的網路連線是啟動時向 GitHub 檢查一次新版本，不傳送電腦資訊，可在選單關閉。

## 使用

執行 `TaskbarStats.exe`。左鍵展開面板，點網速圓環切換 MB/s 與 Mbps，右鍵開啟設定，中鍵切換精簡／完整樣式，左右拖曳可調整位置。右鍵選單的「工具列顯示項目」可選擇要顯示哪幾個圓環。

程式沒有數位簽章，首次執行時 Windows SmartScreen 或防毒軟體可能提出警告。不放心可自行閱讀原始碼並建置。

## 功能

- CPU、GPU、RAM、網路、磁碟、UPS、USB 的詳細頁面
- 可釘選整塊面板或只選其中幾個元件（CPU、GPU、RAM、網路、磁碟、UPS、USB、排行），成為獨立視窗，放在任何螢幕並記住位置，可同時釘選多個
- 排行中點選程式可結束處理程序（需二次確認，系統必要程序不提供）
- 警示通知：GPU 或磁碟過熱、磁碟空間不足、市電中斷、UPS 負載過高或電量偏低
- 繁體中文與英文介面，預設依系統語言
- 有新版本時通知，點擊開啟下載頁，不會自動下載或安裝
- 圓環嵌在工具列內，隨工具列一起移動與隱藏
- 速度固定以 MB/s（或 Mbps）顯示
- 依各螢幕縮放比例調整大小；工具列空間不足時自動縮短

## 建置

以 Rust 撰寫，沒有使用任何第三方套件。安裝 [Rust](https://rustup.rs)（`x86_64-pc-windows-gnu` 工具鏈，不需要 Visual Studio）後執行 `build.cmd`。

版號為「年.月.日.當天第幾版」，定義在 `src/main.rs` 的 `VER`。

## 限制

- 不顯示 CPU 溫度（需要核心驅動程式）
- GPU 使用率、VRAM 與溫度透過 Windows 讀取，理論上支援各廠牌，但只在 NVIDIA 上驗證過；瓦數、核心時脈與風扇僅支援 NVIDIA
- UPS 需支援標準 USB HID Power Device 介面
- 僅在一台 Windows 11 電腦上測試過；Windows 10 未測試

設定存於 `%LOCALAPPDATA%\TaskbarStats`。若 exe 旁已有 `settings.ini`，則改用該檔案。移除時先在選單關閉「開機自動啟動」，再刪除 exe 與該資料夾。

## 回報問題

請到 [Issues](https://github.com/sdgary56249128/TaskbarStats/issues) 說明 Windows 版本、GPU 與螢幕縮放比例。若有 `error.log`（與設定檔同一資料夾）請一併附上。

授權：[MIT](LICENSE)

## English

A performance widget for the Windows 11 taskbar. Rings show network speed, CPU, GPU, VRAM and RAM usage; click to open a detailed panel.

![Preview](docs/preview-en.png)

*Illustration with sample values and process names.*

**[Download the latest release](https://github.com/sdgary56249128/TaskbarStats/releases/latest)**

Single executable. No installer, driver or administrator rights. The only network connection is one check for a new version on GitHub at startup; it sends no system information and can be turned off in the menu.

**Use:** run `TaskbarStats.exe`. Left-click opens the panel, clicking the network ring switches between MB/s and Mbps, right-click opens settings, middle-click switches between compact and full view, and dragging moves the widget. "Show on taskbar" in the menu selects which rings appear. The file is not code-signed, so SmartScreen or antivirus software may show a warning.

**Features:** detail pages for CPU, GPU, RAM, network, drives, UPS and USB; the whole panel or only selected components can be pinned on any display; rings are embedded in the taskbar and move with it; ending a process from the lists; alerts for heat, low disk space and power outages; update notifications; Traditional Chinese and English.

**Build:** written in Rust with no third-party crates. Install [Rust](https://rustup.rs) (the `x86_64-pc-windows-gnu` toolchain, no Visual Studio needed) and run `build.cmd`.

**Limits:** no CPU temperature; GPU usage, VRAM and temperature come from Windows and should work on any brand but have only been verified on NVIDIA; power, core clock and fan are NVIDIA only; tested on one Windows 11 PC; Windows 10 is untested. Settings are stored in `%LOCALAPPDATA%\TaskbarStats`.

**Feedback:** open an [issue](https://github.com/sdgary56249128/TaskbarStats/issues) with your Windows version, GPU and display scaling. Attach `error.log` from the settings folder if there is one.

License: [MIT](LICENSE)

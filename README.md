# TaskbarStats

[English](#english) | 繁體中文

Windows 11 工具列效能小工具。在工具列以圓環顯示網速、CPU、GPU、VRAM 與 RAM 用量，點擊後向上展開詳細面板。

![預覽](docs/preview-zh.png)

*示意圖，數值與程式名稱為範例資料。*

**[下載最新版](https://github.com/sdgary56249128/TaskbarStats/releases/latest)**

單一執行檔，不需安裝、驅動程式或管理員權限。唯一的網路連線是啟動時向 GitHub 檢查一次新版本，不傳送電腦資訊，可在選單關閉。

## 使用

執行 `TaskbarStats.exe`。左鍵點圓環開啟總覽，中鍵直接進入該項目的詳細頁，右鍵開啟設定（可切換 MB/s 與 Mbps），滑鼠停留則顯示簡短數值。圓環預設固定在通知區旁，需要移動時在右鍵選單的「更多設定」開啟「拖曳移動圓環」。右鍵選單的「工具列顯示項目」可選擇要顯示哪幾個圓環。

程式沒有數位簽章，首次執行時 Windows SmartScreen 或防毒軟體可能提出警告。不放心可自行閱讀原始碼並建置。

## 功能

- CPU、GPU、RAM、網路、磁碟、UPS、USB 的詳細頁面
- 從總覽把任一張卡片拖出來就會釘選成獨立視窗，可放在任何螢幕並記住位置；點一下展開詳細頁，拖回總覽即歸位。整塊總覽或詳細頁也能釘選
- 釘選的視窗可選卡片或透明，單張卡片還可選膠囊；透明時文字會依背景亮度改為白色或深色。也可調整不透明度，或讓滑鼠穿透
- 面板可選「無底框」（卡片直接浮在桌面上）或「底框」；右鍵可選擇總覽要顯示哪些元件
- 排行中點選程式可結束處理程序（需二次確認，系統必要程序不提供）
- 總覽的排行可切換 CPU、RAM、VRAM，點標題可摺疊成一行
- 走勢圖可切換 3 分鐘、1 小時、24 小時（只存在記憶體，結束程式後重新累積）
- 裝置電量：藍牙裝置、Xbox 手把、透過 Logitech 接收器連線的滑鼠與鍵盤、筆電
- 警示通知：GPU 或磁碟過熱、磁碟空間不足、VRAM 即將用盡、裝置電量偏低、市電中斷、UPS 負載過高或電量偏低；各項門檻可調整或關閉
- 快捷鍵開啟面板，按鍵可自訂（預設 Win + Alt + S，預設關閉）；設定時只在選單視窗內讀取按鍵，不監聽其他程式的輸入
- 支援深色與淺色工具列
- 繁體中文與英文介面，預設依系統語言
- 有新版本時通知，點擊開啟下載頁，不會自動下載或安裝
- 圓環嵌在工具列內，隨工具列一起移動與隱藏；面板也會在工具列自動隱藏且游標離開後收起
- 速度固定以 MB/s（或 Mbps）顯示
- 依各螢幕縮放比例調整大小；工具列空間不足時自動縮短

## 建置

以 Rust 撰寫，沒有使用任何第三方套件。安裝 [Rust](https://rustup.rs)（`x86_64-pc-windows-gnu` 工具鏈，不需要 Visual Studio）後執行 `build.cmd`。

版號為「年.月.日.當天第幾版」，定義在 `src/main.rs` 的 `VER`。

## 限制

- 不顯示 CPU 溫度（需要核心驅動程式）
- GPU 使用率、VRAM 與溫度透過 Windows 讀取，理論上支援各廠牌，但只在 NVIDIA 上驗證過；瓦數、核心時脈與風扇僅支援 NVIDIA
- 裝置電量僅以 Logitech MX Master 3 與使用無線接收器的 Xbox One 手把（只有低／中／高）驗證過；藍牙手把與筆電電池尚未實機測試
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

**Use:** run `TaskbarStats.exe`. Left-click a ring to open the overview, middle-click opens that item's detail page, right-click opens settings (including MB/s or Mbps), and hovering shows brief values. The rings stay beside the notification area; turn on "Drag to move rings" under "More settings" to move them. "Show on taskbar" in the menu selects which rings appear. The file is not code-signed, so SmartScreen or antivirus software may show a warning.

**Features:** detail pages for CPU, GPU, RAM, network, drives, UPS and USB; drag any card out of the overview to pin it as its own window on any display, click it to expand its detail page, and drop it back to return it; pinned windows can be cards or transparent, and single cards also capsules; panels with or without a frame; selectable overview components; a foldable app ranking; rings are embedded in the taskbar and move with it; ending a process from the lists; graphs for 3 minutes, 1 hour and 24 hours; battery level of Bluetooth devices, Xbox controllers, Logitech receiver devices and laptops; adjustable alerts for heat, low disk space, VRAM, device battery and power outages; optional customizable hotkey (Win + Alt + S by default; keys are read only inside the menu window while you set it); CPU, RAM and VRAM rankings on the overview; opacity and click-through for pinned panels; light and dark taskbars; update notifications; Traditional Chinese and English.

**Build:** written in Rust with no third-party crates. Install [Rust](https://rustup.rs) (the `x86_64-pc-windows-gnu` toolchain, no Visual Studio needed) and run `build.cmd`.

**Limits:** no CPU temperature; GPU usage, VRAM and temperature come from Windows and should work on any brand but have only been verified on NVIDIA; power, core clock and fan are NVIDIA only; device battery verified only with a Logitech MX Master 3 and an Xbox One controller on the wireless adapter (low/medium/high only); tested on one Windows 11 PC; Windows 10 is untested. Settings are stored in `%LOCALAPPDATA%\TaskbarStats`.

**Feedback:** open an [issue](https://github.com/sdgary56249128/TaskbarStats/issues) with your Windows version, GPU and display scaling. Attach `error.log` from the settings folder if there is one.

License: [MIT](LICENSE)

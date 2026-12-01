# Fixed Lite notification icons

These unmodified ICO files come from `TrafficMonitor/TrafficMonitor/res/` at
host commit `930f17533d6098989ebad62f210aa97d75ef174b`. The upstream license is
preserved in `LICENSE` in this directory.

`3.ico` is also the application's embedded executable/window icon (`app.rc`).
Its nine original 32-bit images cover 16, 20, 24, 28, 32, 48, 64, 128 and 256 px;
no separate runtime icon file is required.

The order is the actual `m_notify_icons` assignment in
`TrafficMonitorDlg.cpp:1121–1126`, also used by the six-item icon selection UI.
Do not reorder these files when mapping a retained `notify_icon_selected`.

| Native index / embedded file | Upstream filename | SHA256 |
| --- | --- | --- |
| 0 / `0.ico` | `notifyicon.ico` | `3C36E57979D161D9831F5890FFAEE0FD34DD76563943F9E33A673457B5258E13` |
| 1 / `1.ico` | `notifyicon2.ico` | `B5631843B6984B9832E70DD6730A5D52D992C1F44160DF859F0920C98A66FC17` |
| 2 / `2.ico` | `notifyicon3.ico` | `2F65B87B330EFE3B216E56389114D2D492D5620D732F85D9040FACFE3F174BF2` |
| 3 / `3.ico` | `TrafficMonitor.ico` | `AD5DEE1BA93F1E81C36E48F091AAD5F8F52A83170013EDDD724FB7DCD294941E` |
| 4 / `4.ico` | `notifyicon4.ico` | `6254E4F94A0FD66E5F6F7D2462A891320E363ED83D6A87D2BE6DDB15127F41B9` |
| 5 / `5.ico` | `notifyicon5.ico` | `863DBDC3B90A0F286E177E085DEC38E3E1917361CBB4DF738E3EB136A9A9E0C8` |

Automatic adaptation follows `TrafficMonitor.cpp:888–906`: system light theme
selects black counterpart 4 or 5 for pair 0/4 or 1/5; system dark selects white
counterpart 0 or 1. Indices 2 and 3 are invariant. The system theme is the
read-only `SystemUsesLightTheme` value, not `AppsUseLightTheme`.

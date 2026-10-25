# Fix55 parent paint：9a5c967代码接受，actual新app待验

专属merger从clean `582e830dee1d4c4fce1bb3c6a480bcd12689a683` ff-only接受 `9a5c967ddbb7af3224408f8493c536c9f65acbef`，三paths/+164/-6。runtime只有Details overlapped、Ranking popup的 `WS_CLIPCHILDREN` imports/creation flags；第三path扩展已有private `tests/process_shared_theme.rs`。production blobs `8c12ae53d6356315b346427be95f2d1c71ff5de2` / `8ce0f895c48cc4058c018cce74ad55274832fd15`、fixture `bbd089cb5ca70960ae639e7fc1e4dab268335071` 与clean author/accepted源码一致。没有依赖、API、字体/文字、layout、palette、timer、opacity、保存或observer变更。

双审PASS0：Spec SHA256 `F71E629EF0969E372341ECA0909BF9FDCCA448DA7FD4614408786A7C20CB13AA` /Standards `CA347108AFBC8C895BCC98ECBE2DFD1529E9CAC825C698D2EBA432EBC1E8CEB2`。外部 `fix55-parent-paint-20261025/` handoff `CF41CC2492F19A7C05CDD9CE8E261181945A1FD0D141DF04C3FE9D499711444B` /proof `021161655EC4B50A3240195E574B614A71EAF07361973DD6D739C4D18A858D5B`及八evidence pins已核。

合法native repaint regression先通过RedrawWindow/allchildren建立非均匀child pixels，再parent-only/NOCHILDREN repaint，未直接发送WM_PAINT、sleep或补画child。保留的**最终同一PMv2 fixture与candidate测试全文相同**：RED Details3479/16200、RankingClose7740/7740 pixels changed；GREEN0/16200与0/7740，证明具体parent/child paint-preservation缺陷及修复。第一次不同inherited caller RED独立保留，不与此RED混淆。它不是800f实际V4缺glyph/Close的精确paint-order原因证明；旧raw/partial及observer曾直接send WM_PAINT的限制保留。

author exact9a5 scoped七native fixtures/0failed、fmt/strict all-targetClippy通过，root只执行一次exact9a5 normal main+skin_desktop_probe build（exit0/JSON build-finished success），**未重复535 suite**；535/0/7仍属于800f。`fix55-parent-paint-root-9a5c967-20261025/` result SHA256 `27D1151324FF58FBCEF29E1B7E1A2834593F6F204D2B5F48B1B837D6D387D1F1` /build.jsonl `88BAAD7F4FA84D363490AFE085544BE78C170EE460F4F80E671958721B2F6F73` /build.stderr `BBCF2BA6B965A217439663A90667315FB306A6803F41EFAA6DE6642A3D871294` 已核；无重复Cargo执行。

冻结 `E:/RIIR/TrafficMonitor-rs-notes/ticket55-parent-paint-app-9a5c967-20261025/manifest.json` SHA256 `D8D3F3B149BE2FFCBF034317589F31CA214753AB073BA1A1DD68AE735F84E55A` 的七files size/hash匹配，绑定source9a5/BuildID `0.1.0-9a5c967ddbb7-1792971497225`/root build0；freeze未启动app。actual新app验证尚未发生，不宣称V4症状已解决/full55或扩大physical范围。

55 AC/Progress/依赖与35/56 resolved（主线31/48）不变，Native34 architecture用户问题不改/不决。本提交仅代码FF/Git/hash/保存证据及MD；merger无build/test/native/GUI/service动作，旧证据不覆盖。

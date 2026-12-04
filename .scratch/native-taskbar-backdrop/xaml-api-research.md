# 原生任务栏 XAML Diagnostics API 调研

日期：2026-12-04。范围：只读 API、SDK、绑定及上游源码调查；没有加载 DLL、注入 Explorer 或更改任务栏。采用 research / rust-router / unsafe-checker 技能。主代理已使用本问题的 Context7 配额，本调查未重复查询。

## 结论

可以用现有 `windows-core 0.101` 加窄 COM 接口实现 TAP，无需降级整个应用，也无需引入完整 `Windows.UI.Xaml` 投影。`IVisualTreeService` 的 `GetPropertyValuesChain → CreateInstance → SetProperty/ClearProperty` 能完成动态属性读写；`IVisualTreeService2` 还提供 `GetPropertyIndex/GetProperty`。先对隔离宿主验证 `MaxWidth` 和 `Margin` 的生成、设置、恢复，再判断真实任务栏哪一级容器满足预约。API 可设置属性不等于任务栏一定按该属性重新计算按钮可用空间。

官方 `CreateInstance` 要求类型名取 `PropertyChainValue.Type`，不要猜 `Double` 或 `Thickness` 的命名空间。`value` 是字符串，运行时对象创建则传 null。上游实现接受 value types，经过 DynamicValueConverter；Thickness 解析器支持 `left,top,right,bottom`、双值和单值。当前 CBS Windows XAML 与开源 WinUI3 的实现不是同一二进制，因此这些源码提供机制依据，隔离/实机调用结果仍是最终证据。[CreateInstance](https://learn.microsoft.com/en-us/windows/win32/api/xamlom/nf-xamlom-ivisualtreeservice-createinstance)、[SetProperty](https://learn.microsoft.com/en-us/windows/win32/api/xamlom/nf-xamlom-ivisualtreeservice-setproperty)、[DiagnosticsInterop.cpp](https://github.com/microsoft/microsoft-ui-xaml/blob/2e9f33bed06abc771e07d4d4a0f0d1cfe2df9867/dxaml/xcp/dxaml/lib/DiagnosticsInterop.cpp#L358)、[ThicknessFromString](https://github.com/microsoft/microsoft-ui-xaml/blob/2e9f33bed06abc771e07d4d4a0f0d1cfe2df9867/dxaml/xcp/components/xstring/StringConversions.cpp#L1831)。

## 已安装绑定与最小依赖

- 全文检查本地 `G:/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/windows-0.61.3/src`、`windows-0.62.2/src`：均没有 `IXamlDiagnostics`、`IVisualTreeService3`、`InitializeXamlDiagnosticsEx` 或 `Windows/UI/Xaml` 投影。对应 Cargo.toml 也没有 `UI_Xaml` 或 `Win32_System_WinRT_Xaml` feature。降级到这两个版本不能解决。
- 两版本均有 `Win32_System_Com`、`Win32_System_Ole`、`UI_Core`。0.62.2 `Cargo.toml:14,28` 标明 Rust 1.82、MIT OR Apache-2.0；0.101.0 为 Rust 1.85、同许可。
- 0.101.0 的 `IClassFactory_Impl` 在 `src/Windows/Win32/System/Com/mod.rs:4133`；`IObjectWithSite_Impl` 在 `src/Windows/Win32/System/Ole/mod.rs:7397`。仅使用这些已有接口及自定义 diagnostics 绑定时启用 `Win32_System_Com`、`Win32_System_Ole`；动态装载还需要 `Win32_System_LibraryLoader`，窗口调度需按实现加 `Win32_UI_WindowsAndMessaging`。若采用 CoreDispatcher，加 `UI_Core`，其 async 返回类型由当前包依赖承接。
- 本地 `E:/RIIR/windows-rs` 有 `.codegraph/`，已按要求先查两次 CodeGraph；它没有所需生成接口，随后检查 metadata。源码基准 `ac9f713f12ba61f08ad93636c7b5d602988b8320`。
- 完整声明在 `E:/RIIR/windows-rs/metadata/win32/xamlom.rdl:47-98`，这里 namespace 是 `Windows.Win32` 根。SDK 基准为 `D:/Windows Kits/10/Include/10.0.26100.0/um/xamlOM.idl`。优先以 SDK IDL 或该 RDL 生成窄接口；不应手工猜 vtable。
- 主代理已实际验证默认 metadata 生成路径：在隔离 `crates/taskbar-layout/build.rs` 用 `windows_bindgen::builder().filter("Windows.Win32.IXamlDiagnostics").filter("Windows.Win32.IVisualTreeService3").filter("Windows.Win32.IVisualTreeServiceCallback2").write()` 生成窄接口，`cargo check --offline` 通过。该结果优先于本报告的手工 ABI 示意，正式实现直接使用生成绑定。
- 若确需直接 XAML 接口，`metadata/winrt/Windows.UI.Xaml.rdl:1245-1280` 包含 IFrameworkElement；`:949-951` 包含 SetValue/ClearValue/ReadLocalValue；`Windows.UI.Core.rdl:400-423` 包含 dispatcher。无需生成整套 Controls。

## TAP 创建与初始化数据

调用链为宿主调用 `InitializeXamlDiagnosticsEx`，系统装入 TAP DLL，调用 `DllGetClassObject` 创建 `IClassFactory`，创建实现 `IObjectWithSite` 的 TAP，随后调用 `SetSite(site)`。`site` 支持 `IXamlDiagnostics`，同时 QI `IVisualTreeService`/2/3。`SetSite` 本身只接收站点；初始化字符串通过 `IXamlDiagnostics::GetInitializationData` 取 BSTR。[InitializeXamlDiagnosticsEx](https://learn.microsoft.com/en-us/windows/win32/api/xamlom/nf-xamlom-initializexamldiagnosticsex)、[GetInitializationData](https://learn.microsoft.com/en-us/windows/win32/api/xamlom/nf-xamlom-ixamldiagnostics-getinitializationdata)。

最小 ABI（示意，不是已编译实现）：

```rust
type Raw = *mut core::ffi::c_void;
type BStrRaw = *mut u16;
type InstanceHandle = u64;
type InitializeXamlDiagnosticsExFn = unsafe extern "system" fn(
    endpoint: *const u16,
    pid: u32,
    diagnostics_dll: *const u16,
    tap_dll: *const u16,
    tap_clsid: windows_core::GUID, // GUID 按值！
    initialization_data: *const u16,
) -> windows_core::HRESULT;

// DLL export；不使用 Rust Result 跨 FFI。
// unsafe extern "system" fn DllGetClassObject(
//     clsid: *const GUID, iid: *const GUID, out: *mut Raw,
// ) -> HRESULT;

// windows 0.101 已提供的实现 trait 签名：
// fn SetSite(&self, site: windows_core::Ref<IUnknown>) -> Result<()>;
// fn GetSite(&self, iid: *const GUID, out: *mut Raw) -> Result<()>;
// fn CreateInstance(&self, outer: Ref<IUnknown>, iid: *const GUID,
//                   out: *mut Raw) -> Result<()>;
// fn LockServer(&self, lock: windows_core::BOOL) -> Result<()>;
```

`IClassFactory::CreateInstance` 拒绝 aggregation，并按请求 IID 做 QI；`DllGetClassObject` 按本 DLL 的专属 CLSID 返回 factory。所有输出指针失败路径置 null，FFI 边界不让 panic/异常越界。初始化数据可携带控制端身份和会话信息，SetSite 先读取并校验后再对外报告 attached；仅宿主函数返回 S_OK 不能证明 TAP 已取得目标树。

## 精确 GUID 与 vtable

以下所有接口继承 IUnknown 的 QueryInterface/AddRef/Release；所有新增方法按所列顺序追加，均为 `unsafe extern "system" fn(this: Raw, ...) -> HRESULT`。来源：SDK `xamlOM.idl:154-278,315-399`，本地 RDL `:47-98`。

| 接口 | IID | 继承 |
|---|---|---|
| IXamlDiagnostics | 18c9e2b6-3f43-4116-9f2b-ff935d7770d2 | IUnknown |
| IVisualTreeService | a593b11a-d17f-48bb-8f66-83910731c8a5 | IUnknown |
| IVisualTreeService2 | 130f5136-ec43-4f61-89c7-9801a36d2e95 | IVisualTreeService |
| IVisualTreeService3 | 0e79c6e0-85a0-4be8-b41a-655cf1fd19bd | IVisualTreeService2 |
| IVisualTreeServiceCallback | aa7a8931-80e4-4fec-8f3b-553f87b4966e | IUnknown |
| IVisualTreeServiceCallback2 | bad9eb88-ae77-4397-b948-5fa2db0a19ea | Callback |

IXamlDiagnostics 除 this 外的参数依次为：

```text
GetDispatcher(out: *mut Raw)
GetUiLayer(out: *mut Raw)
GetApplication(out: *mut Raw)
GetIInspectableFromHandle(handle: u64, out: *mut Raw)
GetHandleFromIInspectable(object: Raw, out: *mut u64)
HitTest(rect: RECT /*按值*/, count: *mut u32, handles: *mut *mut u64)
RegisterInstance(object: Raw, out: *mut u64)
GetInitializationData(out: *mut BStrRaw)
```

IVisualTreeService 除 this 外的参数与顺序：

```text
AdviseVisualTreeChange(callback: Raw)
UnadviseVisualTreeChange(callback: Raw)
GetEnums(count: *mut u32, enums: *mut *mut EnumType)
CreateInstance(type_name: BStrRaw, value: BStrRaw, out: *mut u64)
GetPropertyValuesChain(object: u64, source_count: *mut u32,
    sources: *mut *mut PropertyChainSource, value_count: *mut u32,
    values: *mut *mut PropertyChainValue)
SetProperty(object: u64, value: u64, property_index: u32)
ClearProperty(object: u64, property_index: u32)
GetCollectionCount(object: u64, count: *mut u32)
GetCollectionElements(object: u64, start: u32, count: *mut u32,
    values: *mut *mut CollectionElementValue)
AddChild(parent: u64, child: u64, index: u32)
RemoveChild(parent: u64, index: u32)
ClearChildren(parent: u64)
```

IVisualTreeService2 追加四个方法（不是五个）：

```text
GetPropertyIndex(object: u64, property_name: *const u16, index: *mut u32)
GetProperty(object: u64, property_index: u32, value: *mut u64)
ReplaceResource(dictionary: u64, key: u64, value: u64)
RenderTargetBitmap(object: u64, options: i32, max_width: u32,
    max_height: u32, out: *mut Raw)
```

IVisualTreeService3 再追加：

```text
ResolveResource(context: u64, name: *const u16, type_: i32, index: u32)
GetDictionaryItem(dictionary: u64, name: *const u16,
    implicit_style: i32 /*BOOL*/, value: *mut u64)
AddDictionaryItem(dictionary: u64, key: u64, value: u64)
RemoveDictionaryItem(dictionary: u64, key: u64)
```

Callback 追加 `OnVisualTreeChange(relation: ParentChildRelation, element: VisualElement, mutation: i32)`，两个 struct 均按值；Callback2 再追加 `OnElementStateChanged(element: u64, state: i32, context: *const u16)`。mutation Add=0、Remove=1；state resolved=0、resource not found=1、invalid resource=2。实现 callback 时若用 Rust owned BSTR，确保按值所有权只接管一次。

## 精确 struct 与内存所有权

SDK `xamlOM.idl:51-109` / 本地 `xamlom.rdl:110-157`：

```rust
// Raw BSTR 仅表示 ABI，不能用 borrowed PCWSTR 替换，不能复制后两次释放。
#[repr(C)]
struct SourceInfo {
    file_name: BStrRaw,
    line_number: u32,
    column_number: u32,
    char_position: u32,
    hash: BStrRaw,
}
#[repr(C)]
struct ParentChildRelation { parent: u64, child: u64, child_index: u32 }
#[repr(C)]
struct VisualElement {
    handle: u64,
    src_info: SourceInfo,
    type_: BStrRaw,
    name: BStrRaw,
    num_children: u32,
}
#[repr(C)]
struct PropertyChainSource {
    handle: u64,
    target_type: BStrRaw,
    name: BStrRaw,
    source: i32, // BaseValueSource
    src_info: SourceInfo,
}
#[repr(C)]
struct PropertyChainValue {
    index: u32,
    type_: BStrRaw,
    declaring_type: BStrRaw,
    value_type: BStrRaw,
    item_type: BStrRaw,
    value: BStrRaw,
    overridden: i32, // BOOL，不能用 Rust bool
    metadata_bits: i64, // IDL hyper
    property_name: BStrRaw,
    property_chain_index: u32,
}
```

x64 默认 C 对齐推导尺寸依次为 SourceInfo=32、ParentChildRelation=24、VisualElement=64、PropertyChainSource=64、PropertyChainValue=80 字节；实现中用静态断言核对。`InstanceHandle` 始终 u64，不能按指针宽度替代。

**Callback 传入的 BSTR 所有权交给 callback。** 上游 `LiveVisualTree.cpp:155-160,314-330` 明确说明这个不直观的契约；读取/复制完成后 SysFreeString 四项字符串（VisualElement 的 Type/Name、SrcInfo 的 FileName/Hash）。Property chain 返回数组为 CoTaskMem 内存，各项的 BSTR 也需逐项释放，再 CoTaskMemFree 外层数组。上游测试 `XamlDiagnosticsTap.cpp:525-545` 使用 `CoTaskMemPtr<wil::unique_propertychainsource/value>`，从而同时清理两层。[LiveVisualTree.cpp](https://github.com/microsoft/microsoft-ui-xaml/blob/2e9f33bed06abc771e07d4d4a0f0d1cfe2df9867/dxaml/xcp/components/xamlDiagnostics/LiveVisualTree.cpp#L155)、[测试封装](https://github.com/microsoft/microsoft-ui-xaml/blob/2e9f33bed06abc771e07d4d4a0f0d1cfe2df9867/dxaml/xcp/dxaml/tools/xamldiagnostics/tap/XamlDiagnosticsTap.cpp#L525)。

## 动态修改与恢复流程

1. 在元素所属 UI 线程调用 GetPropertyValuesChain；按 PropertyName 选择 Margin/MaxWidth，保存 Index、Type、各 source、原值、MetadataBits。`PropertyChainIndex` 是 sources 数组的索引；Local 的 BaseValueSource=4，Default=1，Style=3，VisualState=14。不要把属性链数组位置当 property index。
2. 用所选 Type 调用 CreateInstance。MaxWidth 示例 `"1200"`；Margin 示例 `"201.333333333333,0,0,0"`，对应 302 physical px / (144/96)。正式值应从选定槽位相对容器的 DIP 几何计算，并保留未修改的三个边。不要把上述示例当最终任务栏策略。
3. `SetProperty(element_handle, value_handle, index)`；重新获取实际尺寸、位置、按钮边界，观察是否进入正常缩短/overflow。成功 HRESULT 仅证明属性调用成功。
4. 原来无 local 值时 ClearProperty；原来有 local 普通值时恢复保存的精确值。存在 IsValueBindingExpression=0x10 时，仅保存显示值后 SetProperty 不能保证恢复原绑定；选无绑定属性/改用可完整恢复的接口，或把该目标判为当前策略不支持。IsValueHandle=1、IsPropertyReadOnly=2、IsValueNull=0x20、IsValueHandleAndEvaluatedValue=0x40。
5. 本适配器写的值若已被其他消费者更改，不能以旧快照覆盖其新值；以当前值和本会话最后写入值核对后再恢复。

`ClearProperty` 的实现调用 TryClearValue，不是“恢复上次值”栈。CreateInstance/RegisterInstance/GetHandleFromIInspectable 会建立 diagnostics cache 引用；公开 IXamlDiagnostics 没有 UnregisterInstance。上游 Taskbar Styler 在私有 `IXamlDiagnosticsTestHooks` 上解除缓存，这不是 SDK 保证的公开契约。原型尽量复用值、不把每次轮询都变成新 instance；生命周期验证须记录缓存释放能力。[XamlDiagnostics.cpp:316-330,417-436](https://github.com/microsoft/microsoft-ui-xaml/blob/2e9f33bed06abc771e07d4d4a0f0d1cfe2df9867/dxaml/xcp/components/xamlDiagnostics/XamlDiagnostics.cpp#L316)、[ClearProperty 文档](https://learn.microsoft.com/en-us/windows/win32/api/xamlom/nf-xamlom-ivisualtreeservice-clearproperty)。

## UI 线程、重入与取消订阅

**SetSite 在 UI 线程被调用，不能在 SetSite 内直接 Advise，也不能同步等待后台 Advise。** 微软 WinUISnoop sample 明确说明 Advise 内部同步调 UI，直接调用会挂起；其在独立线程启动订阅后立即返回。Advise 还会立即枚举已有树，callback 可能在多个 UI 线程触发。SDK `xamlOM.idl:188-190` 明确 Callback2 开启多窗口支持后需自行分派需 UI 线程的方法。[微软 sample Tap.cpp:62-72](https://github.com/microsoft/microsoft-ui-xaml/blob/2e9f33bed06abc771e07d4d4a0f0d1cfe2df9867/Samples/WinUISnoop/WinUISnoopTap/Tap.cpp#L62)、[Advise 文档](https://learn.microsoft.com/en-us/windows/win32/api/xamlom/nf-xamlom-ivisualtreeservice-advisevisualtreechange)。

最小策略：callback 记录树和所属 thread id，调度下一次 UI 消息/dispatcher tick 执行属性读写；不在布局 mutation 回调内同步做可能重入的布局变更。任务栏 thread 可用自有 message-only HWND 调度，因此动态 diagnostics 路线不强制引入 XAML dispatcher projection。若用公开 CoreDispatcher，IXamlDiagnostics.GetDispatcher 返回 IInspectable，可 QI CoreDispatcher；windows 0.101 `UI/Core/mod.rs:675-709` 已提供 HasThreadAccess、RunAsync、TryRunAsync，TryRunAsync 返回 IAsyncOperation<bool>。多个 XAML UI 线程时不能把 session main dispatcher 当所有 element 的 dispatcher。

上游 `LiveVisualTree.cpp:172-203` 仅支持一个 callback；Unadvise 要求与注册时同一对象指针。先恢复 UI 属性，再停止调度/取消订阅；不可持有 callback 也需取得的锁同步等待 UI。DLL 卸载前要确认没有排队闭包、UI HWND wndproc、执行中 callback、COM object 或后台线程还引用该模块。系统加载 TAP 的 module refcount 不应照搬 Windhawk 内部 FreeLibrary 技巧抵消：Windhawk 已有自身 loader 生命周期，本项目独立 DLL 生命周期不同。

### COM 跨线程与对象使用线程

开源实现 `XamlDiagnostics.h:42-52` 用 `wrl::FtmBase`，说明 diagnostics 服务本身采用自由线程封送；这不把它返回的 XAML element 变成可自由跨线程操作的对象。UI 方法仍需调到对应 element UI 线程。不要对任意 IInspectable 或自定义 `IUnknown` 包装器手写 `unsafe impl Send/Sync`。[XamlDiagnostics.h](https://github.com/microsoft/microsoft-ui-xaml/blob/2e9f33bed06abc771e07d4d4a0f0d1cfe2df9867/dxaml/xcp/components/xamlDiagnostics/inc/XamlDiagnostics.h#L42)。

后台订阅线程先初始化 COM（例如 MTA）；SetSite 返回前为站点创建合适的 agile reference，在线程内 resolve，或使用 CoMarshalInterThreadInterfaceInStream/CoGetInterfaceAndReleaseStream 正规跨线程封送。即使服务实际是 FTM，也应避免把未证明 agile 的原始接口指针当 usize 塞进 Rust 线程闭包以绕过 Send。异步线程必须持有有效 TAP/callback/module 生命周期，不能仅把借用的 `self` 地址交给线程。[封送 API](https://learn.microsoft.com/en-us/windows/win32/api/combaseapi/nf-combaseapi-comarshalinterthreadinterfaceinstream)、[解封送 API](https://learn.microsoft.com/en-us/windows/win32/api/combaseapi/nf-combaseapi-cogetinterfaceandreleasestream)。

最窄方案是在 UI callback 中建立本线程的 message-only HWND，后台只传 `InstanceHandle`、数值/字符串和请求 ID，通过 PostMessage 把工作投回 UI 线程；在该 UI 线程临时取得并释放 XAML IInspectable。Handle 只在相同 diagnostics 会话有效，元素 Remove/Explorer 重建后退休；它不是可跨进程直接调用的 COM 对象。

## Endpoint 与 XAML 版本

- 当前 Explorer 同时加载 Windows.UI.Xaml.dll 与 Microsoft.UI.Xaml.dll，不代表要用 WinUI3 diagnostics。原生任务栏里的 Microsoft.UI.Xaml.Controls.ItemsRepeater 可以是 CBS WinUI2 控件，仍继承 Windows.UI.Xaml.FrameworkElement。
- Taskbar Styler 维护者自己的源码从 **system32 Windows.UI.Xaml.dll** 动态解析 InitializeXamlDiagnosticsEx，并依次尝试 `VisualDiagConnection1...`，`wszDllXamlDiagnostics` 传空字符串；仅 ERROR_NOT_FOUND 时继续。这是当前任务栏的实作依据，不是官方保证的 endpoint 枚举接口。[源码](https://github.com/ramensoftware/windhawk-mods/blob/main/mods/windows-11-taskbar-styler.wh.cpp#L12145)。本调查获取 blob SHA `f6ca9ecf5de95bfb197de3f417ae8f2ec897a0e3`，行号可能随 main 改动。
- 开源 WinUI3 DXamlCore 在所引历史提交注册的是 `WinUIVisualDiagConnection` + instance counter；不能拿它的 prefix 替代 CBS 的 `VisualDiagConnection`。[DXamlCore.cpp:2779-2797](https://github.com/microsoft/microsoft-ui-xaml/blob/d74a0332cf0d5e58f12eddce1070fa7a79b4c2db/src/dxaml/xcp/dxaml/lib/DXamlCore.cpp#L2779)。
- 当前调用是否碰到别的 diagnostics consumer，不能只看 Initialize 返回值。确认 SetSite、Advise、目标任务栏树出现；已有消费者可能阻止或取代连接。没有公开“与其他消费者安全复用同一订阅”的承诺，也没有公开全局 detach API；Unadvise 只解除自身 callback。
- 现有 proposal 引用的 [PR 4466](https://github.com/ramensoftware/windhawk-mods/pull/4466) 实际是 `Sulf was here :)`（电池图标 mod），不是 diagnostics 竞争讨论。应改引用单消费者源码与 Taskbar Styler 的其他消费者处理实现，不保留这个错误依据。

## 任务栏树定位与真实预约限制

维护者源码可作为候选名字的事实来源，但它没有证明本项目 MaxWidth 预约策略已通过满栏验证：

```text
Taskbar.TaskbarFrame
└─ Grid#RootGrid
   ├─ Taskbar.TaskbarBackground
   │  └─ Grid > Rectangle#BackgroundFill
   └─ Microsoft.UI.Xaml.Controls.ItemsRepeater#TaskbarFrameRepeater
      ├─ Taskbar.ExperienceToggleButton (AutomationId StartButton)
      ├─ Taskbar.TaskListButton
      ├─ Taskbar.OverflowToggleButton
      └─ 版本相关 Taskbar.TaskbarExtensionElement
         └─ ContentPresenter > SystemTray.SystemTrayFrame
```

新版本系统托盘可能进入同一 repeater 的 extension element，因此“只约束整个 TaskbarFrameRepeater”仍可能移动通知区。需要从实际树确认 TaskListLabeledButtonPanel 等按钮专属节点及该版本通知区父级；找不到专属可缩容器时不能认定该树与示意一致。背景和通知区必须分别记录并保留，不可对 RootGrid/TaskbarFrame/内容桥统一缩宽。[Taskbar Styler 选择器:707-730](https://github.com/ramensoftware/windhawk-mods/blob/main/mods/windows-11-taskbar-styler.wh.cpp#L707)、[Start button 源码:548-560](https://github.com/ramensoftware/windhawk-mods/blob/main/mods/taskbar-start-button-position.wh.cpp#L548)。

任务按钮 MaxWidth/Margin 对最终系统布局的影响仍未知。start-button mod 同时使用 Arrange/ChildItemBounds 等 private hooks，不能用其成功视觉效果证明只设 Margin 就能改变系统 overflow 或可用宽度。本项目先从公开属性做可恢复试验，以实际按钮矩形、通知区矩形和背景采样验收；若设置值被系统覆写或无法触发真实缩短，需报告这条具体能力缺口，不能回退到移整桥或持续覆盖按钮。

## 追加核验：WinUI3 隔离宿主的准确 launcher 路线

本节单独回答 App Runtime WinUI3 测试宿主；不能照搬 Explorer/CBS 的 Windows.UI.Xaml.dll endpoint。优先采用微软当前 WinUIProfiler 的独立 injector，避免为了调用 diagnostics 导出而在 CLI 自己初始化一套 XAML。

| 入口实现 | 导出所在 DLL | 第三参数 wszDllXamlDiagnostics | Endpoint |
|---|---|---|---|
| 微软 WinUIProfiler 独立 injector | 目标已加载的 Microsoft.Internal.FrameworkUdk.dll 的绝对路径 | 空字符串 `L""` | WinUIVisualDiagConnection + 指定十进制编号 |
| 微软 WinUISnoop C# launcher | DllImport Microsoft.Internal.FrameworkUDK.dll | Microsoft.UI.Xaml.dll | 固定 WinUIVisualDiagConnection1 |
| 微软内部测试 launcher | 目标 MUX 目录中传入的 xamlDiagDll，LoadLibraryEx 后解析同名导出 | 传入的 xamlDiagDll | 固定 WinUIVisualDiagConnection1 |

来源均为 microsoft/microsoft-ui-xaml 当前源码（调查 commit `2e9f33bed06abc771e07d4d4a0f0d1cfe2df9867`）：

- [Injector.cpp:95-112](https://github.com/microsoft/microsoft-ui-xaml/blob/2e9f33bed06abc771e07d4d4a0f0d1cfe2df9867/tools/WinUIProfiler/WinUIProfiler.Injector/Injector.cpp#L95)：EnumProcessModulesEx / GetModuleFileNameExW 验证目标进程已加载准确的 runtime 与 FrameworkUdk 路径。
- [Injector.cpp:125-135](https://github.com/microsoft/microsoft-ui-xaml/blob/2e9f33bed06abc771e07d4d4a0f0d1cfe2df9867/tools/WinUIProfiler/WinUIProfiler.Injector/Injector.cpp#L125)：runtime 文件名必须是 Microsoft.UI.Xaml.dll；udk 文件名必须是 Microsoft.Internal.FrameworkUdk.dll；该 CLI 自己限制 endpoint 为 `1..65535`。
- [Injector.cpp:165-177](https://github.com/microsoft/microsoft-ui-xaml/blob/2e9f33bed06abc771e07d4d4a0f0d1cfe2df9867/tools/WinUIProfiler/WinUIProfiler.Injector/Injector.cpp#L165)：唯一实际 LoadLibraryExW 是 UDK 的绝对路径，flags=`LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32`；随后 GetProcAddress InitializeXamlDiagnosticsEx，调用第三参数为空，调用后 FreeLibrary。
- [Injector.cpp:182-187](https://github.com/microsoft/microsoft-ui-xaml/blob/2e9f33bed06abc771e07d4d4a0f0d1cfe2df9867/tools/WinUIProfiler/WinUIProfiler.Injector/Injector.cpp#L182)：CLI 首先 CoInitializeEx(COINIT_MULTITHREADED)。该路径没有 App Runtime bootstrap、包依赖图初始化，也没有在 injector 本身 LoadLibrary Microsoft.UI.Xaml.dll 的步骤。
- [WinUISnoop TapHandler.cs:71-76](https://github.com/microsoft/microsoft-ui-xaml/blob/2e9f33bed06abc771e07d4d4a0f0d1cfe2df9867/Samples/WinUISnoop/WinUISnoopApp/TapHandler.cs#L71) 与 [:144-145](https://github.com/microsoft/microsoft-ui-xaml/blob/2e9f33bed06abc771e07d4d4a0f0d1cfe2df9867/Samples/WinUISnoop/WinUISnoopApp/TapHandler.cs#L144) 是另一套准确实作，不能把它传非空第三参数误说成所有 WinUI3 都必须传非空。
- [内部测试 launcher:203-221](https://github.com/microsoft/microsoft-ui-xaml/blob/2e9f33bed06abc771e07d4d4a0f0d1cfe2df9867/dxaml/xcp/dxaml/tools/xamldiagnostics/tap/XamlDiagnosticsLauncher.cpp#L203)：其 LoadLibraryEx 使用 LOAD_WITH_ALTERED_SEARCH_PATH，属于在已经初始化 MUX 的同进程测试环境；对独立测试 CLI，当前 profiler injector 的绝对 UDK 路径方案更直接。

因此隔离 CLI 可做的最小动作是：在已经显示/初始化 XAML 的测试宿主中读 Microsoft.UI.Xaml.dll、Microsoft.Internal.FrameworkUdk.dll 的准确模块路径，CLI 初始化 COM 后仅装入后者，按既有函数 ABI 调用：

```text
CoInitializeEx(nullptr, COINIT_MULTITHREADED)
LoadLibraryExW(absolute_target_framework_udk_path, nullptr,
    LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32)
GetProcAddress(module, "InitializeXamlDiagnosticsEx")
initialize(L"WinUIVisualDiagConnection1", target_pid, L"",
    absolute_tap_path, tap_clsid /*按值*/, initialization_data)
FreeLibrary(module)
CoUninitialize()
```

这是从已运行测试宿主取依赖路径的方案；宿主本身如何初始化 Reactor/App Runtime 仍由宿主框架负责。不要仅为获得此导出给诊断 CLI 加一套 App Runtime package graph，或先激活自己的 Application。若 UDK 本身加载失败，保留实际 LoadLibrary 错误和准确目标路径；不能因此猜测 Microsoft.UI.Xaml.dll 是等价导出所在模块。

编号不是可任意声明的系统范围。当前 [DXamlCore.cpp:132](https://github.com/microsoft/microsoft-ui-xaml/blob/2e9f33bed06abc771e07d4d4a0f0d1cfe2df9867/dxaml/xcp/dxaml/lib/DXamlCore.cpp#L132) 将进程内静态原子 DWORD `s_instanceCount` 初始化为 **1**，[:2898-2901](https://github.com/microsoft/microsoft-ui-xaml/blob/2e9f33bed06abc771e07d4d4a0f0d1cfe2df9867/dxaml/xcp/dxaml/lib/DXamlCore.cpp#L2898) 注册 `WinUIVisualDiagConnection` + `s_instanceCount++`。单一新宿主应先用1；重建core或多UI core可能使用更高编号。`1..65535` 只是现成 profiler CLI 的验证界限，不是 InitializeXamlDiagnosticsEx 的官方协议上限，也不是每个进程都实际具有全部编号。源码实际先在初始化时注册端口（DXamlCore.cpp:568-569），应等待测试宿主 XAML 就绪再连接。

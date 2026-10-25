param(
    [string]$Executable = "$PSScriptRoot/../target/debug/TrafficMonitor-rs.exe",
    [string]$Report = "$PSScriptRoot/../target/taskbar-smoke.json",
    [switch]$ExpectOccupied,
    [ValidateRange(0, 600)][int]$RecoveryWatchSeconds = 0,
    [switch]$ExerciseOccupancy,
    [switch]$SkipOccupiedProbe,
    [string]$DataRoot = '',
    [ValidateRange(0, 2147483647)][int]$DetailsProcessId = 0,
    [string]$DetailsExecutable = ''
)
$ErrorActionPreference = 'Stop'
if (($DetailsProcessId -gt 0) -ne (-not [string]::IsNullOrWhiteSpace($DetailsExecutable))) { throw 'DetailsProcessId and DetailsExecutable must be supplied together' }
if ($DetailsProcessId -gt 0 -and [string]::IsNullOrWhiteSpace($DataRoot)) { throw 'Combined manual DPI observation requires an explicit independent DataRoot' }
if ($DataRoot -and (-not [IO.Path]::IsPathRooted($DataRoot) -or $DataRoot.Contains('"') -or $DataRoot.Contains("`n") -or $DataRoot.Contains("`r"))) { throw 'DataRoot must be one absolute independent directory path' }

Add-Type -AssemblyName System.Drawing
if ($ExerciseOccupancy) {
    Add-Type -AssemblyName System.Windows.Forms
    $fixtureReferences = @(
        [Windows.Forms.Form].Assembly.Location, [Drawing.SystemIcons].Assembly.Location,
        [Drawing.Point].Assembly.Location, [ComponentModel.Component].Assembly.Location,
        "$PSHOME/ref/System.Threading.Thread.dll", "$PSHOME/ref/System.Threading.dll",
        "$PSHOME/ref/System.Collections.dll", "$PSHOME/ref/System.Runtime.InteropServices.dll"
    )
    Add-Type -ReferencedAssemblies $fixtureReferences -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Drawing;
using System.Threading;
using System.Windows.Forms;
using System.Runtime.InteropServices;
public sealed class TaskbarOccupancyFixture : IDisposable {
    [StructLayout(LayoutKind.Sequential)] private struct Key { public Guid Format; public uint Id; }
    [StructLayout(LayoutKind.Explicit, Size=24)] private struct Value {
        [FieldOffset(0)] public ushort Type;
        [FieldOffset(8)] public IntPtr Text;
    }
    [ComImport, Guid("886d8eeb-8cf2-4446-8d02-cdba1dbdcf99"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IPropertyStore {
        [PreserveSig] int GetCount(out uint count);
        [PreserveSig] int GetAt(uint index, out Key key);
        [PreserveSig] int GetValue(ref Key key, out Value value);
        [PreserveSig] int SetValue(ref Key key, ref Value value);
        [PreserveSig] int Commit();
    }
    [DllImport("shell32.dll")] private static extern int SHGetPropertyStoreForWindow(IntPtr window, ref Guid id, [MarshalAs(UnmanagedType.Interface)] out IPropertyStore store);
    [DllImport("propsys.dll", CharSet=CharSet.Unicode)] private static extern int PSGetPropertyKeyFromName(string name, out Key key);
    private static void SetWindowAppId(IntPtr window, string id) {
        Key key; Marshal.ThrowExceptionForHR(PSGetPropertyKeyFromName("System.AppUserModel.ID", out key));
        Guid iid = typeof(IPropertyStore).GUID; IPropertyStore store;
        Marshal.ThrowExceptionForHR(SHGetPropertyStoreForWindow(window, ref iid, out store));
        var value = new Value { Type = (ushort)(id == null ? 0 : 31), Text = id == null ? IntPtr.Zero : Marshal.StringToCoTaskMemUni(id) };
        try { Marshal.ThrowExceptionForHR(store.SetValue(ref key, ref value)); }
        finally { if (value.Text != IntPtr.Zero) Marshal.FreeCoTaskMem(value.Text); Marshal.ReleaseComObject(store); }
    }
    private readonly Thread worker;
    private readonly ManualResetEventSlim ready = new ManualResetEventSlim(false);
    private readonly List<Form> forms = new List<Form>();
    private readonly List<NotifyIcon> icons = new List<NotifyIcon>();
    private Form controller;
    private Exception failure;
    public long[] Windows { get; private set; }
    public TaskbarOccupancyFixture() {
        worker = new Thread(() => {
            try {
                controller = new Form();
                var ignored = controller.Handle;
                for (int i = 0; i < 12; i++) {
                    var form = new QuietForm { Text = "TM occupancy " + (i + 1), Width = 240, Height = 100,
                        ShowInTaskbar = true, WindowState = FormWindowState.Minimized };
                    forms.Add(form);
                    SetWindowAppId(form.Handle, "TrafficMonitorRs.Test.Occupancy." + i);
                    form.Show();
                }
                for (int i = 0; i < 3; i++) {
                    var icon = new NotifyIcon { Icon = SystemIcons.Information,
                        Text = "TrafficMonitor test occupancy " + (i + 1), Visible = true };
                    icons.Add(icon);
                }
                Windows = forms.ConvertAll(form => form.Handle.ToInt64()).ToArray();
                ready.Set();
                Application.Run();
            } catch (Exception error) { failure = error; ready.Set(); }
            finally {
                foreach (var icon in icons) icon.Dispose();
                foreach (var form in forms) {
                    if (!form.IsDisposed && form.IsHandleCreated) SetWindowAppId(form.Handle, null);
                    form.Dispose();
                }
                if (controller != null) controller.Dispose();
            }
        });
        worker.SetApartmentState(ApartmentState.STA);
        worker.IsBackground = true; worker.Start();
        if (!ready.Wait(10000)) throw new Exception("Occupancy fixture startup timed out");
        if (failure != null) throw failure;
    }
    private sealed class QuietForm : Form { protected override bool ShowWithoutActivation { get { return true; } } }
    public void Dispose() {
        if (controller != null && !controller.IsDisposed) controller.BeginInvoke((Action)(() => {
            foreach (var form in forms) if (!form.IsDisposed && form.IsHandleCreated) SetWindowAppId(form.Handle, null);
            Application.ExitThread();
        }));
        if (!worker.Join(10000)) throw new Exception("Occupancy fixture cleanup timed out");
        ready.Dispose();
    }
}
'@
}
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
public static class TaskbarSmokeNative {
    [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left, Top, Right, Bottom; }
    public delegate bool EnumProc(IntPtr window, IntPtr parameter);
    [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string cls, string title);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowEx(IntPtr parent, IntPtr after, string cls, string title);
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc proc, IntPtr parameter);
    [DllImport("user32.dll")] public static extern bool EnumChildWindows(IntPtr parent, EnumProc proc, IntPtr parameter);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr window, out uint pid);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetClassName(IntPtr window, StringBuilder text, int max);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr window, StringBuilder text, int max);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr window, out Rect rect);
    [DllImport("user32.dll")] public static extern IntPtr GetParent(IntPtr window);
    [DllImport("user32.dll")] public static extern bool IsChild(IntPtr parent, IntPtr child);
    [DllImport("user32.dll")] public static extern bool IsWindow(IntPtr window);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr window);
    [DllImport("user32.dll")] public static extern IntPtr GetWindowDpiAwarenessContext(IntPtr window);
    [DllImport("user32.dll")] public static extern int GetAwarenessFromDpiAwarenessContext(IntPtr context);
    [DllImport("user32.dll")] public static extern bool AreDpiAwarenessContextsEqual(IntPtr first, IntPtr second);
    [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr parent, int id);
    [DllImport("user32.dll", EntryPoint="GetWindowLongPtrW")] public static extern IntPtr GetStyle(IntPtr window, int index);
    [DllImport("user32.dll", EntryPoint="SendMessageTimeoutW")] private static extern IntPtr Send(IntPtr window, uint message, UIntPtr wp, IntPtr lp, uint flags, uint timeout, out UIntPtr result);
    [DllImport("user32.dll", CharSet=CharSet.Unicode, EntryPoint="SendMessageTimeoutW", SetLastError=true)] private static extern IntPtr ReadText(IntPtr window, uint message, UIntPtr capacity, StringBuilder text, uint flags, uint timeout, out UIntPtr result);
    [DllImport("user32.dll")] private static extern bool PostMessage(IntPtr window, uint message, UIntPtr wp, IntPtr lp);
    [DllImport("advapi32.dll", SetLastError=true)] private static extern bool OpenProcessToken(IntPtr process, uint access, out IntPtr token);
    [DllImport("advapi32.dll", SetLastError=true)] private static extern bool GetTokenInformation(IntPtr token, int cls, out int value, int length, out int returned);
    [DllImport("kernel32.dll")] private static extern bool CloseHandle(IntPtr handle);
    [DllImport("kernel32.dll", SetLastError=true)] private static extern IntPtr OpenProcess(uint access, bool inherit, uint pid);
    [DllImport("kernel32.dll", SetLastError=true)] private static extern bool GetProcessTimes(IntPtr process, out long birth, out long exit, out long kernel, out long user);
    public static uint Pid(IntPtr window) { uint pid; GetWindowThreadProcessId(window, out pid); return pid; }
    public static long ProcessBirth(uint pid) {
        var process=OpenProcess(0x1000,false,pid); if(process==IntPtr.Zero)throw new Exception("Cannot pin shell process identity");
        try {long birth,exit,kernel,user;if(!GetProcessTimes(process,out birth,out exit,out kernel,out user))throw new Exception("Cannot read shell process birth");return birth;}
        finally {CloseHandle(process);}
    }
    public static string Class(IntPtr window) {var name=new StringBuilder(256);if(GetClassName(window,name,name.Capacity)==0)throw new Exception("Window class query failed");return name.ToString();}
    public static IntPtr FindDirect(int pid,string cls,IntPtr parent,bool visibleOnly) {
        IntPtr found=IntPtr.Zero;int count=0;
        EnumChildWindows(parent,(window,parameter)=>{
            if(GetParent(window)==parent&&Pid(window)==pid&&Class(window)==cls&&(!visibleOnly||IsWindowVisible(window))){found=window;count++;}
            return true;
        },IntPtr.Zero);
        if(count>1)throw new Exception("Duplicate direct child: "+cls);return found;
    }
    public static Rect Bounds(IntPtr window) { Rect rect; if (!GetWindowRect(window, out rect)) throw new Exception("Window rectangle failed"); return rect; }
    public static string Text(IntPtr window) {
        return TextWithin(window,2000);
    }
    public static string TextWithin(IntPtr window,uint timeout) {
        var text = new StringBuilder(4096); UIntPtr result;
        if (ReadText(window, 13, (UIntPtr)text.Capacity, text, 2, timeout, out result) == IntPtr.Zero) throw new Exception("WM_GETTEXT failed; hwnd="+window.ToInt64()+" timeout_ms="+timeout+" native_error="+Marshal.GetLastWin32Error());
        return text.ToString();
    }
    public static IntPtr FindOwned(int pid, string cls, IntPtr parent) {
        IntPtr found = IntPtr.Zero;
        EnumProc callback = (window, parameter) => {
            if (Pid(window) != pid) return true;
            var name = new StringBuilder(256); GetClassName(window, name, name.Capacity);
            if (name.ToString() != cls) return true;
            found = window; return false;
        };
        if (parent == IntPtr.Zero) EnumWindows(callback, IntPtr.Zero); else EnumChildWindows(parent, callback, IntPtr.Zero);
        return found;
    }
    public static int CountOwned(int pid, string cls, IntPtr parent) {
        int count = 0;
        EnumProc callback = (window, parameter) => {
            var name = new StringBuilder(256); GetClassName(window, name, name.Capacity);
            if (Pid(window) == pid && name.ToString() == cls) count++;
            return true;
        };
        EnumChildWindows(parent, callback, IntPtr.Zero);
        return count;
    }
    public static void SendOwn(IntPtr window, int expectedPid, uint message, UIntPtr wp, IntPtr lp) {
        if (Pid(window) != expectedPid) throw new Exception("Refusing mutation of a different process");
        UIntPtr result;
        if (Send(window, message, wp, lp, 2, 2000, out result) == IntPtr.Zero) throw new Exception("Native message failed or timed out");
    }
    public static void PostOwn(IntPtr window, int expectedPid, uint message, UIntPtr wp, IntPtr lp) {
        if (Pid(window) != expectedPid) throw new Exception("Refusing mutation of a different process");
        if (!PostMessage(window, message, wp, lp)) throw new Exception("PostMessage failed");
    }
    public static bool Elevated(IntPtr process) {
        IntPtr token; if (!OpenProcessToken(process, 8, out token)) throw new Exception("OpenProcessToken failed");
        try { int value, size; if (!GetTokenInformation(token, 20, out value, 4, out size)) throw new Exception("Token elevation failed"); return value != 0; }
        finally { CloseHandle(token); }
    }
}
'@

function Get-Geometry([IntPtr]$Window) {
    $bounds = [TaskbarSmokeNative]::Bounds($Window)
    [ordered]@{ hwnd = $Window.ToInt64(); pid = [TaskbarSmokeNative]::Pid($Window); left = $bounds.Left; top = $bounds.Top; right = $bounds.Right; bottom = $bounds.Bottom; dpi = [TaskbarSmokeNative]::GetDpiForWindow($Window) }
}
function Get-SmokeTaskbarHost([IntPtr]$Root) {
    if ($Root -eq [IntPtr]::Zero) { throw 'Current taskbar root not found' }
    $hostPid = [TaskbarSmokeNative]::Pid($Root)
    if ($hostPid -eq 0) { throw 'Taskbar root process is absent' }
    $birth = [TaskbarSmokeNative]::ProcessBirth($hostPid)
    $classicParent = [TaskbarSmokeNative]::FindWindowEx($Root, [IntPtr]::Zero, 'ReBarWindow32', [NullString]::Value)
    if ($classicParent -eq [IntPtr]::Zero) { $classicParent = [TaskbarSmokeNative]::FindWindowEx($Root, [IntPtr]::Zero, 'WorkerW', [NullString]::Value) }
    $classicButtons = [IntPtr]::Zero
    $list = [IntPtr]::Zero
    $activeList = $false
    if ($classicParent -ne [IntPtr]::Zero) {
        $classicButtons = [TaskbarSmokeNative]::FindWindowEx($classicParent, [IntPtr]::Zero, 'MSTaskSwWClass', [NullString]::Value)
        if ($classicButtons -eq [IntPtr]::Zero) { $classicButtons = [TaskbarSmokeNative]::FindWindowEx($classicParent, [IntPtr]::Zero, 'MSTaskListWClass', [NullString]::Value) }
        if ($classicButtons -ne [IntPtr]::Zero) {
            $list = if ([TaskbarSmokeNative]::Class($classicButtons) -eq 'MSTaskListWClass') { $classicButtons } else { [TaskbarSmokeNative]::FindWindowEx($classicButtons, [IntPtr]::Zero, 'MSTaskListWClass', [NullString]::Value) }
            $activeList = $list -ne [IntPtr]::Zero -and [TaskbarSmokeNative]::IsWindowVisible($list)
        }
    }
    # Native11 keeps visible legacy containers with a hidden task list. A genuinely active
    # classic/SAB list takes priority before irrelevant native bridge ambiguity is inspected.
    $bridge = [IntPtr]::Zero
    if (-not $activeList) {
        $bridge = [TaskbarSmokeNative]::FindDirect($hostPid, 'Windows.UI.Composition.DesktopWindowContentBridge', $Root, $true)
        if ($bridge -ne [IntPtr]::Zero -and $classicButtons -ne [IntPtr]::Zero -and $list -eq [IntPtr]::Zero) { throw 'Native/classic taskbar layout is ambiguous: legacy container has no task-list surface' }
    }
    if ($bridge -ne [IntPtr]::Zero -and -not $activeList) {
        $backend = 'native11'; $parent = $Root; $surface = $bridge; $role = 'content_bridge'
    } else {
        if ($classicParent -eq [IntPtr]::Zero -or $classicButtons -eq [IntPtr]::Zero) { throw 'Current classic taskbar hierarchy not found' }
        $backend = 'classic'; $parent = $classicParent; $surface = $classicButtons; $role = 'task_buttons'
    }
    if ([TaskbarSmokeNative]::Pid($parent) -ne $hostPid -or [TaskbarSmokeNative]::Pid($surface) -ne $hostPid -or [TaskbarSmokeNative]::GetParent($surface) -ne $parent -or ($backend -eq 'classic' -and [TaskbarSmokeNative]::GetParent($parent) -ne $Root)) { throw 'Taskbar surface ancestry/process differs from root' }
    [ordered]@{backend=$backend;surface_role=$role;root=$Root;parent=$parent;surface=$surface;pid=$hostPid;birth=$birth;key="$($Root.ToInt64()):${hostPid}:$birth"}
}
function Find-SmokeTaskbarView([int]$OwnerPid, $HostState) {
    if ($HostState.backend -eq 'native11') { return [TaskbarSmokeNative]::FindDirect($OwnerPid, 'TrafficMonitorRs.Taskbar.v1', $HostState.root, $false) }
    return [TaskbarSmokeNative]::FindOwned($OwnerPid, 'TrafficMonitorRs.Taskbar.v1', $HostState.root)
}
function Find-SmokeRankingArea([int]$OwnerPid, $HostState) {
    [TaskbarSmokeNative]::FindDirect($OwnerPid, 'TrafficMonitorRs.RankingArea.v1', $HostState.parent, $true)
}
function Wait-OwnedDiagnosticText($Process, [IntPtr]$Controller, [DateTime]$Deadline, $Trace) {
    $lastPhase = ''
    $elapsed = [Diagnostics.Stopwatch]::StartNew()
    while ($true) {
        if ($Process.HasExited) { throw 'Desktop process exited before diagnostic readiness' }
        $controllerPid = [TaskbarSmokeNative]::Pid($Controller)
        $child = [TaskbarSmokeNative]::GetDlgItem($Controller,1002)
        $childPid = if ($child -eq [IntPtr]::Zero) { 0 } else { [TaskbarSmokeNative]::Pid($child) }
        $phase = if ($child -eq [IntPtr]::Zero) { 'diagnostic_child_pending' } else { 'diagnostic_child_found' }
        if ($phase -ne $lastPhase) {
            $Trace.Add([ordered]@{utc=[DateTime]::UtcNow.ToString('o');readiness_elapsed_ms=$elapsed.ElapsedMilliseconds;phase=$phase;controller=$Controller.ToInt64();controller_pid=$controllerPid;expected_pid=$Process.Id;child1002=$child.ToInt64();child_pid=$childPid})
            $lastPhase = $phase
        }
        if ($controllerPid -ne $Process.Id) { throw 'Desktop controller no longer belongs to the original process' }
        $remaining = [Math]::Floor(($Deadline - [DateTime]::UtcNow).TotalMilliseconds)
        if ($remaining -le 0) { throw 'Desktop diagnostic readiness exceeded the original startup deadline' }
        if ($child -eq [IntPtr]::Zero) { Start-Sleep -Milliseconds ([int][Math]::Min(50,$remaining)); continue }
        if ($childPid -ne $Process.Id -or [TaskbarSmokeNative]::GetParent($child) -ne $Controller) { throw 'Diagnostic child identity/parent differs from the original desktop' }
        $class = [Text.StringBuilder]::new(256)
        [void][TaskbarSmokeNative]::GetClassName($child,$class,$class.Capacity)
        if ($class.ToString() -ne 'Static') { throw 'Diagnostic child class differs from the production STATIC control' }
        $timeout = [uint32][Math]::Min(2000,$remaining)
        try { $text = [TaskbarSmokeNative]::TextWithin($child,$timeout) }
        catch {
            $Trace.Add([ordered]@{utc=[DateTime]::UtcNow.ToString('o');readiness_elapsed_ms=$elapsed.ElapsedMilliseconds;phase='diagnostic_read_failed';controller=$Controller.ToInt64();controller_pid=$controllerPid;child1002=$child.ToInt64();child_pid=$childPid;timeout_ms=$timeout;error=$_.Exception.Message})
            throw
        }
        if ($Process.HasExited -or [DateTime]::UtcNow -ge $Deadline) { throw 'Desktop exited or exceeded startup deadline during diagnostic read' }
        if ([TaskbarSmokeNative]::Pid($Controller) -ne $Process.Id -or [TaskbarSmokeNative]::GetDlgItem($Controller,1002) -ne $child -or [TaskbarSmokeNative]::Pid($child) -ne $Process.Id -or [TaskbarSmokeNative]::GetParent($child) -ne $Controller) { throw 'Diagnostic identity changed during readiness read' }
        $Trace.Add([ordered]@{utc=[DateTime]::UtcNow.ToString('o');readiness_elapsed_ms=$elapsed.ElapsedMilliseconds;phase='diagnostic_read_ready';controller=$Controller.ToInt64();controller_pid=$controllerPid;child1002=$child.ToInt64();child_pid=$childPid;timeout_ms=$timeout})
        return $text
    }
}
function Get-DiagnosticLogPath([string]$DiagnosticText) {
    $dataLog = @($DiagnosticText -split "`r?`n" | Where-Object { $_ -cmatch '^(?:本次日志：|Current log: )' })
    if ($dataLog.Count -ne 1) { throw 'Desktop must report exactly one current run log' }
    $path = [regex]::Match($dataLog[0], '^(?:本次日志：|Current log: )(.+)$').Groups[1].Value
    if (-not [IO.Path]::IsPathFullyQualified($path)) { throw 'Desktop current run log must be an absolute path' }
    return [IO.Path]::GetFullPath($path)
}
function Assert-IndependentDataRoot([string]$DiagnosticText, [string]$Root) {
    $dataLog = Get-DiagnosticLogPath $DiagnosticText
    $independentRoot = [IO.Path]::GetFullPath($Root).TrimEnd('\')
    if (-not $dataLog.StartsWith($independentRoot + '\', [StringComparison]::OrdinalIgnoreCase)) { throw 'Desktop did not confirm its log beneath the explicit independent DataRoot' }
}
function Assert-TaskbarReservation($Parent, $Buttons, $View, $Before) {
    if ($View.left -lt $Parent.left -or $View.right -gt $Parent.right -or $View.top -lt $Parent.top -or $View.bottom -gt $Parent.bottom) { throw 'View escapes taskbar host' }
    if ($Buttons.right -ne $View.left -or $View.right -ne $Before.right) { throw 'Reserved region does not meet view bounds' }
}
function Assert-NativeTaskbarReservation($Root, $Bridge, $View, $Ranking, [int]$OwnerPid) {
    if ($Root.pid -le 0 -or $Root.dpi -le 0 -or $Bridge.pid -ne $Root.pid -or $Bridge.dpi -ne $Root.dpi -or $View.pid -ne $OwnerPid -or $View.dpi -ne $Root.dpi) { throw 'Native reservation owner/DPI differs from pinned host' }
    if ($Root.right -le $Root.left -or $Root.bottom -le $Root.top -or $View.right -le $View.left -or $View.left -ne $Root.left -or $View.top -ne $Root.top -or $View.bottom -ne $Root.bottom) { throw 'Native view does not fill the left host strip' }
    if ($Bridge.right -ne $Root.right -or $Bridge.top -ne $Root.top -or $Bridge.bottom -ne $Root.bottom -or $Bridge.right -le $Bridge.left) { throw 'Native bridge does not retain the host right edge and height' }
    $ownedRight = $View.right
    if ($null -ne $Ranking) {
        if ($Ranking.pid -ne $OwnerPid -or $Ranking.dpi -ne $Root.dpi -or $Ranking.left -ne $View.right -or $Ranking.right -le $Ranking.left -or $Ranking.top -ne $Root.top -or $Ranking.bottom -ne $Root.bottom) { throw 'Native ranking entry is not the adjacent owned strip' }
        $ownedRight = $Ranking.right
    }
    if ($Bridge.left -ne $ownedRight) { throw 'Native bridge does not meet the complete owned span' }
}
function Assert-OccupiedTaskbarRefusal([string]$Backend, $Root, $Before, $After, [IntPtr]$View, [string]$DiagnosticText, [int]$OwnedViewCount) {
    if ($View -ne [IntPtr]::Zero -or $OwnedViewCount -ne 0) { throw 'Expected occupied-host refusal with no owned child view' }
    Assert-SameRect $Before $After 'occupied_surface'
    if ($Backend -eq 'classic') {
        if ($DiagnosticText -notmatch 'occupied') { throw 'Expected explicit classic occupied-host refusal' }
        return
    }
    if ($Backend -ne 'native11' -or $Root.pid -le 0 -or $Root.dpi -le 0 -or $Before.hwnd -le 0 -or $Before.pid -ne $Root.pid -or $Before.dpi -ne $Root.dpi -or $After.hwnd -ne $Before.hwnd -or $After.pid -ne $Before.pid -or $After.dpi -ne $Before.dpi) { throw 'Native refused surface identity/DPI changed' }
    if ($Root.right - $Root.left -le $Root.bottom - $Root.top -or $Root.bottom -le $Root.top -or $Before.left -le $Root.left -or $Before.left -ge $Before.right -or $Before.right -ne $Root.right -or $Before.top -ne $Root.top -or $Before.bottom -ne $Root.bottom) { throw 'Native refusal did not start with a pre-reserved full-height right-edge bridge' }
    if ($DiagnosticText -notmatch '(?m)^(?:任务栏：未附着：|Taskbar: Not attached: )native taskbar requires an unreserved (?:(?:primary )?horizontal full-root bridge|full-root bridge with a clear axis)\r?$') { throw 'Expected the explicit native pre-reserved bridge refusal' }
}
function Open-OwnedDesktop($Process, [IntPtr]$Controller) {
    [TaskbarSmokeNative]::SendOwn($Controller, $Process.Id, 16, [UIntPtr]::Zero, [IntPtr]::Zero)
    [TaskbarSmokeNative]::SendOwn($Controller, $Process.Id, 273, [UIntPtr]40001, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 200
    if (-not [TaskbarSmokeNative]::IsWindowVisible($Controller)) { throw 'Public controller Open command did not open desktop' }
}
function Get-NotificationWidthEvidence($Samples) {
    $observations = @($Samples)
    $widths = [Collections.Generic.List[object]]::new()
    $comparable = $observations.Count -ge 2
    $identity = $null
    foreach ($sample in $observations) {
        $width = $null
        $taskbar = $sample.taskbar
        $notify = $sample.notification_area
        if ($taskbar -and $notify -and $taskbar.hwnd -gt 0 -and $taskbar.pid -gt 0 -and $taskbar.dpi -gt 0 -and $notify.pid -eq $taskbar.pid -and $notify.dpi -eq $taskbar.dpi -and $notify.right -gt $notify.left) {
            $width = $notify.right - $notify.left
            $sampleIdentity = "$($taskbar.hwnd):$($taskbar.pid):$($taskbar.dpi)"
            if ($null -eq $identity) { $identity = $sampleIdentity }
            elseif ($identity -ne $sampleIdentity) { $comparable = $false }
        } else { $comparable = $false }
        $widths.Add($width)
    }
    $changed = $null
    $state = 'unknown'
    if ($comparable) {
        $changed = @($widths | Sort-Object -Unique).Count -gt 1
        $state = if ($changed) { 'exercised' } else { 'not_exercised' }
    }
    [ordered]@{state=$state;width_change_observed=$changed;same_root_and_dpi=$comparable;widths=$widths.ToArray();before=$(if($observations.Count){$observations[0]}else{$null});after=$(if($observations.Count){$observations[-1]}else{$null})}
}
function Get-MemoryBracketState($Bracket) {
    if ($Bracket.desktop_before -cne $Bracket.desktop_after -or $Bracket.view_before -cne $Bracket.view_after) { return 'read_race' }
    $desktop = [regex]::Match($Bracket.desktop_after, '^(?:内存：|Memory: ).*\(([0-9]+)%\)$')
    $view = [regex]::Match($Bracket.view_after, '(?:^|\s)(?:内存|Memory) ([0-9]+) ?%(?:\s|$)')
    if (-not $desktop.Success -or -not $view.Success) { return 'await_numeric' }
    if ($desktop.Groups[1].Value -ne $view.Groups[1].Value) { throw "Stable numeric memory mismatch: $($Bracket.view_after) / $($Bracket.desktop_after)" }
    return 'matched_numeric'
}
function Read-OwnedMemoryText($Process, [IntPtr]$Window, [IntPtr]$Parent, [string]$Class, [DateTime]$Deadline) {
    if ($Process.HasExited) { throw 'Desktop exited during numeric preflight' }
    $actualPid = [TaskbarSmokeNative]::Pid($Window)
    $actualParent = [TaskbarSmokeNative]::GetParent($Window)
    if ($actualPid -ne $Process.Id -or $actualParent -ne $Parent) { throw "Memory preflight HWND owner/parent changed; hwnd=$($Window.ToInt64()) pid=$actualPid expected_pid=$($Process.Id) parent=$($actualParent.ToInt64()) expected_parent=$($Parent.ToInt64())" }
    $name = [Text.StringBuilder]::new(256)
    [void][TaskbarSmokeNative]::GetClassName($Window,$name,$name.Capacity)
    if ($name.ToString() -ne $Class) { throw "Memory preflight HWND class changed; hwnd=$($Window.ToInt64()) class=$name expected_class=$Class" }
    $remaining = [Math]::Floor(($Deadline - [DateTime]::UtcNow).TotalMilliseconds)
    if ($remaining -le 0) { throw 'Numeric preflight exhausted original startup deadline' }
    $text = [TaskbarSmokeNative]::TextWithin($Window,[uint32][Math]::Min(2000,$remaining))
    if ($Process.HasExited -or [DateTime]::UtcNow -ge $Deadline -or [TaskbarSmokeNative]::Pid($Window) -ne $Process.Id -or [TaskbarSmokeNative]::GetParent($Window) -ne $Parent) { throw "Memory preflight identity/deadline changed during read; hwnd=$($Window.ToInt64()) expected_pid=$($Process.Id)" }
    return $text
}
function Read-OwnedMemoryBracket($Process, [IntPtr]$Controller, [IntPtr]$View, [IntPtr]$Parent, [DateTime]$Deadline) {
    if ($Process.HasExited) { throw 'Desktop exited during numeric preflight' }
    if ([TaskbarSmokeNative]::Pid($Controller) -ne $Process.Id) { throw 'Memory controller no longer belongs to the original process' }
    $label = [TaskbarSmokeNative]::GetDlgItem($Controller,1001)
    $d1 = Read-OwnedMemoryText $Process $label $Controller 'Static' $Deadline
    $v1 = Read-OwnedMemoryText $Process $View $Parent 'TrafficMonitorRs.Taskbar.v1' $Deadline
    $v2 = Read-OwnedMemoryText $Process $View $Parent 'TrafficMonitorRs.Taskbar.v1' $Deadline
    $d2 = Read-OwnedMemoryText $Process $label $Controller 'Static' $Deadline
    if ([TaskbarSmokeNative]::GetDlgItem($Controller,1001) -ne $label) { throw 'Memory label replaced during bracket' }
    [ordered]@{desktop_before=$d1;view_before=$v1;view_after=$v2;desktop_after=$d2;controller=$Controller.ToInt64();label=$label.ToInt64();view=$View.ToInt64();expected_pid=$Process.Id}
}
function Wait-OwnedNumericSamples($Process, [IntPtr]$Controller, [IntPtr]$View, [IntPtr]$Parent, [DateTime]$Deadline, $Trace) {
    $samples = [Collections.Generic.List[object]]::new()
    $elapsed = [Diagnostics.Stopwatch]::StartNew()
    $phase = 'not_observed'
    while ($samples.Count -lt 3) {
        if ([DateTime]::UtcNow -ge $Deadline) { throw "Numeric memory preflight timed out; phase=$phase accepted=$($samples.Count)" }
        $bracket = $null
        $geometryBefore = $null
        $geometryAfter = $null
        try {
            $geometryBefore = Get-Geometry $View
            $bracket = Read-OwnedMemoryBracket $Process $Controller $View $Parent $Deadline
            $geometryAfter = Get-Geometry $View
            if ([DateTime]::UtcNow -ge $Deadline) { throw 'Numeric startup readiness exceeded the original startup deadline during geometry read' }
            $phase = Get-MemoryBracketState $bracket
            if ($phase -eq 'matched_numeric' -and $bracket.view_after -match '(?i)(?:\bSampling\b|采样中)') { $phase = 'await_taskbar_content' }
            if (($geometryBefore | ConvertTo-Json -Compress) -cne ($geometryAfter | ConvertTo-Json -Compress)) { $phase = 'read_race' }
        } catch {
            $Trace.Add([ordered]@{utc=[DateTime]::UtcNow.ToString('o');phase='memory_preflight_failed';elapsed_ms=$elapsed.ElapsedMilliseconds;controller=$Controller.ToInt64();view=$View.ToInt64();expected_pid=$Process.Id;bracket=$bracket;geometry_before=$geometryBefore;geometry_after=$geometryAfter;error=$_.Exception.Message})
            throw
        }
        if ($phase -eq 'matched_numeric' -and $samples.Count -gt 0 -and ($samples[-1].view_geometry | ConvertTo-Json -Compress) -cne ($geometryAfter | ConvertTo-Json -Compress)) {
            $Trace.Add([ordered]@{utc=[DateTime]::UtcNow.ToString('o');phase='startup_layout_changed';elapsed_ms=$elapsed.ElapsedMilliseconds;previous_geometry=$samples[-1].view_geometry;geometry_after=$geometryAfter;accepted_before=$samples.Count})
            $samples.Clear()
        }
        $Trace.Add([ordered]@{utc=[DateTime]::UtcNow.ToString('o');phase=$phase;elapsed_ms=$elapsed.ElapsedMilliseconds;bracket=$bracket;geometry_before=$geometryBefore;geometry_after=$geometryAfter;accepted_before=$samples.Count})
        if ($phase -eq 'matched_numeric') {
            $samples.Add([ordered]@{at=[DateTime]::UtcNow.ToString('o');desktop=$bracket.desktop_after;taskbar=$bracket.view_after;bracket=$bracket;view_geometry=$geometryAfter})
            if ($samples.Count -eq 3) { return ,$samples.ToArray() }
            $pause = 1100
        } else {
            $samples.Clear() # Three consecutive exact matches; earlier accepted observations remain in Trace.
            $pause = 50
        }
        $remaining = [Math]::Floor(($Deadline - [DateTime]::UtcNow).TotalMilliseconds)
        if ($remaining -le $pause -and $phase -eq 'matched_numeric') { throw 'Insufficient original startup budget for three spaced numeric samples' }
        if ($remaining -le 0) { throw "Numeric memory preflight timed out; phase=$phase" }
        Start-Sleep -Milliseconds ([int][Math]::Min($pause,$remaining))
    }
}
function Assert-SameRect($First, $Second, [string]$Context = 'rectangle_comparison') {
    foreach ($key in @('left', 'top', 'right', 'bottom')) {
        if ($First[$key] -ne $Second[$key]) {
            $expected = $First | ConvertTo-Json -Compress -Depth 4
            $actual = $Second | ConvertTo-Json -Compress -Depth 4
            $failure = [InvalidOperationException]::new("Geometry changed at ${key}; context=$Context expected=$expected actual=$actual")
            $failure.Data['geometry_context'] = $Context
            $failure.Data['geometry_coordinate'] = $key
            $failure.Data['geometry_expected_json'] = $expected
            $failure.Data['geometry_actual_json'] = $actual
            throw $failure
        }
    }
}
function Get-StableInitialGeometry([IntPtr]$Parent, [IntPtr]$Buttons, [IntPtr]$View, $Observations, [DateTime]$Deadline = [DateTime]::MaxValue, [string]$Backend = 'classic', [IntPtr]$Root = [IntPtr]::Zero, [IntPtr]$Ranking = [IntPtr]::Zero) {
    # Window queries are separate calls. Read in both orders and retain every
    # attempt so a changing shell layout is distinguishable from a stable failure.
    $timer = [Diagnostics.Stopwatch]::StartNew()
    do {
        if ([DateTime]::UtcNow -ge $Deadline) { break }
        try {
            $surfaceKey = if ($Backend -eq 'native11') { 'bridge' } else { 'buttons' }
            $first = [ordered]@{ parent = Get-Geometry $Parent }
            $first[$surfaceKey] = Get-Geometry $Buttons
            $first.view = Get-Geometry $View
            if ($Root -ne [IntPtr]::Zero) { $first.root = Get-Geometry $Root }
            if ($Backend -eq 'native11') { $first.ranking = if ($Ranking -ne [IntPtr]::Zero) { Get-Geometry $Ranking } else { $null } }
            $lastRanking = if ($Backend -eq 'native11' -and $Ranking -ne [IntPtr]::Zero) { Get-Geometry $Ranking } else { $null }
            $lastRoot = if ($Root -ne [IntPtr]::Zero) { Get-Geometry $Root } else { $null }
            $lastView = Get-Geometry $View
            $lastButtons = Get-Geometry $Buttons
            $lastParent = Get-Geometry $Parent
            $last = [ordered]@{ parent = $lastParent }
            $last[$surfaceKey] = $lastButtons
            $last.view = $lastView
            if ($Root -ne [IntPtr]::Zero) { $last.root = $lastRoot }
            if ($Backend -eq 'native11') { $last.ranking = $lastRanking }
            $stable = ($first | ConvertTo-Json -Compress -Depth 4) -ceq ($last | ConvertTo-Json -Compress -Depth 4)
            $Observations.Add([ordered]@{ elapsed_ms = $timer.ElapsedMilliseconds; first = $first; last = $last; stable = $stable })
            if ($stable -and $timer.ElapsedMilliseconds -le 1000 -and [DateTime]::UtcNow -lt $Deadline) { return $last }
        } catch {
            $Observations.Add([ordered]@{ elapsed_ms = $timer.ElapsedMilliseconds; reason = $_.Exception.Message; stable = $false })
        }
        $remaining = [Math]::Min(1000 - $timer.ElapsedMilliseconds, [Math]::Floor(($Deadline - [DateTime]::UtcNow).TotalMilliseconds))
        if ($remaining -le 0) { break }
        Start-Sleep -Milliseconds ([int][Math]::Min(25,$remaining))
    } while ($timer.ElapsedMilliseconds -lt 1000)
    throw 'Initial taskbar geometry did not remain stable within one second and the original startup deadline'
}
function Save-TaskbarScreenshot([IntPtr]$Taskbar, [string]$Path) {
    $bounds = [TaskbarSmokeNative]::Bounds($Taskbar)
    $bitmap = [Drawing.Bitmap]::new($bounds.Right - $bounds.Left, $bounds.Bottom - $bounds.Top)
    $graphics = [Drawing.Graphics]::FromImage($bitmap)
    try {
        $graphics.CopyFromScreen($bounds.Left, $bounds.Top, 0, 0, $bitmap.Size)
        $bitmap.Save($Path, [Drawing.Imaging.ImageFormat]::Png)
    } finally { $graphics.Dispose(); $bitmap.Dispose() }
}
function Get-DetailsObservation($Process, [IntPtr]$ExpectedWindow) {
    if ($Process.HasExited) { throw 'Pinned details fixture exited during the taskbar watch' }
    $window = [TaskbarSmokeNative]::FindOwned($Process.Id, 'TrafficMonitorRs.ProcessDetails.v1', [IntPtr]::Zero)
    if ($window -eq [IntPtr]::Zero -or ($ExpectedWindow -ne [IntPtr]::Zero -and $window -ne $ExpectedWindow)) { throw 'Pinned details HWND disappeared or was replaced during the transition' }
    $context = [TaskbarSmokeNative]::GetWindowDpiAwarenessContext($window)
    $visible = [TaskbarSmokeNative]::IsWindowVisible($window)
    $aware = [TaskbarSmokeNative]::AreDpiAwarenessContextsEqual($context, [IntPtr](-4))
    if (-not $visible -or -not $aware) { throw 'Production details HWND must be visible and per-monitor-v2 aware before manual scaling' }
    [ordered]@{ window = Get-Geometry $window; visible = $visible; awareness = [TaskbarSmokeNative]::GetAwarenessFromDpiAwarenessContext($context); per_monitor_v2 = $aware }
}
function Measure-TextContrast([string]$Path, $View, $Taskbar) {
    $bitmap = [Drawing.Bitmap]::new($Path)
    $darkPixels = 0
    try {
        for ($y = $View.top - $Taskbar.top; $y -lt $View.bottom - $Taskbar.top; $y++) {
            for ($x = $View.left - $Taskbar.left; $x -lt $View.right - $Taskbar.left; $x++) {
                $pixel = $bitmap.GetPixel($x, $y)
                if ($pixel.R -lt 128 -and $pixel.G -lt 128 -and $pixel.B -lt 128) { $darkPixels++ }
            }
        }
    } finally { $bitmap.Dispose() }
    if ($darkPixels -lt 20) { throw 'The captured taskbar view has insufficient visible dark text pixels' }
    return $darkPixels
}

$oldDpi = [TaskbarSmokeNative]::SetThreadDpiAwarenessContext([IntPtr](-4))
$appProcess = $null
$record = $null
$events = $null
$occupancy = $null
$detailsProcess = $null
$detailsWindow = [IntPtr]::Zero
$startupTrace = [Collections.Generic.List[object]]::new()
try {
    $root = [TaskbarSmokeNative]::FindWindow('Shell_TrayWnd', [NullString]::Value)
    $hostState = Get-SmokeTaskbarHost $root
    $parent = $hostState.parent; $surface = $hostState.surface
    $before = Get-Geometry $surface
    $hostGeometry = Get-Geometry $parent
    if ($hostState.backend -eq 'native11' -and -not $ExpectOccupied) { Assert-SameRect (Get-Geometry $root) $before 'native_unreserved_startup_surface' }
    if ($DetailsProcessId -gt 0) {
        $detailsProcess = Get-Process -Id $DetailsProcessId
        $null = $detailsProcess.Handle # Pin the original lifetime, not a future reuse of its PID.
        $expectedDetails = (Resolve-Path -LiteralPath $DetailsExecutable).Path
        if (-not [string]::Equals($detailsProcess.MainModule.FileName, $expectedDetails, [StringComparison]::OrdinalIgnoreCase)) { throw 'Details PID image path differs from the reviewed fixture' }
        $initialDetails = Get-DetailsObservation $detailsProcess ([IntPtr]::Zero)
        $detailsWindow = [IntPtr]$initialDetails.window.hwnd
        $detailsIdentity = [ordered]@{ pid = $detailsProcess.Id; creation_utc = $detailsProcess.StartTime.ToUniversalTime().ToString('o'); executable = $expectedDetails; sha256 = (Get-FileHash -LiteralPath $expectedDetails -Algorithm SHA256).Hash; initial = $initialDetails }
    }
    $launch = @{ FilePath = (Resolve-Path -LiteralPath $Executable).Path; PassThru = $true; WindowStyle = 'Hidden' }
    if ($DataRoot) {
        $independentRoot = [IO.Path]::GetFullPath($DataRoot).TrimEnd('\')
        if ($independentRoot.EndsWith(':')) { throw 'Use a dedicated independent DataRoot, not a drive root' }
        $launch.ArgumentList = '"' + $independentRoot + '"'
    }
    $appProcess = Start-Process @launch
    $deadline = [DateTime]::UtcNow.AddSeconds(10)
    $controller = [IntPtr]::Zero
    while ([DateTime]::UtcNow -lt $deadline -and -not $appProcess.HasExited) {
        $controller = [TaskbarSmokeNative]::FindOwned($appProcess.Id, 'TrafficMonitorRs.Desktop.v1', [IntPtr]::Zero)
        if ($controller -ne [IntPtr]::Zero) { break }
        Start-Sleep -Milliseconds 100
    }
    if ($controller -eq [IntPtr]::Zero) {
        $startupTrace.Add([ordered]@{utc=[DateTime]::UtcNow.ToString('o');phase='controller_startup_failed';controller=0;expected_pid=$appProcess.Id;process_exited=$appProcess.HasExited;deadline_utc=$deadline.ToString('o')})
        throw 'Desktop controller missing'
    }
    if ([TaskbarSmokeNative]::Elevated($appProcess.Handle)) { throw 'Application is elevated' }
    $details = Wait-OwnedDiagnosticText $appProcess $controller $deadline $startupTrace
    $startupHost = Get-SmokeTaskbarHost $root
    if ($startupHost.key -ne $hostState.key -or $startupHost.backend -ne $hostState.backend -or $startupHost.surface -ne $surface) { throw 'Taskbar generation/surface changed during application startup' }
    $view = Find-SmokeTaskbarView $appProcess.Id $hostState
    $windowsVersion = Get-ItemProperty 'HKLM:/SOFTWARE/Microsoft/Windows NT/CurrentVersion'
    $shellProcess = Get-Process -Id ([TaskbarSmokeNative]::Pid($root))
    $loadedStartAllBack = $shellProcess.Modules | Where-Object { $_.ModuleName -eq 'StartAllBackX64.dll' } | Select-Object -First 1
    if ($hostState.backend -eq 'classic' -and $null -eq $loadedStartAllBack) { throw 'StartAllBack is not loaded in the actual classic taskbar process' }
    $startAllBackPath = "$env:LOCALAPPDATA/StartAllBack/StartAllBackX64.dll"
    $record = [ordered]@{
        observed_utc = [DateTime]::UtcNow.ToString('o'); executable = (Resolve-Path $Executable).Path
        binary_sha256 = (Get-FileHash $Executable -Algorithm SHA256).Hash; startup_observations=$startupTrace.ToArray()
        process_id = $appProcess.Id; elevated = $false; platform = [Environment]::OSVersion.Version.ToString()
        windows_build = "$($windowsVersion.CurrentBuildNumber).$($windowsVersion.UBR)"; process_architecture = [Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture.ToString()
        startallback = $(if (Test-Path -LiteralPath $startAllBackPath) { (Get-Item -LiteralPath $startAllBackPath).VersionInfo.FileVersion } else { $null })
        loaded_startallback = $(if ($loadedStartAllBack) { $loadedStartAllBack.FileName } else { $null }); loaded_startallback_version = $(if ($loadedStartAllBack) { $loadedStartAllBack.FileVersionInfo.FileVersion } else { $null })
        scale_percent = [TaskbarSmokeNative]::GetDpiForWindow($parent) * 100 / 96
        backend = $hostState.backend; reservation_surface_role = $hostState.surface_role; shell_process_birth = $hostState.birth
        taskbar = Get-Geometry $root; parent = $hostGeometry; reservation_surface_before = $before; task_buttons_before = $(if ($hostState.backend -eq 'classic') { $before } else { $null }); desktop_details = $details
        physical_mouse_click_tested = $false; shortcut_double_click_tested = $false
        notification_width_evidence = Get-NotificationWidthEvidence @()
    }
    if ($DataRoot) {
        Assert-IndependentDataRoot $details $independentRoot
        $record.independent_data_root = $independentRoot
    }
    if ($detailsProcess) { $record.details_fixture = $detailsIdentity }
    if ($ExpectOccupied) {
        $refusedRoot = Get-Geometry $root
        if ($hostState.backend -eq 'native11') { Assert-SameRect $hostGeometry $refusedRoot 'occupied_native_root' }
        $refusedViewCount = [TaskbarSmokeNative]::CountOwned($appProcess.Id, 'TrafficMonitorRs.Taskbar.v1', $root)
        Assert-OccupiedTaskbarRefusal $hostState.backend $refusedRoot $before (Get-Geometry $surface) $view $details $refusedViewCount
        $record.occupied_host_refused_without_resize = $true
    } else {
        if ($view -eq [IntPtr]::Zero) { throw "Taskbar view missing: $details" }
        # Memory can be numeric while CPU/network are still Sampling. Establish content and
        # measured-view readiness before freezing the baseline for the second-instance transaction.
        $samples = Wait-OwnedNumericSamples $appProcess $controller $view $parent $deadline $startupTrace
        $record.startup_observations = $startupTrace.ToArray()
        $record.startup_readiness = [ordered]@{numeric_memory_samples=3;owned_view_sampling_finished=$true;view_geometry_stable=$true;future_owner_layout_frozen=$false}
        $record.initial_geometry_observations = [Collections.Generic.List[object]]::new()
        $ranking = Find-SmokeRankingArea $appProcess.Id $hostState
        $initial = Get-StableInitialGeometry $parent $surface $view $record.initial_geometry_observations $deadline $hostState.backend $root $ranking
        $viewGeometry = $initial.view
        $during = if ($hostState.backend -eq 'native11') { $initial.bridge } else { $initial.buttons }
        $hostGeometry = $initial.parent
        $record.initial_parent = $hostGeometry
        $record.initial_view = $viewGeometry
        $record.initial_reservation_surface = $during
        $record.initial_buttons = if ($hostState.backend -eq 'classic') { $during } else { $null }
        if ($hostState.backend -eq 'native11') { $record.initial_ranking_area = $initial.ranking }
        if ([TaskbarSmokeNative]::GetParent($view) -ne $parent -or -not [TaskbarSmokeNative]::IsChild($parent, $view)) { throw 'View is not a direct taskbar child' }
        if (([TaskbarSmokeNative]::GetStyle($view, -16).ToInt64() -band 0x40000000) -eq 0) { throw 'Taskbar view lacks WS_CHILD' }
        if (-not [TaskbarSmokeNative]::IsWindowVisible($view)) { throw 'Taskbar child is not visible' }
        if ($hostState.backend -eq 'native11') { Assert-NativeTaskbarReservation $initial.root $during $viewGeometry $initial.ranking $appProcess.Id }
        else { Assert-TaskbarReservation $hostGeometry $during $viewGeometry $before }
        # A second instance exercises real occupied-host failure without changing the original program.
        if (-not $SkipOccupiedProbe) {
            $occupiedReport = [IO.Path]::ChangeExtension([IO.Path]::GetFullPath($Report), '.occupied.json')
            $occupiedArguments = @{ Executable = $Executable; Report = $occupiedReport; ExpectOccupied = $true }
            if ($DataRoot) { $occupiedArguments.DataRoot = Join-Path $independentRoot 'occupied-probe' }
            & $PSCommandPath @occupiedArguments
            $record.occupied_instance_evidence = $occupiedReport
        }
        $record.occupied_probe_skipped = [bool]$SkipOccupiedProbe
        if ($RecoveryWatchSeconds -gt 0) {
            # Observation only: the operator coordinates actual Explorer/settings actions separately.
            # A synthetic TaskbarCreated message is never sent or counted as a shell reconstruction.
            $watch = [Diagnostics.Stopwatch]::StartNew()
            $events = [Collections.Generic.List[object]]::new()
            $hostKey = $hostState.key
            $pendingAt = $null
            $lastLayout = ''
            $absent = $false
            $occupancyPhase = 0
            $invalidSince = $null
            $occupancySteadyAt = $null
            $nextDetailsObservation = 0
            Write-Output "RECOVERY_WATCH_READY pid=$($appProcess.Id) seconds=$RecoveryWatchSeconds"
            while ($watch.Elapsed.TotalSeconds -lt $RecoveryWatchSeconds) {
                if ($detailsProcess -and $watch.ElapsedMilliseconds -ge $nextDetailsObservation) {
                    $detailSample = Get-DetailsObservation $detailsProcess $detailsWindow
                    $events.Add([ordered]@{ event = 'details_observation'; utc = [DateTime]::UtcNow.ToString('o'); elapsed_ms = $watch.ElapsedMilliseconds; details = $detailSample })
                    $nextDetailsObservation = $watch.ElapsedMilliseconds + 250
                }
                if ($ExerciseOccupancy -and $occupancyPhase -eq 0 -and $watch.Elapsed.TotalSeconds -ge 1) {
                    $occupancy = [TaskbarOccupancyFixture]::new()
                    $events.Add([ordered]@{ event = 'test_occupants_created'; utc = [DateTime]::UtcNow.ToString('o'); elapsed_ms = $watch.ElapsedMilliseconds; windows = $occupancy.Windows; minimized_taskbar_windows = 12; notification_icon_visible_requests = 3; notification_icon_registration_verified = $false; notification_visibility_policy_changed = $false })
                    $occupancyPhase = 1
                    $occupancySteadyAt = $watch.ElapsedMilliseconds + 2000
                    $lastLayout = ''
                }
                if ($ExerciseOccupancy -and $occupancyPhase -eq 1 -and $null -ne $occupancySteadyAt -and $watch.ElapsedMilliseconds -ge $occupancySteadyAt) {
                    $steadyRoot = [TaskbarSmokeNative]::FindWindow('Shell_TrayWnd', [NullString]::Value)
                    $steadyScreenshot = [IO.Path]::ChangeExtension([IO.Path]::GetFullPath($Report), '.occupants-steady.png')
                    Save-TaskbarScreenshot $steadyRoot $steadyScreenshot
                    $events.Add([ordered]@{ event = 'test_occupants_steady'; utc = [DateTime]::UtcNow.ToString('o'); elapsed_ms = $watch.ElapsedMilliseconds; screenshot = $steadyScreenshot })
                    $occupancySteadyAt = $null
                }
                if ($ExerciseOccupancy -and $occupancyPhase -eq 1 -and $watch.Elapsed.TotalSeconds -ge $RecoveryWatchSeconds - 2) {
                    $occupancy.Dispose(); $occupancy = $null
                    $events.Add([ordered]@{ event = 'test_occupants_removed'; utc = [DateTime]::UtcNow.ToString('o'); elapsed_ms = $watch.ElapsedMilliseconds })
                    $occupancyPhase = 2
                    $lastLayout = ''
                }
                if ($appProcess.HasExited) { throw 'Application exited during recovery observation' }
                $observedRoot = [TaskbarSmokeNative]::FindWindow('Shell_TrayWnd', [NullString]::Value)
                if ($observedRoot -eq [IntPtr]::Zero) {
                    if (-not $absent) {
                        $events.Add([ordered]@{ event = 'taskbar_absent'; utc = [DateTime]::UtcNow.ToString('o'); elapsed_ms = $watch.ElapsedMilliseconds })
                        $absent = $true
                    }
                    Start-Sleep -Milliseconds 25
                    continue
                }
                try {
                    $observedPid = [TaskbarSmokeNative]::Pid($observedRoot)
                    $observedKey = "$($observedRoot.ToInt64()):${observedPid}:$([TaskbarSmokeNative]::ProcessBirth($observedPid))"
                } catch {
                    $events.Add([ordered]@{ event='root_identity_query_raced_destruction';utc=[DateTime]::UtcNow.ToString('o');elapsed_ms=$watch.ElapsedMilliseconds;reason=$_.Exception.Message })
                    if ($null -ne $pendingAt -and $watch.ElapsedMilliseconds - $pendingAt -gt 5000) { throw 'Taskbar root identity queries exceeded recovery deadline' }
                    if ($null -eq $invalidSince) { $invalidSince = $watch.ElapsedMilliseconds }
                    if ($null -eq $pendingAt -and $watch.ElapsedMilliseconds - $invalidSince -gt 1000) { throw 'Taskbar root identity queries failed for more than 1 second' }
                    Start-Sleep -Milliseconds 25
                    continue
                }
                if ($observedKey -ne $hostKey -or $absent) {
                    $pendingAt = $watch.ElapsedMilliseconds
                    $events.Add([ordered]@{ event = 'root_first_observed'; utc = [DateTime]::UtcNow.ToString('o'); elapsed_ms = $pendingAt; previous_host = $hostKey; current_host = $observedKey })
                    $hostKey = $observedKey
                    $absent = $false
                }
                try { $observedHost = Get-SmokeTaskbarHost $observedRoot }
                catch {
                    $events.Add([ordered]@{ event='host_discovery_pending';utc=[DateTime]::UtcNow.ToString('o');elapsed_ms=$watch.ElapsedMilliseconds;reason=$_.Exception.Message })
                    if ($null -eq $invalidSince) { $invalidSince = $watch.ElapsedMilliseconds }
                    if ($null -ne $pendingAt -and $watch.ElapsedMilliseconds - $pendingAt -gt 5000) { throw 'Taskbar host discovery exceeded recovery deadline' }
                    if ($null -eq $pendingAt -and $watch.ElapsedMilliseconds - $invalidSince -gt 1000) { throw 'Taskbar host discovery failed for more than 1 second' }
                    Start-Sleep -Milliseconds 25
                    continue
                }
                if ($observedHost.key -ne $observedKey) { continue } # Root changed during separate metadata queries.
                $observedParent = $observedHost.parent; $observedSurface = $observedHost.surface
                $observedView = Find-SmokeTaskbarView $appProcess.Id $observedHost
                if ($observedParent -eq [IntPtr]::Zero -or $observedSurface -eq [IntPtr]::Zero -or $observedView -eq [IntPtr]::Zero) {
                    if ($null -ne $pendingAt -and $watch.ElapsedMilliseconds - $pendingAt -gt 5000) { throw 'Taskbar recovery exceeded 5 seconds from first observed root' }
                    if ($null -eq $invalidSince) { $invalidSince = $watch.ElapsedMilliseconds }
                    if ($null -eq $pendingAt -and $watch.ElapsedMilliseconds - $invalidSince -gt 1000) { throw 'Existing taskbar lost its visible monitor for more than 1 second' }
                    Start-Sleep -Milliseconds 25
                    continue
                }
                try {
                    $actualView = Get-Geometry $observedView
                    $actualParent = Get-Geometry $observedParent
                    $actualSurface = Get-Geometry $observedSurface
                    $actualRoot = Get-Geometry $observedRoot
                    $observedRanking = Find-SmokeRankingArea $appProcess.Id $observedHost
                    $actualRanking = if ($observedRanking -ne [IntPtr]::Zero) { Get-Geometry $observedRanking } else { $null }
                } catch {
                    # Destruction can race enumeration. Preserve the observation and rediscover;
                    # the same finite recovery/layout deadline still applies on the next pass.
                    $events.Add([ordered]@{ event = 'window_query_raced_destruction'; utc = [DateTime]::UtcNow.ToString('o'); elapsed_ms = $watch.ElapsedMilliseconds; reason = $_.Exception.Message })
                    if ($null -ne $pendingAt -and $watch.ElapsedMilliseconds - $pendingAt -gt 5000) { throw 'Taskbar recovery window queries exceeded 5 seconds' }
                    if ($null -eq $invalidSince) { $invalidSince = $watch.ElapsedMilliseconds }
                    if ($null -eq $pendingAt -and $watch.ElapsedMilliseconds - $invalidSince -gt 1000) { throw 'Existing taskbar window queries failed for more than 1 second' }
                    Start-Sleep -Milliseconds 25
                    continue
                }
                $count = [TaskbarSmokeNative]::CountOwned($appProcess.Id, 'TrafficMonitorRs.Taskbar.v1', $observedRoot)
                $valid = $count -eq 1 -and [TaskbarSmokeNative]::IsWindowVisible($observedView) -and
                    [TaskbarSmokeNative]::GetParent($observedView) -eq $observedParent -and
                    $actualView.left -ge $actualParent.left -and $actualView.right -le $actualParent.right -and
                    $actualView.top -ge $actualParent.top -and $actualView.bottom -le $actualParent.bottom
                if ($observedHost.backend -eq 'native11') {
                    try { Assert-NativeTaskbarReservation $actualRoot $actualSurface $actualView $actualRanking $appProcess.Id }
                    catch { $valid = $false }
                } else { $valid = $valid -and $actualSurface.right -eq $actualView.left }
                if ($count -gt 1) { throw 'Duplicate taskbar views detected' }
                if ($valid) {
                    $invalidSince = $null
                    if ($null -ne $pendingAt) {
                        $recoveryMs = $watch.ElapsedMilliseconds - $pendingAt
                        if ($recoveryMs -gt 5000) { throw "Taskbar recovery exceeded deadline: $recoveryMs ms" }
                        $events.Add([ordered]@{ event = 'visible_recovered'; utc = [DateTime]::UtcNow.ToString('o'); elapsed_ms = $watch.ElapsedMilliseconds; recovery_ms = $recoveryMs; backend=$observedHost.backend; taskbar = (Get-Geometry $observedRoot); parent = $actualParent; view = $actualView; reservation_surface=$actualSurface; ranking_area=$actualRanking; text = [TaskbarSmokeNative]::Text($observedView); child_count = $count })
                        $pendingAt = $null
                    }
                    $notify = [TaskbarSmokeNative]::FindWindowEx($observedRoot, [IntPtr]::Zero, 'TrayNotifyWnd', [NullString]::Value)
                    $notifyGeometry = $null
                    if ($notify -ne [IntPtr]::Zero) {
                        try { $notifyGeometry = Get-Geometry $notify } catch {
                            $events.Add([ordered]@{ event = 'notification_query_raced_destruction'; utc = [DateTime]::UtcNow.ToString('o'); elapsed_ms = $watch.ElapsedMilliseconds; reason = $_.Exception.Message })
                        }
                    }
                    $layout = [ordered]@{backend=$observedHost.backend;taskbar=$actualRoot;parent=$actualParent;view=$actualView;surface=$actualSurface;ranking=$actualRanking;notification_area=$notifyGeometry} | ConvertTo-Json -Compress
                    if ($layout -ne $lastLayout) {
                        $events.Add([ordered]@{ event = 'visible_layout'; utc = [DateTime]::UtcNow.ToString('o'); elapsed_ms = $watch.ElapsedMilliseconds; backend=$observedHost.backend;reservation_surface_role=$observedHost.surface_role;taskbar = $actualRoot; parent = $actualParent; view = $actualView; reservation_surface=$actualSurface;ranking_area=$actualRanking;task_buttons = $(if($observedHost.backend -eq 'classic'){$actualSurface}else{$null}); notification_area = $notifyGeometry; text = [TaskbarSmokeNative]::Text($observedView) })
                        if ($ExerciseOccupancy) {
                            $phaseScreenshot = [IO.Path]::ChangeExtension([IO.Path]::GetFullPath($Report), ".phase-$occupancyPhase.png")
                            Save-TaskbarScreenshot $observedRoot $phaseScreenshot
                        }
                        $lastLayout = $layout
                    }
                    $root = $observedRoot; $parent = $observedParent; $surface = $observedSurface; $view = $observedView
                    $hostState = $observedHost
                    $hostGeometry = $actualParent; $viewGeometry = $actualView; $during = $actualSurface
                    # Cleanup must restore the current generation/layout, not the pre-restart HWND.
                    $before = [ordered]@{}; foreach ($key in $actualSurface.Keys) { $before[$key] = $actualSurface[$key] }
                    if ($hostState.backend -eq 'native11') { $before.left=$actualRoot.left;$before.right=$actualRoot.right;$before.top=$actualRoot.top;$before.bottom=$actualRoot.bottom }
                    else { $before.right = $actualView.right }
                } elseif ($null -ne $pendingAt -and $watch.ElapsedMilliseconds - $pendingAt -gt 5000) {
                    throw 'Rebuilt taskbar child remained clipped or overlapped beyond the deadline'
                } else {
                    if ($null -eq $invalidSince) { $invalidSince = $watch.ElapsedMilliseconds }
                    if ($null -eq $pendingAt -and $watch.ElapsedMilliseconds - $invalidSince -gt 1000) { throw 'Existing taskbar monitor remained clipped or overlapped for more than 1 second' }
                }
                Start-Sleep -Milliseconds 25
            }
            $record.recovery_observations = $events.ToArray()
            $record.notification_width_evidence = Get-NotificationWidthEvidence @($events | Where-Object event -eq 'visible_layout')
            if ($detailsProcess) { $record.details_at_watch_end = Get-DetailsObservation $detailsProcess $detailsWindow }
            $record.root_observation_poll_ms = 25
            $record.explorer_restart_performed_by_script = $false
            $record.display_settings_changed_by_script = $false
            if ($null -ne $pendingAt) { throw 'Observation ended before pending taskbar recovery completed' }
            if (-not [TaskbarSmokeNative]::IsWindowVisible($view)) { throw 'Taskbar view is not visible after observation' }
        }
        Open-OwnedDesktop $appProcess $controller
        $record.controller_open_command_opens_desktop = $true
        [TaskbarSmokeNative]::SendOwn($controller, $appProcess.Id, 16, [UIntPtr]::Zero, [IntPtr]::Zero)
        $screenshot = [IO.Path]::ChangeExtension([IO.Path]::GetFullPath($Report), '.png')
        Save-TaskbarScreenshot $root $screenshot
        $record.visible_dark_text_pixels = Measure-TextContrast $screenshot $viewGeometry (Get-Geometry $root)
        $position = [IntPtr](($viewGeometry.top -shl 16) -bor $viewGeometry.left)
        [TaskbarSmokeNative]::PostOwn($view, $appProcess.Id, 123, [UIntPtr]::Zero, $position)
        $menuDeadline = [DateTime]::UtcNow.AddSeconds(3)
        $menu = [IntPtr]::Zero
        while ([DateTime]::UtcNow -lt $menuDeadline) {
            $menu = [TaskbarSmokeNative]::FindOwned($appProcess.Id, '#32768', [IntPtr]::Zero)
            if ($menu -ne [IntPtr]::Zero) { break }
            Start-Sleep -Milliseconds 50
        }
        if ($menu -eq [IntPtr]::Zero) { throw 'Taskbar native context menu did not open' }
        $record.backend=$hostState.backend;$record.reservation_surface_role=$hostState.surface_role
        $record.view = $viewGeometry; $record.reservation_surface_during=$during;$record.task_buttons_during = $(if($hostState.backend -eq 'classic'){$during}else{$null}); $record.samples = $samples
        $record.native_context_menu_shown = $true
        $record.physical_mouse_click_tested = $false; $record.screenshot = $screenshot
    }
    [TaskbarSmokeNative]::SendOwn($controller, $appProcess.Id, 273, [UIntPtr]40002, [IntPtr]::Zero)
    if (-not $appProcess.WaitForExit(5000) -or $appProcess.ExitCode -ne 0) { throw 'Menu Exit did not terminate successfully' }
    if ($view -ne [IntPtr]::Zero -and [TaskbarSmokeNative]::IsWindow($view)) { throw 'Taskbar child remains after exit' }
    $after = Get-Geometry $surface
    $closedHost = Get-SmokeTaskbarHost $root
    if ($closedHost.key -ne $hostState.key -or $closedHost.surface -ne $surface -or $closedHost.backend -ne $hostState.backend) { throw 'Taskbar generation/surface changed across application exit' }
    Assert-SameRect $before $after 'exit_reservation_surface'
    $record.reservation_surface_after_exit=$after;$record.task_buttons_after_exit = $(if($hostState.backend -eq 'classic'){$after}else{$null}); $record.exit_code = $appProcess.ExitCode; $record.child_removed = $true
    $record.reservation_closure = if ($ExpectOccupied) { 'occupied_surface_unchanged' } elseif ($hostState.backend -eq 'native11') { 'native_bridge_full_root_restored' } else { 'classic_task_buttons_restored' }
    if ($hostState.backend -eq 'native11' -and -not $ExpectOccupied) { Assert-SameRect (Get-Geometry $root) $after 'native_full_root_after_exit' }
    $logPath = Get-DiagnosticLogPath $details
    $logRecords = @(Get-Content -LiteralPath $logPath -Encoding UTF8)
    $attachResult = if ($ExpectOccupied) { 'failed' } else { 'ok' }
    if (-not ($logRecords | Where-Object { $_ -match "module=taskbar operation=attach .*result=$attachResult" })) { throw 'Taskbar attachment result was not logged' }
    if (-not $ExpectOccupied -and -not ($logRecords | Where-Object { $_ -match 'module=taskbar operation=detach .*Restored' })) { throw 'Taskbar restoration was not logged' }
    if (-not ($logRecords | Where-Object { $_ -match 'operation=normal_exit' })) { throw 'Normal exit was not logged' }
    $record.log_path = $logPath; $record.log_records = $logRecords
    $record.runtime_checks_result = 'passed'
    $record.result = if ($ExerciseOccupancy -and $record.notification_width_evidence.state -ne 'exercised') { 'partial' } else { 'passed' }
    $record | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $Report -Encoding UTF8
    Write-Output "Taskbar smoke runtime checks passed; result=$($record.result), notification_width=$($record.notification_width_evidence.state): $Report"
} catch {
    if ($null -ne $record) {
        $record.result = 'failed'
        $record.failure = $_.Exception.Message
        if ($_.Exception.Data.Contains('geometry_expected_json')) {
            $record.geometry_failure = [ordered]@{context=$_.Exception.Data['geometry_context'];coordinate=$_.Exception.Data['geometry_coordinate'];expected=($_.Exception.Data['geometry_expected_json'] | ConvertFrom-Json);actual=($_.Exception.Data['geometry_actual_json'] | ConvertFrom-Json)}
        }
        $record.startup_observations = $startupTrace.ToArray()
        if ($null -ne $events) {
            $record.recovery_observations = $events.ToArray()
            $record.notification_width_evidence = Get-NotificationWidthEvidence @($events | Where-Object event -eq 'visible_layout')
        }
        $record | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $Report -Encoding UTF8
    }
    throw
} finally {
    if ($null -ne $occupancy) { $occupancy.Dispose() }
    if ($null -ne $appProcess) {
        if (-not $appProcess.HasExited) {
            $controller = [TaskbarSmokeNative]::FindOwned($appProcess.Id, 'TrafficMonitorRs.Desktop.v1', [IntPtr]::Zero)
            if ($controller -ne [IntPtr]::Zero) {
                [TaskbarSmokeNative]::PostOwn($controller, $appProcess.Id, 273, [UIntPtr]40002, [IntPtr]::Zero)
                $null = $appProcess.WaitForExit(5000)
            }
            if (-not $appProcess.HasExited) { Write-Warning "Test-owned process $($appProcess.Id) did not close; inspect before termination" }
        }
        $appProcess.Dispose()
    }
    if ($null -ne $detailsProcess) { $detailsProcess.Dispose() }
    $null = [TaskbarSmokeNative]::SetThreadDpiAwarenessContext($oldDpi)
    ConvertTo-Json -InputObject @($startupTrace.ToArray()) -Depth 5 | Set-Content -LiteralPath "$Report.startup.json" -Encoding UTF8
}

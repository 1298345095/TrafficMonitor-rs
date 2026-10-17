param(
    [string]$OutputRoot = ('E:/RIIR/TrafficMonitor-rs-notes/taskbar-startup-private-' + [DateTime]::UtcNow.ToString('yyyyMMdd-HHmmss-fff')),
    [switch]$PrivateChild,
    [ValidateSet('delayed','wrong-owner','hung')][string]$Case = 'delayed',
    [int]$FixtureProcessId,
    [long]$ControllerHandle
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$observerPath = Join-Path $PSScriptRoot '../scripts/smoke-taskbar.ps1'
if ($PrivateChild) {
    $tokens=$null; $errors=$null
    $ast=[Management.Automation.Language.Parser]::ParseFile($observerPath,[ref]$tokens,[ref]$errors)
    if ($errors.Count) { throw 'Observer parse failed' }
    $native=@($ast.FindAll({param($n) $n -is [Management.Automation.Language.StringConstantExpressionAst] -and $n.StringConstantType -eq 'SingleQuotedHereString' -and $n.Value.Contains('public static class TaskbarSmokeNative')},$true))
    Add-Type -TypeDefinition $native[0].Value
    $function=@($ast.FindAll({param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Wait-OwnedDiagnosticText'},$true))
    if ($function.Count -ne 1) { throw 'Missing actual observer readiness seam' }
    . ([scriptblock]::Create($function[0].Extent.Text))
    $fixtureProcess=Get-Process -Id $FixtureProcessId
    [void]$fixtureProcess.Handle
    $expectedProcess=if ($Case -eq 'wrong-owner') { Get-Process -Id $PID } else { $fixtureProcess }
    $trace=[Collections.Generic.List[object]]::new()
    'ready' | Set-Content -LiteralPath (Join-Path $OutputRoot 'observer-ready') -Encoding UTF8
    if ($Case -eq 'hung') {
        $until=[DateTime]::UtcNow.AddSeconds(1)
        while (-not (Test-Path -LiteralPath (Join-Path $OutputRoot 'ui-hung'))) {
            if ([DateTime]::UtcNow -ge $until) { throw 'Private UI did not enter bounded stall' }
            Start-Sleep -Milliseconds 5
        }
    }
    $watch=[Diagnostics.Stopwatch]::StartNew()
    $result=[ordered]@{case=$Case;private_desktop=$true;input_desktop_switched=$false;outcome='failed';error=$null;text=$null;elapsed_ms=0;trace=@()}
    try {
        $budget=if ($Case -eq 'hung') { 400 } else { 1600 }
        $result.text=Wait-OwnedDiagnosticText $expectedProcess ([IntPtr]$ControllerHandle) ([DateTime]::UtcNow.AddMilliseconds($budget)) $trace
        $result.outcome='ready'
    } catch { $result.error=$_.Exception.Message }
    finally {
        $result.elapsed_ms=$watch.ElapsedMilliseconds; $result.trace=$trace.ToArray()
        $result | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $OutputRoot 'result.json') -Encoding UTF8
        $fixtureProcess.Dispose(); if ($Case -eq 'wrong-owner') { $expectedProcess.Dispose() }
    }
    exit 0
}
if (Test-Path -LiteralPath $OutputRoot) { throw 'Use a fresh test root' }
New-Item -ItemType Directory -Path $OutputRoot | Out-Null
Add-Type -TypeDefinition @'
using System;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
public sealed class StartupPrivateFixture : IDisposable {
    delegate IntPtr WndProc(IntPtr w,uint m,UIntPtr wp,IntPtr lp);
    [StructLayout(LayoutKind.Sequential,CharSet=CharSet.Unicode)] struct Class {public uint Size,Style;public WndProc Procedure;public int Extra,WindowExtra;public IntPtr Instance,Icon,Cursor,Background;public string Menu,Name;public IntPtr SmallIcon;}
    [StructLayout(LayoutKind.Sequential)] struct Point {public int X,Y;}
    [StructLayout(LayoutKind.Sequential)] struct Message {public IntPtr Window;public uint Id;public UIntPtr WP;public IntPtr LP;public uint Time;public Point Position;public uint Private;}
    [StructLayout(LayoutKind.Sequential,CharSet=CharSet.Unicode)] struct Startup {public int Size;public string Reserved,Desktop,Title;public int X,Y,Width,Height,XChars,YChars,Fill,Flags;public short Show,ReservedSize;public IntPtr ReservedPtr,Input,Output,Error;}
    [StructLayout(LayoutKind.Sequential)] struct ProcessInfo {public IntPtr Process,Thread;public uint Pid,Tid;}
    [DllImport("user32.dll",CharSet=CharSet.Unicode,SetLastError=true)] static extern IntPtr CreateDesktop(string n,IntPtr d,IntPtr mode,uint flags,uint access,IntPtr security);
    [DllImport("user32.dll",SetLastError=true)] static extern bool SetThreadDesktop(IntPtr desktop);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern ushort RegisterClassEx(ref Class cls);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern bool UnregisterClass(string cls,IntPtr instance);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr CreateWindowEx(uint ex,string cls,string title,uint style,int x,int y,int width,int height,IntPtr parent,IntPtr menu,IntPtr instance,IntPtr parameter);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr DefWindowProc(IntPtr w,uint m,UIntPtr wp,IntPtr lp);
    [DllImport("user32.dll")] static extern bool PeekMessage(out Message m,IntPtr w,uint min,uint max,uint remove);
    [DllImport("user32.dll")] static extern bool TranslateMessage(ref Message m);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr DispatchMessage(ref Message m);
    [DllImport("user32.dll")] static extern bool DestroyWindow(IntPtr w);
    [DllImport("user32.dll")] static extern bool CloseDesktop(IntPtr d);
    [DllImport("kernel32.dll",CharSet=CharSet.Unicode)] static extern IntPtr GetModuleHandle(string n);
    [DllImport("kernel32.dll",CharSet=CharSet.Unicode,SetLastError=true)] static extern bool CreateProcess(string app,StringBuilder command,IntPtr pa,IntPtr ta,bool inherit,uint flags,IntPtr env,string directory,ref Startup startup,out ProcessInfo process);
    [DllImport("kernel32.dll")] static extern uint WaitForSingleObject(IntPtr h,uint timeout);
    [DllImport("kernel32.dll")] static extern bool GetExitCodeProcess(IntPtr h,out uint code);
    [DllImport("kernel32.dll")] static extern bool TerminateProcess(IntPtr h,uint code);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
    public readonly string DesktopName="TrafficMonitor.StartupPrivate."+Guid.NewGuid().ToString("N");
    public IntPtr Parent; public Exception Error;
    readonly string root,kind; readonly IntPtr desktop; readonly Thread thread; readonly ManualResetEvent ready=new ManualResetEvent(false); volatile bool stop; readonly WndProc procedure=DefWindowProc;
    public StartupPrivateFixture(string path,string testCase) {root=path;kind=testCase;desktop=CreateDesktop(DesktopName,IntPtr.Zero,IntPtr.Zero,0,0x1ff,IntPtr.Zero);if(desktop==IntPtr.Zero)throw new Exception("CreateDesktop failed");thread=new Thread(Run);thread.IsBackground=true;thread.Start();if(!ready.WaitOne(2000)||Error!=null)throw new Exception("Private parent creation failed",Error);}
    void Pump(){Message m;while(PeekMessage(out m,IntPtr.Zero,0,0,1)){TranslateMessage(ref m);DispatchMessage(ref m);}}
    void Run(){var instance=GetModuleHandle(null);bool registered=false;try{
        if(!SetThreadDesktop(desktop))throw new Exception("Private UI desktop failed");
        var cls=new Class{Size=(uint)Marshal.SizeOf<Class>(),Procedure=procedure,Instance=instance,Name="TrafficMonitorRs.Desktop.v1"};if(RegisterClassEx(ref cls)==0)throw new Exception("RegisterClass failed");registered=true;
        Parent=CreateWindowEx(0,cls.Name,"private startup fixture",0x00cf0000,0,0,640,480,IntPtr.Zero,IntPtr.Zero,instance,IntPtr.Zero);if(Parent==IntPtr.Zero)throw new Exception("Parent creation failed");ready.Set();
        if(kind=="delayed"){while(!stop&&!File.Exists(Path.Combine(root,"observer-ready"))){Pump();Thread.Sleep(2);}Thread.Sleep(700);}
        var child=CreateWindowEx(0,"STATIC","本次日志：E:/private/owned.log",0x50000000,20,230,620,150,Parent,(IntPtr)1002,instance,IntPtr.Zero);if(child==IntPtr.Zero)throw new Exception("Child creation failed");
        if(kind=="hung"){while(!stop&&!File.Exists(Path.Combine(root,"observer-ready"))){Pump();Thread.Sleep(2);}File.WriteAllText(Path.Combine(root,"ui-hung"),"bounded2000ms");Thread.Sleep(2000);}
        while(!stop){Pump();Thread.Sleep(1);}
    }catch(Exception ex){Error=ex;ready.Set();}finally{if(Parent!=IntPtr.Zero)DestroyWindow(Parent);if(registered)UnregisterClass("TrafficMonitorRs.Desktop.v1",instance);}}
    public uint RunChild(string exe,string command){var startup=new Startup{Size=Marshal.SizeOf<Startup>(),Desktop=DesktopName};ProcessInfo info;if(!CreateProcess(exe,new StringBuilder(command),IntPtr.Zero,IntPtr.Zero,false,0x08000000,IntPtr.Zero,null,ref startup,out info))throw new Exception("CreateProcess private child failed "+Marshal.GetLastWin32Error());try{if(WaitForSingleObject(info.Process,8000)!=0){TerminateProcess(info.Process,99);throw new Exception("Private child exceeded eight seconds");}uint code;GetExitCodeProcess(info.Process,out code);return code;}finally{CloseHandle(info.Thread);CloseHandle(info.Process);}}
    public void Dispose(){stop=true;if(!thread.Join(2500))throw new Exception("Private UI cleanup exceeded bound");CloseDesktop(desktop);ready.Dispose();}
}
'@
$results=@()
foreach ($testCase in @('delayed','wrong-owner','hung')) {
    $caseRoot=Join-Path $OutputRoot $testCase
    New-Item -ItemType Directory -Path $caseRoot | Out-Null
    $fixture=[StartupPrivateFixture]::new($caseRoot,$testCase)
    try {
        $exe=(Get-Command pwsh).Source
        $command='"'+$exe+'" -NoProfile -File "'+$PSCommandPath+'" -PrivateChild -Case '+$testCase+' -OutputRoot "'+$caseRoot+'" -FixtureProcessId '+$PID+' -ControllerHandle '+$fixture.Parent.ToInt64()
        $exit=$fixture.RunChild($exe,$command)
        if ($exit -ne 0 -or $fixture.Error) { throw "Private child failed: $testCase exit=$exit error=$($fixture.Error)" }
        $result=Get-Content -LiteralPath (Join-Path $caseRoot 'result.json') -Raw -Encoding UTF8 | ConvertFrom-Json
        if ($testCase -eq 'delayed' -and ($result.outcome -ne 'ready' -or $result.text -ne '本次日志：E:/private/owned.log' -or $result.elapsed_ms -lt 500 -or @($result.trace | Where-Object phase -eq 'diagnostic_child_pending').Count -ne 1)) { throw 'Delayed real child readiness did not wait and read correctly' }
        if ($testCase -eq 'wrong-owner' -and ($result.outcome -ne 'failed' -or $result.error -notlike '*original process*')) { throw 'Wrong-owner controller did not hard fail' }
        if ($testCase -eq 'hung' -and ($result.outcome -ne 'failed' -or $result.error -notlike '*WM_GETTEXT failed*' -or $result.elapsed_ms -gt 900 -or @($result.trace | Where-Object phase -eq 'diagnostic_read_failed').Count -ne 1)) { throw 'Valid hung target did not hard fail within remaining budget' }
        $results += $result
    } finally { $fixture.Dispose() }
}
$results | ConvertTo-Json -Depth 7 | Set-Content -LiteralPath (Join-Path $OutputRoot 'summary.json') -Encoding UTF8
Write-Output "PASS: delayed owned child, wrong-owner rejection and bounded valid-target timeout; $OutputRoot"

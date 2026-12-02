param(
    [string]$OutputRoot = ('E:/RIIR/TrafficMonitor-rs-notes/taskbar-startup-private-' + [DateTime]::UtcNow.ToString('yyyyMMdd-HHmmss-fff')),
    [switch]$PrivateChild,
    [ValidateSet('delayed','matching','pending','unavailable','raced','mismatch','wrong-owner','hung','exited','content-relayout','content-pending','layout-delayed')][string]$Case = 'delayed',
    [int]$FixtureProcessId,
    [long]$ControllerHandle,
    [int]$BeforeRight
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$observerPath = Join-Path $PSScriptRoot '../../../scripts/smoke-taskbar.ps1'
$tokens=$null; $errors=$null
$sourceAst=[Management.Automation.Language.Parser]::ParseFile($observerPath,[ref]$tokens,[ref]$errors)
foreach($name in @('Wait-OwnedDiagnosticText','Get-MemoryBracketState','Read-OwnedMemoryBracket','Read-OwnedMemoryText','Wait-OwnedNumericSamples','Get-DiagnosticLogPath','Assert-IndependentDataRoot','Assert-TaskbarReservation','Get-StableInitialGeometry','Get-Geometry','Open-OwnedDesktop')) {
    $definition=@($sourceAst.FindAll({param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq $name},$true))
    if($definition.Count -ne 1){throw "Missing actual observer function: $name"}
    . ([scriptblock]::Create($definition[0].Extent.Text))
}
if ($PrivateChild) {
    $tokens=$null; $errors=$null
    $ast=[Management.Automation.Language.Parser]::ParseFile($observerPath,[ref]$tokens,[ref]$errors)
    if ($errors.Count) { throw 'Observer parse failed' }
    $native=@($ast.FindAll({param($n) $n -is [Management.Automation.Language.StringConstantExpressionAst] -and $n.StringConstantType -eq 'SingleQuotedHereString' -and $n.Value.Contains('public static class TaskbarSmokeNative')},$true))
    Add-Type -TypeDefinition $native[0].Value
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
    $result=[ordered]@{case=$Case;private_desktop=$true;input_desktop_switched=$false;outcome='failed';error=$null;text=$null;elapsed_ms=0;trace=@();samples=@();geometry=@()}
    try {
        $budget=if ($Case -eq 'hung') { 400 } elseif ($Case -in @('pending','unavailable','raced','content-pending')) { 550 } else { 6000 }
        $deadline=[DateTime]::UtcNow.AddMilliseconds($budget)
        $result.text=Wait-OwnedDiagnosticText $expectedProcess ([IntPtr]$ControllerHandle) $deadline $trace
        Assert-IndependentDataRoot $result.text 'E:\private'
        $view=[TaskbarSmokeNative]::FindOwned($FixtureProcessId,'TrafficMonitorRs.Taskbar.v1',[IntPtr]$ControllerHandle)
        $buttons=[TaskbarSmokeNative]::GetDlgItem([IntPtr]$ControllerHandle,1005)
        $geometry=[Collections.Generic.List[object]]::new()
        $expiredRejected=$false
        try { [void](Get-StableInitialGeometry ([IntPtr]$ControllerHandle) $buttons $view $geometry ([DateTime]::UtcNow.AddMilliseconds(-1))) } catch { $expiredRejected=$_.Exception.Message -like '*original startup deadline*' }
        if (-not $expiredRejected) { throw 'Expired startup geometry budget was accepted' }
        $stable=Get-StableInitialGeometry ([IntPtr]$ControllerHandle) $buttons $view $geometry $deadline
        Assert-TaskbarReservation $stable.parent $stable.buttons $stable.view @{right=$BeforeRight}
        $result.geometry=$geometry.ToArray()
        if($Case -eq 'exited') {
            $ended=Start-Process -FilePath 'pwsh' -ArgumentList @('-NoProfile','-Command','exit 0') -PassThru -WindowStyle Hidden
            $ended.WaitForExit(); $expectedProcess=$ended
        }
        $result.samples=Wait-OwnedNumericSamples $expectedProcess ([IntPtr]$ControllerHandle) $view ([IntPtr]$ControllerHandle) $deadline $trace
        Open-OwnedDesktop $expectedProcess ([IntPtr]$ControllerHandle)
        $result.open_command_opens_desktop=$true
        $result.outcome='ready'
    } catch { $result.error=$_.Exception.Message }
    finally {
        $result.elapsed_ms=$watch.ElapsedMilliseconds; $result.trace=$trace.ToArray()
        $result | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $OutputRoot 'result.json') -Encoding UTF8
        $fixtureProcess.Dispose(); if ($Case -in @('wrong-owner','exited')) { $expectedProcess.Dispose() }
    }
    exit 0
}
if (Test-Path -LiteralPath $OutputRoot) { throw 'Use a fresh test root' }
New-Item -ItemType Directory -Path $OutputRoot | Out-Null
$pure=@()
foreach($pureCase in @(
    @{name='actual_initial';d1='内存：采样中…';v1='内存 不可用';v2='内存 不可用';d2='内存：采样中…';expected='await_numeric'},
    @{name='matching';d1='内存：(50%)';v1='内存 50%';v2='内存 50%';d2='内存：(50%)';expected='matched_numeric'},
    @{name='desktop_race';d1='内存：(50%)';v1='内存 51%';v2='内存 51%';d2='内存：(51%)';expected='read_race'},
    @{name='view_race';d1='内存：(50%)';v1='内存 50%';v2='内存 51%';d2='内存：(50%)';expected='read_race'})) {
    $phase=Get-MemoryBracketState @{desktop_before=$pureCase.d1;view_before=$pureCase.v1;view_after=$pureCase.v2;desktop_after=$pureCase.d2}
    if($phase -ne $pureCase.expected){throw "Pure bracket classification failed: $($pureCase.name)"}
    $pure += [ordered]@{case=$pureCase.name;phase=$phase}
}
$mismatchRejected=$false
try{[void](Get-MemoryBracketState @{desktop_before='内存：(50%)';view_before='内存 49%';view_after='内存 49%';desktop_after='内存：(50%)'})}catch{$mismatchRejected=$_.Exception.Message -like '*Stable numeric memory mismatch*'}
if(-not $mismatchRejected){throw 'Stable numeric mismatch was accepted'}
Assert-IndependentDataRoot '本次日志：E:/private/store/logs/owned.log' 'E:\private\store'
foreach($bad in @('本次日志：E:/private/store-other/logs/other.log','missing',"本次日志：E:/private/store/a`n本次日志：E:/private/store/b")) {
    $rejected=$false;try{Assert-IndependentDataRoot $bad 'E:\private\store'}catch{$rejected=$true};if(-not $rejected){throw 'Invalid independent root was accepted'}
}
$hostBounds=@{left=72;top=1540;right=2193;bottom=1600};$buttonsBounds=@{right=1904};$viewBounds=@{left=1904;top=1540;right=2193;bottom=1600};$original=@{right=2193}
Assert-TaskbarReservation $hostBounds $buttonsBounds $viewBounds $original
foreach($kind in @('clipped','gap','edge')){
    $candidateView=$viewBounds.Clone();$candidateButtons=$buttonsBounds.Clone();$candidateOriginal=$original.Clone()
    if($kind -eq 'clipped'){$candidateView.right=2194};if($kind -eq 'gap'){$candidateButtons.right=1903};if($kind -eq 'edge'){$candidateOriginal.right=2194}
    $rejected=$false;try{Assert-TaskbarReservation $hostBounds $candidateButtons $candidateView $candidateOriginal}catch{$rejected=$true};if(-not $rejected){throw "Invalid reservation accepted: $kind"}
}
$pure|ConvertTo-Json|Set-Content -LiteralPath (Join-Path $OutputRoot 'pure.json') -Encoding UTF8
Add-Type -TypeDefinition @'
using System;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
using System.Diagnostics;
public sealed class StartupPrivateFixture : IDisposable {
    delegate IntPtr WndProc(IntPtr w,uint m,UIntPtr wp,IntPtr lp);
    [StructLayout(LayoutKind.Sequential,CharSet=CharSet.Unicode)] struct Class {public uint Size,Style;public WndProc Procedure;public int Extra,WindowExtra;public IntPtr Instance,Icon,Cursor,Background;public string Menu,Name;public IntPtr SmallIcon;}
    [StructLayout(LayoutKind.Sequential)] struct Point {public int X,Y;}
    [StructLayout(LayoutKind.Sequential)] struct Rect {public int Left,Top,Right,Bottom;}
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
    [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr w,int command);
    [DllImport("user32.dll")] static extern bool CloseDesktop(IntPtr d);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr w,out Rect r);
    [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr w,IntPtr after,int x,int y,int width,int height,uint flags);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern bool SetWindowText(IntPtr w,string text);
    [DllImport("kernel32.dll",CharSet=CharSet.Unicode)] static extern IntPtr GetModuleHandle(string n);
    [DllImport("kernel32.dll",CharSet=CharSet.Unicode,SetLastError=true)] static extern bool CreateProcess(string app,StringBuilder command,IntPtr pa,IntPtr ta,bool inherit,uint flags,IntPtr env,string directory,ref Startup startup,out ProcessInfo process);
    [DllImport("kernel32.dll")] static extern uint WaitForSingleObject(IntPtr h,uint timeout);
    [DllImport("kernel32.dll")] static extern bool GetExitCodeProcess(IntPtr h,out uint code);
    [DllImport("kernel32.dll")] static extern bool TerminateProcess(IntPtr h,uint code);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
    public readonly string DesktopName="TrafficMonitor.StartupPrivate."+Guid.NewGuid().ToString("N");
    public IntPtr Parent; public int BeforeRight; public Exception Error;
    readonly string root,kind; readonly IntPtr desktop; readonly Thread thread; readonly ManualResetEvent ready=new ManualResetEvent(false); volatile bool stop; readonly WndProc procedure,viewProcedure; IntPtr connection; int viewReads;
    public StartupPrivateFixture(string path,string testCase) {root=path;kind=testCase;procedure=ControllerProcedure;viewProcedure=ViewProcedure;desktop=CreateDesktop(DesktopName,IntPtr.Zero,IntPtr.Zero,0,0x1ff,IntPtr.Zero);if(desktop==IntPtr.Zero)throw new Exception("CreateDesktop failed");thread=new Thread(Run);thread.IsBackground=true;thread.Start();if(!ready.WaitOne(2000)||Error!=null)throw new Exception("Private parent creation failed",Error);}
    IntPtr ControllerProcedure(IntPtr window,uint message,UIntPtr command,IntPtr parameter){
        if(message==16){ShowWindow(window,0);return IntPtr.Zero;}
        if(message==273&&command.ToUInt64()==40001){ShowWindow(window,4);return IntPtr.Zero;}
        return DefWindowProc(window,message,command,parameter);
    }
    IntPtr ViewProcedure(IntPtr window,uint message,UIntPtr capacity,IntPtr buffer){
        if(message==515){ShowWindow(connection,4);return IntPtr.Zero;}
        if(kind=="raced"&&message==13){var limit=(int)Math.Min(capacity.ToUInt64(),4096);if(limit<=0||buffer==IntPtr.Zero)return IntPtr.Zero;var value=(++viewReads%2==0?"内存 51%":"内存 50%");var count=Math.Min(value.Length,limit-1);Marshal.Copy(value.ToCharArray(),0,buffer,count);Marshal.WriteInt16(buffer,count*2,0);return (IntPtr)count;}
        return DefWindowProc(window,message,capacity,buffer);
    }
    void Pump(){Message m;while(PeekMessage(out m,IntPtr.Zero,0,0,1)){TranslateMessage(ref m);DispatchMessage(ref m);}}
    void Run(){var instance=GetModuleHandle(null);bool registered=false;try{
        if(!SetThreadDesktop(desktop))throw new Exception("Private UI desktop failed");
        var cls=new Class{Size=(uint)Marshal.SizeOf<Class>(),Procedure=procedure,Instance=instance,Name="TrafficMonitorRs.Desktop.v1"};if(RegisterClassEx(ref cls)==0)throw new Exception("RegisterClass failed");registered=true;
        var viewClass=new Class{Size=(uint)Marshal.SizeOf<Class>(),Procedure=viewProcedure,Instance=instance,Name="TrafficMonitorRs.Taskbar.v1"};if(RegisterClassEx(ref viewClass)==0)throw new Exception("View class registration failed");
        Parent=CreateWindowEx(0,cls.Name,"private startup fixture",0x00cf0000,0,0,640,480,IntPtr.Zero,IntPtr.Zero,instance,IntPtr.Zero);if(Parent==IntPtr.Zero)throw new Exception("Parent creation failed");
        connection=CreateWindowEx(0,"STATIC","private connection shortcut target",0x80000000,0,0,200,100,IntPtr.Zero,IntPtr.Zero,instance,IntPtr.Zero);if(connection==IntPtr.Zero)throw new Exception("Private connection fixture failed");
        var initial=(kind=="delayed"||kind=="pending");
        var memory=CreateWindowEx(0,"STATIC",initial?"内存：采样中…":kind=="unavailable"?"内存：不可用":"内存：(50%)",0x50000000,20,20,300,30,Parent,(IntPtr)1001,instance,IntPtr.Zero);
        var buttons=CreateWindowEx(0,"STATIC","private buttons",0x50000000,20,400,400,30,Parent,(IntPtr)1005,instance,IntPtr.Zero);Rect before;GetWindowRect(buttons,out before);BeforeRight=before.Right;SetWindowPos(buttons,IntPtr.Zero,0,0,300,30,0x16);
        var viewText=kind=="content-relayout"?"Memory 50% CPU Sampling Upload Sampling":kind=="content-pending"?"内存 50% CPU 采样中 上传 采样中":initial||kind=="unavailable"?"内存 不可用":kind=="mismatch"?"内存 49%":"内存 50%";
        var view=CreateWindowEx(0,viewClass.Name,viewText,0x50000000,320,400,100,30,Parent,(IntPtr)1004,instance,IntPtr.Zero);
        ready.Set();
        if(kind=="delayed"){while(!stop&&!File.Exists(Path.Combine(root,"observer-ready"))){Pump();Thread.Sleep(2);}Thread.Sleep(700);}
        var child=CreateWindowEx(0,"STATIC","本次日志：E:/private/owned.log",0x50000000,20,230,620,150,Parent,(IntPtr)1002,instance,IntPtr.Zero);if(child==IntPtr.Zero)throw new Exception("Child creation failed");
        if(kind=="hung"){while(!stop&&!File.Exists(Path.Combine(root,"observer-ready"))){Pump();Thread.Sleep(2);}File.WriteAllText(Path.Combine(root,"ui-hung"),"bounded2000ms");Thread.Sleep(2000);}
        if(kind=="content-relayout"||kind=="layout-delayed"){while(!stop&&!File.Exists(Path.Combine(root,"observer-ready"))){Pump();Thread.Sleep(2);}}
        var memoryDelay=Stopwatch.StartNew();bool updated=false;
        while(!stop){
            if(kind=="delayed"&&!updated&&memoryDelay.ElapsedMilliseconds>=350){SetWindowText(memory,"内存：(50%)");SetWindowText(view,"内存 50%");updated=true;}
            if(kind=="content-relayout"&&!updated&&memoryDelay.ElapsedMilliseconds>=3000){SetWindowText(view,"Memory 50% CPU 10.0% Upload 1.0 KiB/s");SetWindowPos(view,IntPtr.Zero,0,0,99,30,0x16);updated=true;}
            if(kind=="layout-delayed"&&!updated&&memoryDelay.ElapsedMilliseconds>=1500){SetWindowPos(view,IntPtr.Zero,0,0,99,30,0x16);updated=true;}
            Pump();Thread.Sleep(1);
        }
    }catch(Exception ex){Error=ex;ready.Set();}finally{if(connection!=IntPtr.Zero)DestroyWindow(connection);if(Parent!=IntPtr.Zero)DestroyWindow(Parent);if(registered){UnregisterClass("TrafficMonitorRs.Taskbar.v1",instance);UnregisterClass("TrafficMonitorRs.Desktop.v1",instance);}}}
    public uint RunChild(string exe,string command){var startup=new Startup{Size=Marshal.SizeOf<Startup>(),Desktop=DesktopName};ProcessInfo info;if(!CreateProcess(exe,new StringBuilder(command),IntPtr.Zero,IntPtr.Zero,false,0x08000000,IntPtr.Zero,null,ref startup,out info))throw new Exception("CreateProcess private child failed "+Marshal.GetLastWin32Error());try{if(WaitForSingleObject(info.Process,8000)!=0){TerminateProcess(info.Process,99);throw new Exception("Private child exceeded eight seconds");}uint code;GetExitCodeProcess(info.Process,out code);return code;}finally{CloseHandle(info.Thread);CloseHandle(info.Process);}}
    public void Dispose(){stop=true;if(!thread.Join(2500))throw new Exception("Private UI cleanup exceeded bound");CloseDesktop(desktop);ready.Dispose();}
}
'@
$results=@()
foreach ($testCase in @('content-relayout','content-pending','layout-delayed','delayed','matching','pending','unavailable','raced','mismatch','wrong-owner','hung','exited')) {
    $caseRoot=Join-Path $OutputRoot $testCase
    New-Item -ItemType Directory -Path $caseRoot | Out-Null
    $fixture=[StartupPrivateFixture]::new($caseRoot,$testCase)
    try {
        $exe=(Get-Command pwsh).Source
        $command='"'+$exe+'" -NoProfile -File "'+$PSCommandPath+'" -PrivateChild -Case '+$testCase+' -OutputRoot "'+$caseRoot+'" -FixtureProcessId '+$PID+' -ControllerHandle '+$fixture.Parent.ToInt64()+' -BeforeRight '+$fixture.BeforeRight
        $exit=$fixture.RunChild($exe,$command)
        if ($exit -ne 0 -or $fixture.Error) { throw "Private child failed: $testCase exit=$exit error=$($fixture.Error)" }
        $result=Get-Content -LiteralPath (Join-Path $caseRoot 'result.json') -Raw -Encoding UTF8 | ConvertFrom-Json
        if ($testCase -in @('delayed','matching') -and ($result.outcome -ne 'ready' -or $result.samples.Count -ne 3 -or $result.elapsed_ms -lt 2100 -or -not $result.open_command_opens_desktop)) { throw "Three spaced exact numeric samples and public controller Open failed: $testCase" }
        if ($testCase -in @('delayed','matching')) { for($sampleIndex=1;$sampleIndex -lt 3;$sampleIndex++){if((([DateTime]$result.samples[$sampleIndex].at)-([DateTime]$result.samples[$sampleIndex-1].at)).TotalMilliseconds -lt 1100){throw 'Original numeric sample spacing was shortened'}} }
        if ($testCase -eq 'content-relayout' -and ($result.outcome -ne 'ready' -or $result.elapsed_ms -lt 5100 -or @($result.trace | Where-Object phase -eq 'await_taskbar_content').Count -lt 1 -or $result.samples[-1].view_geometry.right-$result.samples[-1].view_geometry.left -ne 99)) { throw 'Numeric memory was accepted before CPU/network sampling and the controlled1px relayout completed' }
        if ($testCase -eq 'content-pending' -and ($result.outcome -ne 'failed' -or $result.elapsed_ms -gt 1100 -or @($result.trace | Where-Object phase -eq 'await_taskbar_content').Count -lt 1 -or $result.samples.Count -ne 0)) { throw 'Memory-ready but other content still sampling bypassed the original startup budget' }
        if ($testCase -eq 'layout-delayed' -and ($result.outcome -ne 'ready' -or $result.elapsed_ms -lt 4300 -or @($result.trace | Where-Object phase -eq 'startup_layout_changed').Count -lt 1 -or $result.samples.Count -ne 3)) { throw 'Changed numeric view geometry did not restart the three-sample readiness window' }
        if ($testCase -eq 'delayed' -and (@($result.trace | Where-Object phase -eq 'diagnostic_child_pending').Count -ne 1 -or @($result.trace | Where-Object phase -eq 'await_numeric').Count -lt 1)) { throw 'Actual delayed diagnostic/numeric states were not observed' }
        if ($testCase -in @('pending','unavailable') -and ($result.outcome -ne 'failed' -or $result.elapsed_ms -gt 1100 -or @($result.trace | Where-Object phase -eq 'await_numeric').Count -lt 1)) { throw "Persistent nonnumeric state did not fail within budget: $testCase" }
        if ($testCase -eq 'raced' -and ($result.outcome -ne 'failed' -or $result.elapsed_ms -gt 1100 -or @($result.trace | Where-Object phase -eq 'read_race').Count -lt 1 -or $result.samples.Count -ne 0)) { throw 'Persistent actual native bracket races did not fail within budget' }
        if ($testCase -eq 'mismatch' -and ($result.outcome -ne 'failed' -or $result.error -notlike '*Stable numeric memory mismatch*')) { throw 'Stable numeric mismatch did not hard fail' }
        if ($testCase -eq 'exited' -and ($result.outcome -ne 'failed' -or $result.error -notlike '*Desktop exited*')) { throw 'Exited original process did not hard fail' }
        if ($testCase -eq 'wrong-owner' -and ($result.outcome -ne 'failed' -or $result.error -notlike '*original process*')) { throw 'Wrong-owner controller did not hard fail' }
        if ($testCase -eq 'hung' -and ($result.outcome -ne 'failed' -or $result.error -notlike '*WM_GETTEXT failed*' -or $result.elapsed_ms -gt 900 -or @($result.trace | Where-Object phase -eq 'diagnostic_read_failed').Count -ne 1)) { throw 'Valid hung target did not hard fail within remaining budget' }
        $results += $result
    } finally { $fixture.Dispose() }
}
$results | ConvertTo-Json -Depth 7 | Set-Content -LiteralPath (Join-Path $OutputRoot 'summary.json') -Encoding UTF8
Write-Output "PASS: pure bracket/DataRoot/reservation guards and twelve private real-window preflight cases; $OutputRoot"

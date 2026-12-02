param()
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$tokens=$null; $errors=$null
$ast=[Management.Automation.Language.Parser]::ParseFile((Join-Path $PSScriptRoot '../../../scripts/smoke-taskbar.ps1'),[ref]$tokens,[ref]$errors)
if ($errors.Count) { throw 'Observer parse failed' }
foreach ($name in @('Assert-TaskbarReservation','Assert-NativeTaskbarReservation','Get-SmokeTaskbarHost','Find-SmokeTaskbarView','Find-SmokeRankingArea','Get-StableInitialGeometry','Get-Geometry')) {
    $definition=@($ast.FindAll({param($node) $node -is [Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -eq $name},$true))
    if ($definition.Count -ne 1) { throw "Missing observer geometry policy: $name" }
    . ([scriptblock]::Create($definition[0].Extent.Text))
}
# The root/bridge coordinates are the actual reviewed 96px experiment. Owned views are
# controlled geometry records, not a claim that the experiment embedded an application.
$root=@{hwnd=65810;pid=12972;dpi=144;left=0;top=1528;right=2560;bottom=1600}
$bridge=@{hwnd=66182;pid=12972;dpi=144;left=96;top=1528;right=2560;bottom=1600}
$view=@{hwnd=70001;pid=12345;dpi=144;left=0;top=1528;right=96;bottom=1600}
Assert-NativeTaskbarReservation $root $bridge $view $null 12345
$viewWithRanking=$view.Clone();$viewWithRanking.right=72
$ranking=@{hwnd=70002;pid=12345;dpi=144;left=72;top=1528;right=96;bottom=1600}
Assert-NativeTaskbarReservation $root $bridge $viewWithRanking $ranking 12345
foreach ($case in @('left-gap','bridge-gap','bridge-clips-right','bridge-height','wrong-shell-pid','wrong-view-pid','wrong-dpi','ranking-gap','ranking-overlap','ranking-wrong-owner','empty-view')) {
    $r=$root.Clone();$b=$bridge.Clone();$v=$viewWithRanking.Clone();$a=$ranking.Clone()
    switch ($case) {
        'left-gap' {$v.left=1}
        'bridge-gap' {$b.left=97}
        'bridge-clips-right' {$b.right=2559}
        'bridge-height' {$b.bottom=1599}
        'wrong-shell-pid' {$b.pid=999}
        'wrong-view-pid' {$v.pid=999}
        'wrong-dpi' {$v.dpi=96}
        'ranking-gap' {$a.left=73}
        'ranking-overlap' {$a.left=71}
        'ranking-wrong-owner' {$a.pid=999}
        'empty-view' {$v.right=$v.left}
    }
    $rejected=$false
    try { Assert-NativeTaskbarReservation $r $b $v $a 12345 } catch { $rejected=$true }
    if (-not $rejected) { throw "Invalid native reservation accepted: $case" }
}
Assert-TaskbarReservation @{left=72;top=1540;right=2193;bottom=1600} @{right=1904} @{left=1904;top=1540;right=2193;bottom=1600} @{right=2193}
Write-Output 'PASS: native 96px strip, optional adjacent ranking, 11 refusal cases and unchanged classic geometry policy; controlled records only'
$native=@($ast.FindAll({param($node) $node -is [Management.Automation.Language.StringConstantExpressionAst] -and $node.StringConstantType -eq 'SingleQuotedHereString' -and $node.Value.Contains('public static class TaskbarSmokeNative')},$true))
if ($native.Count -ne 1) { throw 'Missing observer native metadata boundary' }
Add-Type -TypeDefinition $native[0].Value
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Threading;
public sealed class NativeObserverFixture : IDisposable {
    [StructLayout(LayoutKind.Sequential,CharSet=CharSet.Unicode)] struct Class {public uint Style;public IntPtr Proc;public int A,B;public IntPtr Instance,Icon,Cursor,Background;public string Menu,Name;}
    [StructLayout(LayoutKind.Sequential)] struct Point {public int X,Y;}
    [StructLayout(LayoutKind.Sequential)] struct Message {public IntPtr Window;public uint Id;public UIntPtr WP;public IntPtr LP;public uint Time;public Point Position;public uint Private;}
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr CreateDesktop(string n,IntPtr d,IntPtr mode,uint flags,uint access,IntPtr security);
    [DllImport("user32.dll")] static extern bool SetThreadDesktop(IntPtr d);
    [DllImport("user32.dll")] static extern bool CloseDesktop(IntPtr d);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern ushort RegisterClass(ref Class c);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern bool UnregisterClass(string c,IntPtr module);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr CreateWindowEx(uint ex,string c,string t,uint style,int x,int y,int w,int h,IntPtr p,IntPtr menu,IntPtr module,IntPtr parameter);
    [DllImport("user32.dll")] static extern bool DestroyWindow(IntPtr w);
    [DllImport("user32.dll")] static extern bool PeekMessage(out Message m,IntPtr w,uint min,uint max,uint remove);
    [DllImport("user32.dll")] static extern bool TranslateMessage(ref Message m);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr DispatchMessage(ref Message m);
    [DllImport("kernel32.dll",CharSet=CharSet.Unicode)] static extern IntPtr GetModuleHandle(string n);
    [DllImport("kernel32.dll",CharSet=CharSet.Ansi)] static extern IntPtr GetProcAddress(IntPtr module,string n);
    [DllImport("kernel32.dll")] static extern uint GetCurrentThreadId();
    [DllImport("imm32.dll")] static extern bool ImmDisableIME(uint thread);
    readonly Thread thread;readonly IntPtr desktop;readonly ManualResetEvent ready=new ManualResetEvent(false);volatile bool stop;Exception error;
    public IntPtr Root,Bridge,Parent,View,Ranking;
    static readonly string[] names={"Shell_TrayWnd","Windows.UI.Composition.DesktopWindowContentBridge","ReBarWindow32","MSTaskSwWClass","MSTaskListWClass","TrafficMonitorRs.Taskbar.v1","TrafficMonitorRs.RankingArea.v1"};
    public NativeObserverFixture(string kind){
        desktop=CreateDesktop("TM-Observer-"+Guid.NewGuid().ToString("N"),IntPtr.Zero,IntPtr.Zero,0,0x1ff,IntPtr.Zero);if(desktop==IntPtr.Zero)throw new Exception("CreateDesktop failed");
        thread=new Thread(()=>Run(kind));thread.IsBackground=true;thread.Start();if(!ready.WaitOne(2000)||error!=null)throw new Exception("Private fixture creation failed",error);
    }
    IntPtr Window(string cls,IntPtr parent,int x,int y,int width,bool visible=true){var w=CreateWindowEx(0,cls,"private observer fixture",(parent==IntPtr.Zero?0x80000000u:0x40000000u)|(visible?0x10000000u:0),x,y,width,72,parent,IntPtr.Zero,GetModuleHandle(null),IntPtr.Zero);if(w==IntPtr.Zero)throw new Exception("CreateWindow failed: "+cls);return w;}
    void Run(string kind){var module=GetModuleHandle(null);int registered=0;try{
        if(!SetThreadDesktop(desktop)||!ImmDisableIME(GetCurrentThreadId()))throw new Exception("Private non-input desktop setup failed");
        var proc=GetProcAddress(GetModuleHandle("user32.dll"),"DefWindowProcW");if(proc==IntPtr.Zero)throw new Exception("Native default procedure absent");
        foreach(var name in names){var c=new Class{Instance=module,Proc=proc,Name=name};if(RegisterClass(ref c)==0)throw new Exception("RegisterClass failed");registered++;}
        bool classic=kind.StartsWith("classic");
        Root=Window(names[0],IntPtr.Zero,0,1528,2560);if(kind!="classic-no-bridge")Bridge=Window(names[1],Root,96,0,2464);Parent=Window(names[2],Root,83,0,381);
        var sw=Window(names[3],Parent,0,0,381);if(kind!="ambiguous")Window(names[4],sw,0,0,381,classic);
        View=Window(names[5],classic?Parent:kind=="nested"?sw:Root,0,0,72);Ranking=Window(names[6],classic?Parent:Root,72,0,24);
        if(kind=="duplicate"||kind=="classic-duplicate")Window(names[1],Root,96,0,2464);
        ready.Set();while(!stop){Message m;while(PeekMessage(out m,IntPtr.Zero,0,0,1)){TranslateMessage(ref m);DispatchMessage(ref m);}Thread.Sleep(1);}
    }catch(Exception e){error=e;ready.Set();}finally{if(Root!=IntPtr.Zero&&!DestroyWindow(Root))error=new Exception("Private fixture destroy failed");for(int i=registered-1;i>=0;i--)if(!UnregisterClass(names[i],module))error=new Exception("Private class cleanup failed");}}
    public void Dispose(){stop=true;if(!thread.Join(2500))throw new Exception("Private fixture cleanup stalled");if(!CloseDesktop(desktop))throw new Exception("Private desktop cleanup failed");ready.Dispose();if(error!=null)throw error;}
}
'@
foreach ($kind in @('classic-duplicate','classic-no-bridge','native','classic','nested','duplicate','ambiguous')) {
    $fixture=[NativeObserverFixture]::new($kind)
    try {
        if ($kind -in @('duplicate','ambiguous')) {
            $expectedError=if($kind -eq 'duplicate'){'*Duplicate direct child*'}else{'*legacy container has no task-list surface*'}
            $rejected=$false;try{[void](Get-SmokeTaskbarHost $fixture.Root)}catch{$rejected=$_.Exception.Message -like $expectedError}
            if (-not $rejected) { throw "Ambiguous native bridge discovery accepted: $kind" }
            continue
        }
        $hostState=Get-SmokeTaskbarHost $fixture.Root
        $expected=if($kind -like 'classic*'){'classic'}else{'native11'}
        if ($hostState.backend -ne $expected -or $hostState.pid -ne $PID -or $hostState.birth -le 0) { throw "Wrong private host classification: $kind" }
        $observedView=Find-SmokeTaskbarView $PID $hostState
        if ($kind -eq 'nested') {
            if ($observedView -ne [IntPtr]::Zero) { throw 'Native discovery accepted a legacy nested view instead of a direct-root view' }
        } elseif ($observedView -ne $fixture.View) { throw 'Expected owned monitor was not discovered' }
        if ((Find-SmokeTaskbarView ($PID+1) $hostState) -ne [IntPtr]::Zero) { throw 'Discovery accepted a different owner PID' }
        if ((Find-SmokeRankingArea $PID $hostState) -ne $fixture.Ranking) { throw 'Owned ranking entry was not discovered under the chosen host' }
        if ($kind -eq 'native' -and ($hostState.parent -ne $fixture.Root -or $hostState.surface -ne $fixture.Bridge -or $hostState.surface_role -ne 'content_bridge')) { throw 'Native bridge was reported as classic task buttons' }
        if ($kind -like 'classic*' -and ($hostState.parent -ne $fixture.Parent -or $hostState.surface_role -ne 'task_buttons')) { throw 'Visible classic list lost priority when a bridge exists' }
        if ($kind -eq 'native') {
            $observations=[Collections.Generic.List[object]]::new()
            $snapshot=Get-StableInitialGeometry $hostState.parent $hostState.surface $observedView $observations ([DateTime]::UtcNow.AddSeconds(1)) $hostState.backend $hostState.root $fixture.Ranking
            Assert-NativeTaskbarReservation $snapshot.root $snapshot.bridge $snapshot.view $snapshot.ranking $PID
            if ($snapshot.Contains('buttons') -or $observations.Count -lt 1 -or -not $observations[-1].stable) { throw 'Native stable snapshot lost bridge/ranking semantics' }
        }
    } finally { $fixture.Dispose() }
}
Write-Output 'PASS: private non-input-desktop native/classic priority, hidden legacy list, direct-root owned discovery, ranking, foreign-owner refusal and duplicate-bridge refusal; no Explorer/XAML claim'

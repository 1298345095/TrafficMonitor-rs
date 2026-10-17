param([Parameter(Mandatory)][string]$Executable,[Parameter(Mandatory)][string]$DataRoot,[Parameter(Mandatory)][string]$OutputDirectory)
$ErrorActionPreference = 'Stop'
if (Test-Path -LiteralPath $DataRoot) { throw 'Refusing an existing data root' }
$null = New-Item -ItemType Directory -Path $OutputDirectory -Force
Add-Type -AssemblyName System.Drawing.Common
Add-Type -TypeDefinition @'
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class DiskSmoke {
 [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left,Top,Right,Bottom; }
 public delegate bool EnumProc(IntPtr hwnd,IntPtr value);
 [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc callback,IntPtr value);
 [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr parent,EnumProc callback,IntPtr value);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr FindWindow(string name,string title);
 [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd,out uint pid);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr hwnd,StringBuilder name,int length);
 [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr parent,int id);
 [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hwnd,out Rect rect);
 [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
 [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr hwnd,int command);
 [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr hwnd,IntPtr dc,uint flags);
 [DllImport("user32.dll",EntryPoint="SendMessageTimeoutW")] static extern IntPtr Send(IntPtr hwnd,uint msg,UIntPtr wp,IntPtr lp,uint flags,uint timeout,out UIntPtr result);
 [DllImport("user32.dll",CharSet=CharSet.Unicode,EntryPoint="SendMessageTimeoutW")] static extern IntPtr Read(IntPtr hwnd,uint msg,UIntPtr wp,StringBuilder text,uint flags,uint timeout,out UIntPtr result);
 public static IntPtr Window(int process,string wanted) { IntPtr found=IntPtr.Zero; EnumProc locate=(hwnd,_)=>{uint pid;GetWindowThreadProcessId(hwnd,out pid);if(pid!=process)return true;var name=new StringBuilder(256);GetClassName(hwnd,name,256);if(name.ToString()==wanted){found=hwnd;return false;}return true;};if(wanted.Contains("Taskbar"))EnumChildWindows(FindWindow("Shell_TrayWnd",null),locate,IntPtr.Zero);else EnumWindows(locate,IntPtr.Zero);return found; }
 static void Own(IntPtr hwnd,int expected){uint pid;GetWindowThreadProcessId(hwnd,out pid);if(pid!=expected)throw new Exception("Refusing unrelated window");}
 public static ulong SendOwn(IntPtr hwnd,int expected,uint msg,ulong wp){Own(hwnd,expected);UIntPtr result;if(Send(hwnd,msg,(UIntPtr)wp,IntPtr.Zero,2,2000,out result)==IntPtr.Zero)throw new Exception("UI timeout");return result.ToUInt64();}
 public static string Text(IntPtr hwnd){var text=new StringBuilder(8192);UIntPtr result;if(Read(hwnd,13,(UIntPtr)8192,text,2,2000,out result)==IntPtr.Zero)throw new Exception("Read timeout");return text.ToString();}
 public static void ShowOwn(IntPtr hwnd,int pid){Own(hwnd,pid);ShowWindow(hwnd,9);}
 public static void PrintOwn(IntPtr hwnd,int pid,IntPtr dc){Own(hwnd,pid);if(!PrintWindow(hwnd,dc,0))throw new Exception("Capture failed");}
}
'@
$process = $null
$observations = [Collections.Generic.List[object]]::new()
$processIds = [Collections.Generic.List[int]]::new()
$oldDpi = [DiskSmoke]::SetThreadDpiAwarenessContext([IntPtr](-4))
function Read-Control([int]$id) { [DiskSmoke]::Text([DiskSmoke]::GetDlgItem($script:window,$id)) }
function Choose([int]$id,[int]$index) { $null = [DiskSmoke]::SendOwn([DiskSmoke]::GetDlgItem($script:window,$id),$process.Id,334,$index) }
function Apply { $null = [DiskSmoke]::SendOwn($script:window,$process.Id,273,40400); Start-Sleep -Milliseconds 1200 }
function Start-App {
 $script:process = Start-Process -FilePath $Executable -ArgumentList $DataRoot -WindowStyle Hidden -PassThru
 $processIds.Add($process.Id)
 Write-Output "Disk desktop PID=$($process.Id) independent-root=$DataRoot"
 $deadline = [DateTime]::UtcNow.AddSeconds(10)
 do { $script:window = [DiskSmoke]::Window($process.Id,'TrafficMonitorRs.Desktop.v1'); if($script:window -ne [IntPtr]::Zero){break};Start-Sleep -Milliseconds 100 } while([DateTime]::UtcNow -lt $deadline)
 if($script:window -eq [IntPtr]::Zero){throw 'Desktop missing'}
 $deadline = [DateTime]::UtcNow.AddSeconds(8)
 do { $diskCombo = [DiskSmoke]::GetDlgItem($script:window,3301);if($diskCombo -ne [IntPtr]::Zero){$count=[DiskSmoke]::SendOwn($diskCombo,$process.Id,326,0);if($count -ge 4){break}};Start-Sleep -Milliseconds 200 } while([DateTime]::UtcNow -lt $deadline)
 if($count -lt 4){throw 'Disk inventory missing'}
}
function Observe([string]$phase) {
 $taskbar = [DiskSmoke]::Window($process.Id,'TrafficMonitorRs.Taskbar.v1')
 $floating = [DiskSmoke]::Window($process.Id,'TrafficMonitorRs.Floating.v1')
 if($taskbar -eq [IntPtr]::Zero -or $floating -eq [IntPtr]::Zero){throw 'Taskbar/floating window missing'}
 $entry = [ordered]@{phase=$phase;pid=$process.Id;taskbar=[DiskSmoke]::Text($taskbar);floating=[DiskSmoke]::Text($floating);disk=(Read-Control 3302);choice=(Read-Control 3301);settings=(Read-Control 1507)}
 $observations.Add($entry);return $entry
}
function Capture([IntPtr]$target,[string]$name,[bool]$screen) {
 $rect = New-Object DiskSmoke+Rect
 if(-not [DiskSmoke]::GetWindowRect($target,[ref]$rect)){throw 'Capture geometry missing'}
 $bitmap = [Drawing.Bitmap]::new($rect.Right-$rect.Left,$rect.Bottom-$rect.Top)
 $graphics = [Drawing.Graphics]::FromImage($bitmap)
 try { if($screen){$graphics.CopyFromScreen($rect.Left,$rect.Top,0,0,$bitmap.Size)}else{$dc=$graphics.GetHdc();try{[DiskSmoke]::PrintOwn($target,$process.Id,$dc)}finally{$graphics.ReleaseHdc($dc)}} }finally{$graphics.Dispose()}
 try{$bitmap.Save((Join-Path $OutputDirectory $name),[Drawing.Imaging.ImageFormat]::Png)}finally{$bitmap.Dispose()}
}
function Stop-App { $null=[DiskSmoke]::SendOwn($script:window,$process.Id,273,40002);if(-not $process.WaitForExit(5000) -or $process.ExitCode -ne 0){throw 'Normal exit failed'};$process.Dispose();$script:process=$null }
try {
 Start-App
 $ids = @(1500,1501,1502,1503,2400,2600,3300)
 for($index=0;$index -lt $ids.Count;$index++){Choose $ids[$index] ($index+1)}
 Choose 3301 0;Apply
 $total = Observe 'total-seven-items'
 if($total.taskbar -notmatch '磁盘 \d+%' -or $total.floating -notmatch '磁盘 \d+%'){throw 'Total missing from taskbar/floating'}
 Capture ([DiskSmoke]::Window($process.Id,'TrafficMonitorRs.Taskbar.v1')) 'taskbar-seven-items.png' $true
 Capture ([DiskSmoke]::Window($process.Id,'TrafficMonitorRs.Floating.v1')) 'floating-disk.png' $false
 Choose 3301 2;Apply
 $named = Observe 'named-solidigm'
 if($named.choice -notmatch '1 C:' -or $named.taskbar -notmatch '磁盘 \d+%'){throw 'Named disk selection unavailable'}
 [DiskSmoke]::ShowOwn($script:window,$process.Id);Start-Sleep -Milliseconds 200
 Capture $script:window '29-settings.png' $false
 $saved = [IO.File]::ReadAllText((Join-Path $DataRoot 'display-settings.json'))
 if($saved -notmatch 'SOLIDIGM' -or $saved -notmatch '"disk"'){throw 'Hardware identity/item not saved'}
 Choose 3301 3;Apply
 $missing = Observe 'actual-device-missing-stable-identity'
 if($missing.taskbar -notmatch '磁盘 不可用' -or $missing.taskbar -notmatch 'CPU \d+\.\d%'){throw 'Missing identity fabricated zero or impaired CPU'}
 Choose 3301 2;Apply
 $recovered = Observe 'named-reselected'
 if($recovered.taskbar -notmatch '磁盘 \d+%'){throw 'Named disk did not recover'}
 Stop-App;Start-App;Start-Sleep -Milliseconds 1800
 $restarted = Observe 'restart-restores-hardware-identity'
 if($restarted.choice -notmatch '1 C:' -or $restarted.taskbar -notmatch '磁盘 \d+%'){throw 'Restart selection failed'}
 Stop-App
 $events = @(Get-ChildItem -LiteralPath (Join-Path $DataRoot 'logs') -File -Filter '*.log' | ForEach-Object {Get-Content -LiteralPath $_.FullName -Encoding UTF8} | Where-Object {$_ -match 'operation=disk_(sample|devices)'})
 if(-not ($events -match 'result=available') -or -not ($events -match 'result=unavailable')){throw 'Disk state diagnostics absent'}
 [ordered]@{binary_sha256=(Get-FileHash -LiteralPath $Executable -Algorithm SHA256).Hash;data_root=$DataRoot;process_ids=$processIds;observations=$observations;saved_settings=$saved;events=$events;completed_utc=[DateTime]::UtcNow.ToString('o')} | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $OutputDirectory 'report.json') -Encoding UTF8
} finally {
 if($process){if(-not $process.HasExited){try{$own=[DiskSmoke]::Window($process.Id,'TrafficMonitorRs.Desktop.v1');if($own -ne [IntPtr]::Zero){$null=[DiskSmoke]::SendOwn($own,$process.Id,273,40002);$null=$process.WaitForExit(3000)}}catch{};if(-not $process.HasExited){Stop-Process -Id $process.Id}};$process.Dispose()}
 $null = [DiskSmoke]::SetThreadDpiAwarenessContext($oldDpi)
}

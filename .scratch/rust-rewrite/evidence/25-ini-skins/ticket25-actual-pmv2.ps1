$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class SkinProbeUI {
 public delegate bool EnumProc(IntPtr h,IntPtr p);
 [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb,IntPtr p);
 [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h,out uint p);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern int GetClassName(IntPtr h,StringBuilder b,int n);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h,StringBuilder b,int n);
 [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr h,int id);
 [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h,uint m,IntPtr w,IntPtr l);
 [DllImport("user32.dll",EntryPoint="SendMessageW",CharSet=CharSet.Unicode)] public static extern IntPtr SendText(IntPtr h,uint m,IntPtr w,string l);
 [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h,out Rect r);
 [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
 [DllImport("user32.dll")] public static extern IntPtr GetWindowDpiAwarenessContext(IntPtr h);
 [DllImport("user32.dll")] public static extern int GetAwarenessFromDpiAwarenessContext(IntPtr h);
 [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr h);
 [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h,IntPtr a,int x,int y,int w,int h2,uint f);
 [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h,int cmd);
 public struct Rect{public int Left,Top,Right,Bottom;}
}
'@
$out='E:/RIIR/TrafficMonitor-rs-notes/ticket25-actual-pmv2'
$store="$out/data"
$exe='E:/RIIR/TrafficMonitor-rs-notes/build-ticket25/debug/examples/skin_desktop_probe.exe'
$work='C:/Users/ctrls/.codex/worktrees/ticket25-ini-skins/TrafficMonitor-rs'
New-Item -ItemType Directory -Force -Path $out | Out-Null
New-Item -ItemType Directory -Force -Path $store | Out-Null
# Explicitly disable taskbar attachment and keep this acceptance fixture off the user's normal positions.
'{"version":1,"visible":true,"always_on_top":true,"locked":false,"click_through":false,"hide_fullscreen":false,"taskbar_visible":false,"position":[40,200],"dpi":96}' | Set-Content -LiteralPath "$store/floating-settings.json" -Encoding UTF8
[SkinProbeUI]::SetThreadDpiAwarenessContext([IntPtr](-4)) | Out-Null
function Window-Class([string]$class,[int]$processId){
 $script:found=[IntPtr]::Zero
 [SkinProbeUI]::EnumWindows({param($handle,$unused) [uint32]$owner=0;[SkinProbeUI]::GetWindowThreadProcessId($handle,[ref]$owner)|Out-Null;$name=[Text.StringBuilder]::new(256);[SkinProbeUI]::GetClassName($handle,$name,256)|Out-Null;if($owner -eq $processId -and $name.ToString() -eq $class){$script:found=$handle;return $false};return $true},[IntPtr]::Zero)|Out-Null
 return $script:found
}
function Text-Of([IntPtr]$handle){$b=[Text.StringBuilder]::new(4096);[SkinProbeUI]::GetWindowText($handle,$b,4096)|Out-Null;return $b.ToString()}
function Snapshot([IntPtr]$handle,[string]$name){
 $rect=[SkinProbeUI+Rect]::new();[SkinProbeUI]::GetWindowRect($handle,[ref]$rect)|Out-Null
 $w=$rect.Right-$rect.Left;$h=$rect.Bottom-$rect.Top
 $bitmap=[Drawing.Bitmap]::new($w,$h);$graphics=[Drawing.Graphics]::FromImage($bitmap)
 $graphics.CopyFromScreen($rect.Left,$rect.Top,0,0,[Drawing.Size]::new($w,$h));$bitmap.Save("$out/$name.png");$graphics.Dispose();$bitmap.Dispose()
 "$name rect=$($rect.Left),$($rect.Top),${w}x${h} dpi=$([SkinProbeUI]::GetDpiForWindow($handle)) awareness=$([SkinProbeUI]::GetAwarenessFromDpiAwarenessContext([SkinProbeUI]::GetWindowDpiAwarenessContext($handle))) title=$(Text-Of $handle)" | Add-Content -LiteralPath "$out/report.txt" -Encoding UTF8
}
function Launch-Probe{
 $p=Start-Process -FilePath $exe -ArgumentList $store -WorkingDirectory $work -WindowStyle Hidden -PassThru -RedirectStandardOutput "$out/process-$([DateTime]::UtcNow.Ticks).log"
 Start-Sleep -Seconds 2
 $script:controller=Window-Class 'TrafficMonitorRs.Desktop.v1' $p.Id
 $script:skin=Window-Class 'TrafficMonitorRs.SkinSettings.v1' $p.Id
 $script:float=Window-Class 'TrafficMonitorRs.Floating.v1' $p.Id
 if($controller -eq [IntPtr]::Zero -or $float -eq [IntPtr]::Zero){throw "Probe failed to create windows PID=$($p.Id)"}
 [SkinProbeUI]::ShowWindow($controller,0)|Out-Null
 "exe=$exe pid=$($p.Id) store=$store controller=$controller float=$float" | Add-Content -LiteralPath "$out/report.txt" -Encoding UTF8
 return $p
}
function Choose-Skin([string]$directory,[bool]$large){
 [SkinProbeUI]::SendMessage($controller,0x111,[IntPtr]42300,[IntPtr]::Zero)|Out-Null
 [SkinProbeUI]::SendText([SkinProbeUI]::GetDlgItem($skin,3400),0x0c,[IntPtr]::Zero,$directory)|Out-Null
 [SkinProbeUI]::SendMessage([SkinProbeUI]::GetDlgItem($skin,3405),0xf1,[IntPtr][int]$large,[IntPtr]::Zero)|Out-Null
 [SkinProbeUI]::SendMessage([SkinProbeUI]::GetDlgItem($skin,42303),0xf5,[IntPtr]::Zero,[IntPtr]::Zero)|Out-Null
 Start-Sleep -Milliseconds 600
}
"production_manifest=app.manifest OS_DPI_unchanged=true optional_process_capture=false" | Set-Content -LiteralPath "$out/report.txt" -Encoding UTF8
$process=Launch-Probe
try{
 Choose-Skin "$work/tests/fixtures/skins/legacy11" $false
 Snapshot $float 'legacy11-small'
 Choose-Skin "$work/tests/fixtures/skins/legacy11" $true
 Snapshot $float 'legacy11-large'
 Choose-Skin "$work/tests/fixtures/skins/legacy03" $true
 Snapshot $float 'legacy03-large'
 $unknown="$out/unknown-item"
 $bad="$out/bad-config"
 foreach($dir in @($unknown,$bad)){New-Item -ItemType Directory -Force -Path $dir|Out-Null;Copy-Item -LiteralPath "$work/tests/fixtures/skins/legacy03/background.bmp","$work/tests/fixtures/skins/legacy03/background_l.bmp" -Destination $dir}
 "[skin]`ntext_color=16777215`n[layout]`nshow_gpu_l=true`n"|Set-Content -LiteralPath "$unknown/skin.ini" -Encoding UTF8
 "[layout]`nwidth_l=oops`n"|Set-Content -LiteralPath "$bad/skin.ini" -Encoding UTF8
 Choose-Skin $unknown $true
 Snapshot $skin 'unknown-item-feedback'
 "unknown=$(Text-Of ([SkinProbeUI]::GetDlgItem($skin,3404)))"|Add-Content -LiteralPath "$out/report.txt" -Encoding UTF8
 Choose-Skin $bad $true
 Snapshot $skin 'bad-config-feedback'
 "badconfig=$(Text-Of ([SkinProbeUI]::GetDlgItem($skin,3404)))"|Add-Content -LiteralPath "$out/report.txt" -Encoding UTF8
 Choose-Skin "$work/tests/fixtures/skins/legacy03" $true
 foreach($entry in @(@(3401,'Segoe UI Semibold'),@(3402,'11'),@(3406,'3'),@(3403,'16777215,65535,16776960,16777215'),@(3407,'TX: |RX: |CPU: |RAM: '))){[SkinProbeUI]::SendText([SkinProbeUI]::GetDlgItem($skin,[int]$entry[0]),0x0c,[IntPtr]::Zero,[string]$entry[1])|Out-Null}
 [SkinProbeUI]::SendMessage([SkinProbeUI]::GetDlgItem($skin,42303),0xf5,[IntPtr]::Zero,[IntPtr]::Zero)|Out-Null
 Start-Sleep -Milliseconds 600
 Snapshot $float 'legacy03-overrides'
 Choose-Skin "$out/missing-skin" $true
 Snapshot $skin 'missing-feedback'
 Snapshot $float 'after-missing-operable'
 "error=$(Text-Of ([SkinProbeUI]::GetDlgItem($skin,3404)))"|Add-Content -LiteralPath "$out/report.txt" -Encoding UTF8
 [SkinProbeUI]::SendMessage($controller,0x111,[IntPtr]40002,[IntPtr]::Zero)|Out-Null
 $process.WaitForExit(10000)|Out-Null
 if(-not $process.HasExited){throw 'Fixture did not exit normally'}
 $process=Launch-Probe
 Snapshot $float 'restart-legacy03-large'
 Get-Content -LiteralPath "$store/skin-settings.json" | Add-Content -LiteralPath "$out/report.txt" -Encoding UTF8
}finally{
 if(-not $process.HasExited){[SkinProbeUI]::SendMessage($controller,0x111,[IntPtr]40002,[IntPtr]::Zero)|Out-Null;$process.WaitForExit(10000)|Out-Null}
}
Get-Content -LiteralPath "$out/report.txt"



$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class OriginalBmpDraw {
 [DllImport("gdi32.dll")] public static extern IntPtr CreateCompatibleDC(IntPtr h);
 [DllImport("gdi32.dll")] public static extern IntPtr SelectObject(IntPtr h,IntPtr o);
 [DllImport("gdi32.dll")] public static extern bool DeleteObject(IntPtr h);
 [DllImport("gdi32.dll")] public static extern bool DeleteDC(IntPtr h);
 [DllImport("gdi32.dll")] public static extern int SetStretchBltMode(IntPtr h,int mode);
 [DllImport("gdi32.dll")] public static extern bool SetBrushOrgEx(IntPtr h,int x,int y,IntPtr old);
 [DllImport("gdi32.dll")] public static extern bool StretchBlt(IntPtr d,int x,int y,int w,int h,IntPtr s,int sx,int sy,int sw,int sh,uint rop);
}
'@
$work='C:/Users/ctrls/.codex/worktrees/ticket25-ini-skins/TrafficMonitor-rs'
$out='E:/RIIR/TrafficMonitor-rs-notes/ticket25-actual-pmv2'
# Expected logical sizes/rectangles below are literal pinned SkinFile defaults / original skin11 INI,
# independent of the Rust parser. Original DrawCommon.cpp63–79 uses HALFTONE and SRCCOPY.
$cases=@(
 @{Name='legacy11-small';Skin='legacy11';Bmp='background.bmp';W=135;H=61;Rect=@(@(24,1,103,30),@(24,30,103,30))},
 @{Name='legacy11-large';Skin='legacy11';Bmp='background_l.bmp';W=261;H=61;Rect=@(@(24,1,103,30),@(24,30,103,30),@(135,30,63,30),@(198,30,63,30))},
 @{Name='legacy03-large';Skin='legacy03';Bmp='background_l.bmp';W=330;H=64;Rect=@(@(9,3,162,30),@(171,3,165,30),@(9,31,162,30),@(171,31,165,30))}
)
$report=@()
foreach($case in $cases){
 $source=[Drawing.Bitmap]::new("$work/tests/fixtures/skins/$($case.Skin)/$($case.Bmp)")
 $expected=[Drawing.Bitmap]::new($case.W,$case.H);$graphics=[Drawing.Graphics]::FromImage($expected)
 $dc=$graphics.GetHdc();$memory=[OriginalBmpDraw]::CreateCompatibleDC($dc);$bitmap=$source.GetHbitmap();$previous=[OriginalBmpDraw]::SelectObject($memory,$bitmap)
 [OriginalBmpDraw]::SetStretchBltMode($dc,4)|Out-Null;[OriginalBmpDraw]::SetBrushOrgEx($dc,0,0,[IntPtr]::Zero)|Out-Null
 if(-not [OriginalBmpDraw]::StretchBlt($dc,0,0,$case.W,$case.H,$memory,0,0,$source.Width,$source.Height,0x00cc0020)){throw 'Reference StretchBlt failed'}
 [OriginalBmpDraw]::SelectObject($memory,$previous)|Out-Null;[OriginalBmpDraw]::DeleteObject($bitmap)|Out-Null;[OriginalBmpDraw]::DeleteDC($memory)|Out-Null;$graphics.ReleaseHdc($dc);$graphics.Dispose()
 $expected.Save("$out/$($case.Name)-original-background.png")
 $actual=[Drawing.Bitmap]::new("$out/$($case.Name).png")
 if($actual.Width -ne $case.W -or $actual.Height -ne $case.H){throw "Unexpected physical geometry $($case.Name)"}
 $checked=0;$different=0
 for($y=0;$y -lt $case.H;$y++){for($x=0;$x -lt $case.W;$x++){
  $text=$false;foreach($r in $case.Rect){if($x -ge $r[0] -and $x -lt ($r[0]+$r[2]) -and $y -ge $r[1] -and $y -lt ($r[1]+$r[3])){$text=$true;break}}
  if(-not $text){$checked++;if($expected.GetPixel($x,$y).ToArgb() -ne $actual.GetPixel($x,$y).ToArgb()){$different++}}
 }}
 $report+="$($case.Name): expected=$($case.W)x$($case.H) background_pixels_checked=$checked different=$different"
 $source.Dispose();$expected.Dispose();$actual.Dispose()
 if($different -ne 0){throw "Background pixel mismatch: $($report[-1])"}
}
$report|Set-Content -LiteralPath "$out/background-comparison.txt" -Encoding UTF8
$report

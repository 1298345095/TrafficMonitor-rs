param([Parameter(Mandatory=$true)][string]$FixtureRoot,[Parameter(Mandatory=$true)][string]$Output)
$ErrorActionPreference='Stop'
New-Item -ItemType Directory -Force -Path $Output | Out-Null
# Independent literal fixture values from pinned SkinFile/DrawCommonEx, not the Rust reader.
$source=@'
using System;
using System.IO;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Runtime.InteropServices;
public static class PngReference {
 [StructLayout(LayoutKind.Sequential)] struct Header {public uint size;public int w,h;public ushort planes,bits;public uint compression,imageSize;public int x,y;public uint used,important;}
 [DllImport("gdi32.dll")] static extern IntPtr CreateCompatibleDC(IntPtr dc);
 [DllImport("gdi32.dll")] static extern bool DeleteDC(IntPtr dc);
 [DllImport("gdi32.dll")] static extern bool DeleteObject(IntPtr obj);
 [DllImport("gdi32.dll")] static extern IntPtr SelectObject(IntPtr dc,IntPtr obj);
 [DllImport("gdi32.dll")] static extern IntPtr CreateDIBSection(IntPtr dc,ref Header header,uint usage,out IntPtr bits,IntPtr section,uint offset);
 [DllImport("gdi32.dll",CharSet=CharSet.Unicode)] static extern IntPtr CreateFont(int h,int w,int e,int o,int weight,uint italic,uint underline,uint strike,uint charset,uint output,uint clip,uint quality,uint family,string name);
 public static void Render(string fixtureRoot,string output,string fixture,bool large,int dpi,bool custom) {
  bool xml=fixture=="xml_test";
  int logicalWidth=232, logicalHeight=xml?(large?107:50):(large?55:40);
  int width=logicalWidth*dpi/96,height=logicalHeight*dpi/96;
  var header=new Header{size=40,w=width,h=-height,planes=1,bits=32};
  IntPtr bits;var bitmap=CreateDIBSection(IntPtr.Zero,ref header,0,out bits,IntPtr.Zero,0);
  var dc=CreateCompatibleDC(IntPtr.Zero);var previous=SelectObject(dc,bitmap);
  var buffer=new byte[width*height*4];Marshal.Copy(buffer,0,bits,buffer.Length);
  int pointSize=custom?11:(xml?9:10);
  var hfont=CreateFont(-(pointSize*dpi+36)/72,0,0,0,custom?700:400,custom?1u:0u,0,0,1,0,0,0,32,custom||xml?"Microsoft YaHei":"微软雅黑");
  var oldFont=SelectObject(dc,hfont);
  try {
   using(var graphics=Graphics.FromHdc(dc))
   using(var image=Image.FromFile(Path.Combine(fixtureRoot,fixture,large?"background_l.png":"background.png")))
   using(var font=Font.FromHdc(dc))
   using(var format=new StringFormat()) {
    graphics.InterpolationMode=(InterpolationMode)2;
    int x=0,y=0,w=width,h=height;
    if((float)image.Width/image.Height>(float)width/height){w=image.Width*height/image.Height;x-=(w-width)/2;}
    else {h=image.Height*width/image.Width;y-=(h-height)/2;}
    graphics.DrawImage(image,x,y,w,h);graphics.Flush(FlushIntention.Sync);
    Marshal.Copy(bits,buffer,0,buffer.Length);var alpha=new byte[width*height];for(int i=0;i<alpha.Length;i++)alpha[i]=buffer[i*4+3];
    format.Alignment=StringAlignment.Near;format.LineAlignment=StringAlignment.Center;
    format.FormatFlags=(StringFormatFlags)0x1004;format.Trimming=StringTrimming.None;
    string[] labels=custom?new[]{"TX ","RX ","CPU ","RAM "}:new[]{"上传: ","下载: ","CPU: ","内存: "};
    string[] values={"采样中","采样中","采样中","不可用"};
    int[] colors=custom?new[]{255,65280,16711680,0}:xml?new[]{16768959,10022341,16777215,16777215}:new[]{16384,16384,16384,16384};
    // up, down, CPU, memory; original built-in map ordering.
    int[,] positions=xml?new[,]{{14,27,106},{122,27,106},{14,3,106},{88,3,106}}:large?new[,]{{12,8,108},{120,8,110},{12,28,108},{120,28,110}}:new[,]{{12,10,108},{120,10,110},{0,0,0},{0,0,0}};
    for(int i=0;i<(xml||large?4:2);i++) {
     int c=colors[i];using(var brush=new SolidBrush(Color.FromArgb(255,c&255,(c>>8)&255,(c>>16)&255))) {
      var rect=new RectangleF(positions[i,0]*dpi/96,positions[i,1]*dpi/96,positions[i,2]*dpi/96,20*dpi/96);
      graphics.DrawString(labels[i]+values[i],font,brush,rect,format);
     }
    }
    graphics.Flush(FlushIntention.Sync);Marshal.Copy(bits,buffer,0,buffer.Length);
    for(int i=0;i<alpha.Length;i++)if(buffer[i*4+3]==0&&alpha[i]!=0)buffer[i*4+3]=255;
   }
   string name=fixture+"-"+(large?"large":"small")+"-"+dpi+"-"+(custom?"override":"default");
   File.WriteAllBytes(Path.Combine(output,name+".reference.bgra"),buffer);
  } finally {SelectObject(dc,oldFont);DeleteObject(hfont);SelectObject(dc,previous);DeleteObject(bitmap);DeleteDC(dc);}
 }
}
'@
Add-Type -TypeDefinition $source -ReferencedAssemblies @('System.Drawing.Common','System.Drawing.Primitives','System.Runtime.InteropServices','System.Private.Windows.GdiPlus','System.Private.Windows.Core')
foreach($fixture in @('xml_test','png_default')) {foreach($large in @($false,$true)) {foreach($dpi in @(96,144)) {foreach($custom in @($false,$true)) {[PngReference]::Render($FixtureRoot,$Output,$fixture,$large,$dpi,$custom)}}}}

using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;

// Acceptance fixture only. The external selector reads scalar HWND metadata.
public static class Ranking44NativeV3 {
 [StructLayout(LayoutKind.Sequential)] public struct Point { public int x,y; }
 [StructLayout(LayoutKind.Sequential)] public struct Rect { public int left,top,right,bottom; }
 [StructLayout(LayoutKind.Sequential)] struct InitControls { public uint size,classes; }
 [StructLayout(LayoutKind.Sequential)] struct MonitorInfo { public uint size; public Rect monitor,work; public uint flags; }
 [StructLayout(LayoutKind.Sequential)] struct GuiInfo { public uint size,flags; public IntPtr active,focus,capture,menuOwner,moveSize,caret; public Rect caretRect; }
 [StructLayout(LayoutKind.Sequential)] struct Tool {
  public uint size,flags; public IntPtr parent; public UIntPtr id; public Rect rect;
  public IntPtr instance,text,data,reserved;
 }
 public delegate bool WindowCallback(IntPtr h,IntPtr p);
 [DllImport("user32.dll")] static extern bool EnumWindows(WindowCallback f,IntPtr p);
 [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr h,WindowCallback f,IntPtr p);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h,StringBuilder b,int n);
 [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h,out uint p);
 [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h,out Rect r);
 [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
 [DllImport("user32.dll")] public static extern bool IsWindow(IntPtr h);
 [DllImport("user32.dll")] public static extern bool GetCursorPos(out Point p);
 [DllImport("user32.dll")] public static extern bool SetCursorPos(int x,int y);
 [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(Point p);
 [DllImport("user32.dll")] public static extern bool IsChild(IntPtr p,IntPtr h);
 [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr c);
 [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
 [DllImport("user32.dll")] public static extern void mouse_event(uint f,uint x,uint y,uint d,UIntPtr p);
 [DllImport("user32.dll",SetLastError=true)] public static extern IntPtr SendMessageTimeout(IntPtr h,uint m,IntPtr w,IntPtr l,uint flags,uint timeout,out UIntPtr result);
 [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h,uint m,IntPtr w,IntPtr l);
 [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr h,int id);
 [DllImport("user32.dll")] public static extern IntPtr GetWindow(IntPtr h,uint command);
 [DllImport("user32.dll")] static extern IntPtr MonitorFromWindow(IntPtr h,uint flags);
 [DllImport("user32.dll",CharSet=CharSet.Unicode,SetLastError=true)] static extern bool GetMonitorInfo(IntPtr monitor,ref MonitorInfo info);
 [DllImport("user32.dll",SetLastError=true)] static extern bool GetGUIThreadInfo(uint thread,ref GuiInfo info);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h,StringBuilder b,int n);
 public static IntPtr[] FindAll(uint pid,string cls) {
  var matches=new HashSet<IntPtr>();
  WindowCallback match=(h,p)=> { uint owner; GetWindowThreadProcessId(h,out owner); if(owner!=pid) return true; var b=new StringBuilder(256); GetClassName(h,b,256); if(b.ToString()==cls) matches.Add(h); return true; };
  EnumWindows((h,p)=> { match(h,p); EnumChildWindows(h,match,p); return true; },IntPtr.Zero);
  var result=new IntPtr[matches.Count]; matches.CopyTo(result); return result;
 }
 public static IntPtr Find(uint pid,string cls) {
  var found=FindAll(pid,cls); if(found.Length>1) throw new InvalidOperationException("Ambiguous owned class: "+cls); return found.Length==1 ? found[0] : IntPtr.Zero;
 }
 public static IntPtr TrackingTip(uint pid,IntPtr parent,bool requireVisible) {
  IntPtr result=IntPtr.Zero;
  foreach(var h in FindAll(pid,"tooltips_class32")) {
   // GW_OWNER is the parent passed to CreateWindowEx for this WS_POPUP tooltip.
   if(GetWindow(h,4)!=parent || (requireVisible && !IsWindowVisible(h))) continue;
   if(result!=IntPtr.Zero) throw new InvalidOperationException("Ambiguous ranking tracking tooltip owner");
   result=h;
  }
  if(result==IntPtr.Zero) throw new InvalidOperationException("Ranking tracking tooltip owner/visibility not found");
  return result;
 }
 public static Rect WorkArea(IntPtr h) {
  var info=new MonitorInfo {size=(uint)Marshal.SizeOf(typeof(MonitorInfo))};
  if(!GetMonitorInfo(MonitorFromWindow(h,2),ref info)) throw new Win32Exception(Marshal.GetLastWin32Error()); return info.work;
 }
 public static Rect MonitorArea(IntPtr h) {
  var info=new MonitorInfo {size=(uint)Marshal.SizeOf(typeof(MonitorInfo))};
  if(!GetMonitorInfo(MonitorFromWindow(h,2),ref info)) throw new Win32Exception(Marshal.GetLastWin32Error()); return info.monitor;
 }
 public static bool Contains(Rect whole,Rect part) {return part.left>=whole.left && part.top>=whole.top && part.right<=whole.right && part.bottom<=whole.bottom;}
 public static bool SameMonitor(IntPtr first,IntPtr second) {return MonitorFromWindow(first,2)==MonitorFromWindow(second,2);}
 public static bool MenuActive(IntPtr h) {
  uint pid; uint thread=GetWindowThreadProcessId(h,out pid);
  var info=new GuiInfo {size=(uint)Marshal.SizeOf(typeof(GuiInfo))};
  if(!GetGUIThreadInfo(thread,ref info)) throw new Win32Exception(Marshal.GetLastWin32Error());
  return (info.flags & 0x14)!=0 || info.menuOwner!=IntPtr.Zero;
 }

 // This preflight creates no windows on the input desktop and never switches it.
 [DllImport("user32.dll",CharSet=CharSet.Unicode,SetLastError=true)] static extern IntPtr CreateDesktop(string name,IntPtr device,IntPtr mode,uint flags,uint access,IntPtr security);
 [DllImport("user32.dll",SetLastError=true)] static extern bool SetThreadDesktop(IntPtr desktop);
 [DllImport("user32.dll")] static extern IntPtr GetThreadDesktop(uint thread);
 [DllImport("user32.dll")] static extern bool CloseDesktop(IntPtr desktop);
 [DllImport("kernel32.dll")] static extern uint GetCurrentThreadId();
 [DllImport("comctl32.dll",SetLastError=true)] static extern bool InitCommonControlsEx(ref InitControls init);
 [DllImport("user32.dll",CharSet=CharSet.Unicode,SetLastError=true)] static extern IntPtr CreateWindowEx(uint extended,string cls,string title,uint style,int x,int y,int width,int height,IntPtr parent,IntPtr menu,IntPtr instance,IntPtr data);
 [DllImport("user32.dll")] static extern bool DestroyWindow(IntPtr h);
 static IntPtr Make(uint extended,string cls,uint style,IntPtr parent) {
  var h=CreateWindowEx(extended,cls,"private tooltip preflight",style,100,100,100,100,parent,IntPtr.Zero,IntPtr.Zero,IntPtr.Zero);
  if(h==IntPtr.Zero) throw new Win32Exception(Marshal.GetLastWin32Error()); return h;
 }
 static UIntPtr Command(IntPtr h,uint message,IntPtr wp,IntPtr lp) {
  UIntPtr result;
  if(SendMessageTimeout(h,message,wp,lp,35,1000,out result)==IntPtr.Zero) throw new Win32Exception(Marshal.GetLastWin32Error(),"Private tooltip command failed");
  return result;
 }
 public static Dictionary<string,object> PrivatePreflight() {
  Dictionary<string,object> result=null; Exception error=null;
  var worker=new Thread(()=> {
   var original=GetThreadDesktop(GetCurrentThreadId());
   var desktop=CreateDesktop("TrafficMonitorRs.Tooltip44."+Guid.NewGuid().ToString("N"),IntPtr.Zero,IntPtr.Zero,0,0x01ff,IntPtr.Zero);
   IntPtr parent=IntPtr.Zero,tip=IntPtr.Zero,list=IntPtr.Zero,buffer=IntPtr.Zero,text=IntPtr.Zero;
   try {
    if(desktop==IntPtr.Zero || !SetThreadDesktop(desktop)) throw new Win32Exception(Marshal.GetLastWin32Error());
    var init=new InitControls {size=(uint)Marshal.SizeOf(typeof(InitControls)),classes=0xff};
    if(!InitCommonControlsEx(ref init)) throw new Win32Exception(Marshal.GetLastWin32Error());
    parent=Make(0,"STATIC",0x00cf0000,IntPtr.Zero);
    tip=Make(0x08000088,"tooltips_class32",0x80000003,parent);
    list=Make(0,"SysListView32",0x40000000,parent);
    text=Marshal.StringToHGlobalUni("private tracking tooltip");
    var tool=new Tool {size=(uint)Marshal.OffsetOf(typeof(Tool),"reserved").ToInt32(),flags=0xa0,parent=parent,id=new UIntPtr(1),text=text};
    buffer=Marshal.AllocHGlobal(Marshal.SizeOf(typeof(Tool))); Marshal.StructureToPtr(tool,buffer,false);
    if(Command(tip,0x0432,IntPtr.Zero,buffer)==UIntPtr.Zero) throw new InvalidOperationException("TTM_ADDTOOLW failed");
    uint pid=(uint)Process.GetCurrentProcess().Id;
    if(TrackingTip(pid,parent,false)!=tip) throw new InvalidOperationException("Owner selection differs from intended tracking tooltip");
    var query=new Tool {size=tool.size}; Marshal.StructureToPtr(query,buffer,false);
    if(Command(tip,0x043a,IntPtr.Zero,buffer)==UIntPtr.Zero) throw new InvalidOperationException("TTM_ENUMTOOLSW failed");
    query=(Tool)Marshal.PtrToStructure(buffer,typeof(Tool));
    if(query.parent!=parent || query.id!=new UIntPtr(1)) throw new InvalidOperationException("Owner metadata does not identify the expected parent/uId1 tool");
    Marshal.StructureToPtr(tool,buffer,false);
    Command(tip,0x0412,IntPtr.Zero,new IntPtr((0x0064<<16)|0x0064));
    Command(tip,0x0411,new IntPtr(1),buffer);
    if(TrackingTip(pid,parent,true)!=tip) throw new InvalidOperationException("Visible owner selection differs");
    int hiddenSiblings=0; foreach(var other in FindAll(pid,"tooltips_class32")) if(other!=tip && GetWindow(other,4)!=parent && !IsWindowVisible(other)) hiddenSiblings++;
    if(hiddenSiblings<1) throw new InvalidOperationException("Missing native list-view tooltip sibling");
    Rect bounds; if(!GetWindowRect(tip,out bounds)) throw new Win32Exception(Marshal.GetLastWin32Error());
    var point=new Point {x=(bounds.left+bounds.right)/2,y=(bounds.top+bounds.bottom)/2};
    if(MenuActive(parent)) throw new InvalidOperationException("Unexpected private menu mode");
    var work=WorkArea(parent); if(work.right<=work.left || work.bottom<=work.top || !SameMonitor(parent,tip)) throw new InvalidOperationException("Private monitor metadata invalid");
    var recordedScreen=new Rect {left=0,top=0,right=2560,bottom=1600};
    var recordedClippedTip=new Rect {left=2119,top=1590,right=2539,bottom=1642};
    if(Contains(recordedScreen,recordedClippedTip)) throw new InvalidOperationException("Recorded off-monitor tooltip was not rejected");
    result=new Dictionary<string,object> { {"private_desktop",true},{"physical_input",false},{"same_selector_used",true},{"parent_uid_verified_in_process",true},{"visible_tracking_selected",true},{"hidden_listview_siblings",hiddenSiblings},{"tooltip_window_from_point_matches",WindowFromPoint(point)==tip},{"recorded_off_monitor_rectangle_rejected",true} };
   } catch(Exception e) {error=e;}
   finally {
    // Destroy the tooltip before freeing its retained TOOLINFO/text storage.
    if(tip!=IntPtr.Zero) DestroyWindow(tip); if(list!=IntPtr.Zero) DestroyWindow(list); if(parent!=IntPtr.Zero) DestroyWindow(parent);
    bool windowsGone=!IsWindow(tip) && !IsWindow(list) && !IsWindow(parent);
    // On unexpected native destruction failure, keep text storage alive until
    // process teardown rather than freeing a buffer a live tooltip could retain.
    if(windowsGone) {if(buffer!=IntPtr.Zero) Marshal.FreeHGlobal(buffer); if(text!=IntPtr.Zero) Marshal.FreeHGlobal(text);}
    bool restored=SetThreadDesktop(original); bool closed=desktop==IntPtr.Zero || CloseDesktop(desktop);
    if(result!=null) {result["owned_windows_destroyed"]=windowsGone; result["thread_desktop_restored"]=restored; result["private_desktop_closed"]=closed;}
    if((!windowsGone || !restored || !closed) && error==null) error=new InvalidOperationException("Private preflight cleanup failed");
   }
  });
  worker.IsBackground=true; worker.Start(); if(!worker.Join(15000)) throw new TimeoutException("Private tooltip preflight exceeded 15 seconds");
  if(error!=null) throw new InvalidOperationException("Private tooltip preflight failed",error);
  return result;
 }
}

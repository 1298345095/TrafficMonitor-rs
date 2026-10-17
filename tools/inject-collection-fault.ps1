#Requires -Version 7.0
#Requires -RunAsAdministrator
<#
Standalone acceptance tooling. Invoke only in the coordinated service verification batch.
No installation, configuration, arbitrary process selection, or product fault API is exposed.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory)][ValidatePattern('^[A-Fa-f0-9]{64}$')][string]$ExpectedServiceExeSHA256,
    [Parameter(Mandatory)][ValidateRange(1, 2147483647)][uint32]$ExpectedSCMPid,
    [Parameter(Mandatory)][ValidateRange(1, [ulong]::MaxValue)][ulong]$ExpectedCreationFiletime,
    [Parameter(Mandatory)][string]$Output,
    [ValidateSet('SuspendConsumer', 'ExitProcess')][string]$Mode = 'SuspendConsumer',
    [uint32]$ConsumerThreadId = 0,
    [ValidateRange(45, 90)][int]$ObserveSeconds = 60
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

function Test-DirectOrphanObservation($Sample, $ExpectedOwner) {
    if ($Sample.original_alive_before -cne $false -or $Sample.original_alive_after -cne $false -or $Sample.logger_error -ne 0) { return $false }
    foreach ($owner in @($Sample.owner_before, $Sample.owner_after)) {
        if ($null -eq $owner -or $owner.pid -ne $ExpectedOwner.pid -or $owner.created -ne $ExpectedOwner.created -or $owner.session_id -ne $ExpectedOwner.session_id) { return $false }
    }
    return $Sample.queried_guid -eq [CollectionFaultNative]::ExpectedGuid([ulong]$ExpectedOwner.session_id).ToString()
}

Add-Type -TypeDefinition @'
using System;
using System.ComponentModel;
using System.Runtime.InteropServices;
using System.Text;
public static class CollectionFaultNative {
    [StructLayout(LayoutKind.Sequential)] struct Wnode {
        public uint BufferSize, ProviderId;
        public ulong HistoricalContext, TimeStamp;
        public Guid Guid;
        public uint ClientContext, Flags;
    }
    [StructLayout(LayoutKind.Sequential)] struct TraceProperties {
        public Wnode Wnode;
        public uint BufferSize, MinimumBuffers, MaximumBuffers, MaximumFileSize, LogFileMode, FlushTimer, EnableFlags;
        public int AgeLimit;
        public uint NumberOfBuffers, FreeBuffers, EventsLost, BuffersWritten, LogBuffersLost, RealTimeBuffersLost;
        public IntPtr LoggerThreadId;
        public uint LogFileNameOffset, LoggerNameOffset;
    }
    public sealed class LoggerQuery { public uint Error; public Guid Guid; }
    [DllImport("advapi32.dll", CharSet=CharSet.Unicode, EntryPoint="ControlTraceW")]
    static extern uint ControlTrace(ulong handle, string name, IntPtr properties, uint control);
    public static void ValidateLayout() {
        int header = Marshal.SizeOf<TraceProperties>();
        if (IntPtr.Size != 8 || header != 120) throw new InvalidOperationException("Expected x64 ETW properties layout");
    }
    public static LoggerQuery QueryLogger() {
        ValidateLayout();
        int header = Marshal.SizeOf<TraceProperties>();
        int size = header + 512;
        IntPtr memory = Marshal.AllocHGlobal(size);
        try {
            Marshal.Copy(new byte[size], 0, memory, size);
            var properties = new TraceProperties { Wnode = new Wnode { BufferSize = (uint)size }, LoggerNameOffset = (uint)header };
            Marshal.StructureToPtr(properties, memory, false);
            // Read only this fixed logger: no enumeration or mutation control is exposed.
            uint error = ControlTrace(0, "TrafficMonitor-rs Process TCP", memory, 0);
            return new LoggerQuery { Error = error, Guid = error == 0 ? Marshal.PtrToStructure<TraceProperties>(memory).Wnode.Guid : Guid.Empty };
        } finally { Marshal.FreeHGlobal(memory); }
    }
    public static Guid ExpectedGuid(ulong session) {
        byte[] bytes = new Guid("6417ac99-168e-4709-b7a0-eec05a2f3da1").ToByteArray();
        for (int i = 0; i < 8; i++) bytes[8+i] ^= (byte)(session >> ((7-i)*8));
        return new Guid(bytes);
    }
    [StructLayout(LayoutKind.Sequential)] public struct FileTime { public uint Low, High; }
    [StructLayout(LayoutKind.Sequential)] public struct ServiceStatus {
        public uint ServiceType, State, Accepted, Win32Exit, SpecificExit, Checkpoint, WaitHint, Pid, Flags;
    }
    [DllImport("advapi32.dll", CharSet=CharSet.Unicode, SetLastError=true)] static extern IntPtr OpenSCManager(string machine, string database, uint access);
    [DllImport("advapi32.dll", CharSet=CharSet.Unicode, SetLastError=true)] static extern IntPtr OpenService(IntPtr scm, string name, uint access);
    [DllImport("advapi32.dll", SetLastError=true)] static extern bool QueryServiceStatusEx(IntPtr service, int level, out ServiceStatus status, uint size, out uint needed);
    [DllImport("advapi32.dll", SetLastError=true)] static extern bool CloseServiceHandle(IntPtr handle);
    [DllImport("kernel32.dll", SetLastError=true)] public static extern IntPtr OpenProcess(uint access, bool inherit, uint pid);
    [DllImport("kernel32.dll", SetLastError=true)] public static extern IntPtr OpenThread(uint access, bool inherit, uint tid);
    [DllImport("kernel32.dll", SetLastError=true)] public static extern bool CloseHandle(IntPtr handle);
    [DllImport("kernel32.dll", SetLastError=true)] public static extern uint GetProcessIdOfThread(IntPtr thread);
    [DllImport("kernel32.dll")] static extern int GetThreadDescription(IntPtr thread, out IntPtr description);
    [DllImport("kernel32.dll")] static extern IntPtr LocalFree(IntPtr memory);
    [DllImport("kernel32.dll", SetLastError=true)] public static extern uint SuspendThread(IntPtr thread);
    [DllImport("kernel32.dll", SetLastError=true)] public static extern uint ResumeThread(IntPtr thread);
    [DllImport("kernel32.dll", SetLastError=true)] public static extern bool TerminateProcess(IntPtr process, uint code);
    [DllImport("kernel32.dll", SetLastError=true)] public static extern uint WaitForSingleObject(IntPtr handle, uint milliseconds);
    [DllImport("kernel32.dll", SetLastError=true)] static extern bool GetProcessTimes(IntPtr process, out FileTime birth, out FileTime exit, out FileTime kernel, out FileTime user);
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)] static extern bool QueryFullProcessImageName(IntPtr process, uint flags, StringBuilder path, ref uint size);
    public static void Check(bool ok) { if (!ok) throw new Win32Exception(Marshal.GetLastWin32Error()); }
    public static ServiceStatus Status() {
        IntPtr scm = OpenSCManager(null, null, 1);
        Check(scm != IntPtr.Zero);
        try {
            IntPtr service = OpenService(scm, "TrafficMonitorRsCollector", 4);
            Check(service != IntPtr.Zero);
            try { ServiceStatus status; uint needed; Check(QueryServiceStatusEx(service, 0, out status, (uint)Marshal.SizeOf<ServiceStatus>(), out needed)); return status; }
            finally { CloseServiceHandle(service); }
        } finally { CloseServiceHandle(scm); }
    }
    public static ulong Birth(IntPtr process) {
        FileTime birth, exit, kernel, user;
        Check(GetProcessTimes(process, out birth, out exit, out kernel, out user));
        return ((ulong)birth.High << 32) | birth.Low;
    }
    public static ulong ExitFiletime(IntPtr process) {
        FileTime birth, exit, kernel, user;
        Check(GetProcessTimes(process, out birth, out exit, out kernel, out user));
        return ((ulong)exit.High << 32) | exit.Low;
    }
    public static string Image(IntPtr process) {
        var path = new StringBuilder(32768); uint size = (uint)path.Capacity;
        Check(QueryFullProcessImageName(process, 0, path, ref size)); return path.ToString();
    }
    public static string ThreadName(IntPtr thread) {
        IntPtr value;
        Marshal.ThrowExceptionForHR(GetThreadDescription(thread, out value));
        try { return Marshal.PtrToStringUni(value) ?? ""; }
        finally { LocalFree(value); }
    }
    public static bool Alive(IntPtr process) {
        uint value = WaitForSingleObject(process, 0);
        if (value == 258) return true;
        if (value == 0) return false;
        throw new Win32Exception(Marshal.GetLastWin32Error());
    }
    // Runs independently of PowerShell/SCM observation so a slow query cannot extend suspension.
    // The script keeps both handles pinned until Dispose has joined the timer callback.
    public sealed class ResumeGuard : IDisposable {
        readonly IntPtr process, thread;
        readonly System.Threading.Timer timer;
        int completed;
        public bool Restored { get; private set; }
        public bool DeadlineReached { get; private set; }
        public uint PreviousCount { get; private set; }
        public string Error { get; private set; }
        public ResumeGuard(IntPtr processHandle, IntPtr threadHandle, int seconds) {
            process = processHandle; thread = threadHandle;
            timer = new System.Threading.Timer(_ => { DeadlineReached = true; Restore(); }, null, TimeSpan.FromSeconds(seconds), System.Threading.Timeout.InfiniteTimeSpan);
        }
        void Restore() {
            if (System.Threading.Interlocked.Exchange(ref completed, 1) != 0) return;
            try {
                if (Alive(process)) {
                    PreviousCount = ResumeThread(thread);
                    Check(PreviousCount != UInt32.MaxValue); Restored = true;
                }
            } catch (Exception error) { Error = error.ToString(); }
        }
        public void Dispose() {
            using (var joined = new System.Threading.ManualResetEvent(false)) {
                if (timer.Dispose(joined)) joined.WaitOne();
            }
            Restore();
        }
    }
}
'@

$report = [ordered]@{
    started_at_utc = [DateTime]::UtcNow.ToString('O')
    schema = 2; mode = $Mode; expected_pid = $ExpectedSCMPid
    expected_creation_filetime = $ExpectedCreationFiletime
    expected_exe_sha256 = $ExpectedServiceExeSHA256.ToUpperInvariant()
    consumer_thread_id = $ConsumerThreadId; observe_seconds = $ObserveSeconds
    expected_watchdog_scm_restart = ($Mode -eq 'SuspendConsumer')
    fault_injected = $false; old_process_exited = $false; scm_restarted = $false
    resumed_original_thread = $false; stage = 'validation'; error = $null
    events = [Collections.Generic.List[object]]::new()
    direct_orphan_witnesses = 0; requested_poll_ms = 25
    maximum_poll_gap_ms = 0; maximum_observation_ms = 0
}
$processHandle = [IntPtr]::Zero
$threadHandle = [IntPtr]::Zero
$suspended = $false
$resumeGuard = $null
$binary = $null
$outputFile = $null
$failure = $null
$clock = [Diagnostics.Stopwatch]::StartNew()
try {
    if ($Mode -eq 'SuspendConsumer' -and $ConsumerThreadId -eq 0) { throw 'SuspendConsumer requires the consumer_thread_id from a fresh service snapshot.' }
    $outputFile = [IO.File]::Open([IO.Path]::GetFullPath($Output), [IO.FileMode]::CreateNew, [IO.FileAccess]::Write, [IO.FileShare]::Read)
    $fixedExe = Join-Path ([Environment]::GetFolderPath([Environment+SpecialFolder]::ProgramFiles)) 'TrafficMonitor-rs/traffic-monitor-service.exe'
    $report.fixed_executable = $fixedExe
    $status = [CollectionFaultNative]::Status()
    if ($status.State -ne 4 -or $status.ServiceType -ne 16 -or $status.Pid -ne $ExpectedSCMPid) { throw 'SCM does not report the exact expected own-process collector as Running.' }
    $rights = [uint32]0x101000 # query limited information + synchronize
    if ($Mode -eq 'ExitProcess') { $rights = $rights -bor 1 }
    $processHandle = [CollectionFaultNative]::OpenProcess($rights, $false, $ExpectedSCMPid)
    [CollectionFaultNative]::Check($processHandle -ne [IntPtr]::Zero)
    if (-not [CollectionFaultNative]::Alive($processHandle) -or [CollectionFaultNative]::Birth($processHandle) -ne $ExpectedCreationFiletime) { throw 'Pinned process lifetime does not match the expected service creation FILETIME.' }
    if (-not [string]::Equals([CollectionFaultNative]::Image($processHandle), $fixedExe, [StringComparison]::OrdinalIgnoreCase)) { throw 'Pinned process image is not the fixed collector executable.' }
    # Pin the file against replacement for the experiment, and hash this actual stream.
    $binary = [IO.File]::Open($fixedExe, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::Read)
    $actualHash = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($binary))
    if ($actualHash -ne $ExpectedServiceExeSHA256) { throw 'Frozen collector executable SHA-256 does not match.' }
    $ownerFile = Join-Path ([Environment]::GetFolderPath([Environment+SpecialFolder]::CommonApplicationData)) 'TrafficMonitor-rs/collector-session.json'
    $report.owner_before = Get-Content -LiteralPath $ownerFile -Raw -Encoding UTF8 | ConvertFrom-Json
    if ($report.owner_before.pid -ne $ExpectedSCMPid -or $report.owner_before.created -ne $ExpectedCreationFiletime) { throw 'Durable collector session owner differs from the pinned SCM process.' }
    $expectedGuid = [CollectionFaultNative]::ExpectedGuid([ulong]$report.owner_before.session_id).ToString()
    $report.logger_before = [CollectionFaultNative]::QueryLogger()
    if ($Mode -eq 'SuspendConsumer') {
        $threadHandle = [CollectionFaultNative]::OpenThread(0x802, $false, $ConsumerThreadId)
        [CollectionFaultNative]::Check($threadHandle -ne [IntPtr]::Zero)
        if ([CollectionFaultNative]::GetProcessIdOfThread($threadHandle) -ne $ExpectedSCMPid) { throw 'Pinned consumer thread belongs to a different process.' }
        $report.consumer_thread_name = [CollectionFaultNative]::ThreadName($threadHandle)
        if ($report.consumer_thread_name -ne 'network-etw-consumer') { throw 'Pinned thread is not the named ETW consumer; no fault was injected.' }
    }
    # Recheck SCM and the pinned lifetime immediately before the sole fault mutation.
    $status = [CollectionFaultNative]::Status()
    if ($status.State -ne 4 -or $status.Pid -ne $ExpectedSCMPid -or -not [CollectionFaultNative]::Alive($processHandle) -or [CollectionFaultNative]::Birth($processHandle) -ne $ExpectedCreationFiletime) { throw 'Service changed during validation; no fault was injected.' }
    $report.stage = 'inject'
    if ($Mode -eq 'SuspendConsumer') {
        $previousCount = [CollectionFaultNative]::SuspendThread($threadHandle)
        [CollectionFaultNative]::Check($previousCount -ne [uint32]::MaxValue)
        $suspended = $true
        if ($previousCount -ne 0) { throw 'Consumer was already suspended; restoring only this helper increment and refusing the experiment.' }
        $resumeGuard = [CollectionFaultNative+ResumeGuard]::new($processHandle, $threadHandle, $ObserveSeconds)
    } else {
        [CollectionFaultNative]::Check([CollectionFaultNative]::TerminateProcess($processHandle, [uint32]3762421780)) # 0xE0420014, external acceptance fault
    }
    $report.fault_injected = $true
    $report.fault_elapsed_ms = $clock.ElapsedMilliseconds
    $report.fault_at_utc = [DateTime]::UtcNow.ToString('O')
    $report.stage = 'observe'
    $deadline = $clock.Elapsed.TotalSeconds + $ObserveSeconds
    $previous = ''
    $previousBegin = $null
    while ($clock.Elapsed.TotalSeconds -lt $deadline) {
        $begin = $clock.ElapsedMilliseconds
        if ($null -ne $previousBegin) { $report.maximum_poll_gap_ms = [Math]::Max($report.maximum_poll_gap_ms, $begin - $previousBegin) }
        $previousBegin = $begin
        $aliveBefore = [CollectionFaultNative]::Alive($processHandle)
        $status = [CollectionFaultNative]::Status()
        $ownerBefore = $null; $ownerAfter = $null; $ownerError = $null
        try { $ownerBefore = Get-Content -LiteralPath $ownerFile -Raw -Encoding UTF8 | ConvertFrom-Json } catch { $ownerError = $_.Exception.Message }
        $logger = [CollectionFaultNative]::QueryLogger()
        try { $ownerAfter = Get-Content -LiteralPath $ownerFile -Raw -Encoding UTF8 | ConvertFrom-Json } catch { $ownerError = $_.Exception.Message }
        $alive = [CollectionFaultNative]::Alive($processHandle)
        $sample = [ordered]@{
            begin_ms = $begin; elapsed_ms = $clock.ElapsedMilliseconds; utc = [DateTime]::UtcNow.ToString('O')
            scm_state = $status.State; scm_pid = $status.Pid; scm_win32_exit = $status.Win32Exit; scm_service_exit = $status.SpecificExit
            original_alive = $alive; original_alive_before = $aliveBefore; original_alive_after = $alive
            owner_before = $ownerBefore; owner_after = $ownerAfter; owner_error = $ownerError
            queried_guid = $logger.Guid.ToString(); logger_error = $logger.Error; expected_guid = $expectedGuid
        }
        $sample.direct_orphan = Test-DirectOrphanObservation $sample $report.owner_before
        if ($sample.direct_orphan) { $report.direct_orphan_witnesses++ }
        $report.maximum_observation_ms = [Math]::Max($report.maximum_observation_ms, $sample.elapsed_ms - $begin)
        if ($alive) { $report.last_original_alive_sample = $sample }
        elseif (-not $report.Contains('first_original_dead_sample')) { $report.first_original_dead_sample = $sample }
        if ($status.State -eq 4 -and $status.Pid -ne 0 -and $status.Pid -ne $ExpectedSCMPid) {
            if (-not $report.Contains('first_replacement_running_sample')) {
                $report.first_replacement_running_sample = $sample
                $replacement = [CollectionFaultNative]::OpenProcess(0x101000, $false, $status.Pid)
                [CollectionFaultNative]::Check($replacement -ne [IntPtr]::Zero)
                try {
                    $image = [CollectionFaultNative]::Image($replacement)
                    if (-not [string]::Equals($image, $fixedExe, [StringComparison]::OrdinalIgnoreCase)) { throw 'Replacement SCM process does not use the fixed frozen collector image.' }
                    $report.replacement_identity = [ordered]@{ pid = $status.Pid; created = [CollectionFaultNative]::Birth($replacement); image = $image }
                } finally { [void][CollectionFaultNative]::CloseHandle($replacement) }
            }
        } elseif (-not $report.Contains('first_replacement_running_sample')) { $report.last_before_replacement_sample = $sample }
        $key = "$($status.State):$($status.Pid):$($status.Win32Exit):$aliveBefore`:$alive`:$($logger.Error):$($logger.Guid):$($sample.direct_orphan):$($ownerBefore | ConvertTo-Json -Compress):$($ownerAfter | ConvertTo-Json -Compress)"
        if ($key -ne $previous) {
            $report.events.Add($sample)
            $previous = $key
        }
        if (-not $alive) {
            $report.old_process_exited = $true
            if (-not $report.Contains('original_exit_filetime')) { $report.original_exit_filetime = [CollectionFaultNative]::ExitFiletime($processHandle) }
        }
        if ($status.State -eq 4 -and $status.Pid -ne 0 -and $status.Pid -ne $ExpectedSCMPid) { $report.scm_restarted = $true }
        Start-Sleep -Milliseconds 25
    }
    $report.owner_after = Get-Content -LiteralPath $ownerFile -Raw -Encoding UTF8 | ConvertFrom-Json
    if ($report.Contains('original_exit_filetime') -and $report.Contains('replacement_identity')) {
        $report.exit_to_replacement_birth_ms = ([decimal]$report.replacement_identity.created - [decimal]$report.original_exit_filetime) / 10000
    }
    if (-not $report.old_process_exited -or -not $report.scm_restarted) { throw 'Expected bounded own-process exit and SCM restart were not observed; see evidence and restored thread state.' }
    $report.stage = 'completed'
} catch {
    $report.error = $_.Exception.ToString()
    $failure = $_
} finally {
    if ($null -ne $resumeGuard) {
        $resumeGuard.Dispose()
        $report.resumed_original_thread = $resumeGuard.Restored
        $report.resume_previous_count = $resumeGuard.PreviousCount
        $report.restore_deadline_reached = $resumeGuard.DeadlineReached
        if ($null -ne $resumeGuard.Error) {
            $report.resume_error = $resumeGuard.Error
            if ($null -eq $failure) { $failure = [InvalidOperationException]::new($resumeGuard.Error) }
        }
    } elseif ($suspended -and $threadHandle -ne [IntPtr]::Zero) {
        try {
            if ([CollectionFaultNative]::Alive($processHandle)) {
                $count = [CollectionFaultNative]::ResumeThread($threadHandle)
                [CollectionFaultNative]::Check($count -ne [uint32]::MaxValue)
                $report.resumed_original_thread = $true
                $report.resume_previous_count = $count
            }
        } catch {
            $report.resume_error = $_.Exception.ToString()
            if ($null -eq $failure) { $failure = $_ }
        }
    }
    if ($threadHandle -ne [IntPtr]::Zero) { [void][CollectionFaultNative]::CloseHandle($threadHandle) }
    if ($processHandle -ne [IntPtr]::Zero) { [void][CollectionFaultNative]::CloseHandle($processHandle) }
    if ($null -ne $binary) { $binary.Dispose() }
    $report.elapsed_ms = $clock.ElapsedMilliseconds
    if ($null -ne $outputFile) {
        $writer = [IO.StreamWriter]::new($outputFile, [Text.UTF8Encoding]::new($false))
        try { $writer.WriteLine(($report | ConvertTo-Json -Depth 12)); $writer.Flush(); $outputFile.Flush($true) }
        finally { $writer.Dispose() }
    }
}
if ($null -ne $failure) { throw $failure }
$report | ConvertTo-Json -Depth 12

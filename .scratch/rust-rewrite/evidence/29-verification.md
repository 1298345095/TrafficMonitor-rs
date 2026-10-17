# Disk utilization verification

- Worktree `ticket29-disk`, base integration `4908a34`; build target `E:/RIIR/TrafficMonitor-rs-notes/build-ticket29`, jobs 2.
- Pinned Lite source `930f17533d6098989ebad62f210aa97d75ef174b:TrafficMonitor/PdhHardwareQuery/DiskUsage.cpp` uses `PhysicalDisk(*)\% Idle Time`, clamps idle to 0–100, then rounds `100-idle` to an integer. The `_Total` option reads Windows' own `_Total` instance; it does not sum or average our rounded per-device results. `DisplayItem.h` gives disk bit 9 and Lite order ordinal 5. `TrafficMonitor.cpp` loads/saves `[general] hard_disk_name`.
- Persistent named selection uses bus type, vendor, product and hardware serial from the read-only `StorageDeviceProperty` descriptor, encoded as an unambiguous JSON tuple. PDH's number/volume-letter instance is only a current binding. Missing/duplicate identity is unavailable rather than falling back to another physical disk. No serial means the device cannot be safely restored as a named choice; `_Total` remains usable.
- TDD seams already approved in the parent session: public metrics snapshot, settings/store, import/retained receipt, native settings controls and taskbar/floating display binding.

## Checks so far

- First red `E:/RIIR/TrafficMonitor-rs-notes/ticket29-red.log`: missing public disk types.
- First green `ticket29-green1.log`: Lite complement/clamp/rounding and `_Total` versus named counter.
- Second red `ticket29-red2.log`: missing disk display item and persistent device API.
- Second green `ticket29-green2.log`: saved named choice reopens, a different serial at the same instance stays unavailable, the original serial at another number/letter rebinds correctly.
- Third red `ticket29-red3.log`: missing native source API. Native reader/reset checks are in progress; final results will be recorded after completion.

## Native acceptance plan (pending)

Root approved a bounded helper with one unique task-owned temporary directory, `CreateNew` file creation, at most 64 MiB, and at most 10 seconds of write-through I/O. It must wait for coordinated desktop access. Record baseline as background activity unless actual host disk readings are quiet; do not claim quiet idle merely from the helper being absent. Observe `_Total`, named disk, explicit missing selection, restart restore and recovery. Delete only the exact resolved helper-owned path. No system disk settings, device disable/remove, service, UAC, network or DPI changes.

Physical hotplug, real suspend/resume, reboot and other Windows/storage driver combinations remain unverified until explicitly exercised. Controlled fixture disappearance/reappearance does not count as hardware hotplug.

## API evidence

- [STORAGE_DEVICE_DESCRIPTOR](https://learn.microsoft.com/en-us/windows/win32/api/winioctl/ns-winioctl-storage_device_descriptor) defines the descriptor size and optional serial/vendor/product offsets; absent serial cannot establish persistent identity.
- [Calling DeviceIoControl](https://learn.microsoft.com/en-us/windows/win32/devio/calling-deviceiocontrol) demonstrates a physical-drive handle with zero desired access and shared read/write for a read-only information query.
- Context7 `/websites/microsoft_github_io_windows-docs-rs_doc_windows` supplied the `STORAGE_PROPERTY_QUERY` binding; exact signatures were verified in installed `windows` 0.62.2 source. No tools, packages or system settings were installed or changed.

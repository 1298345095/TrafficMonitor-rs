"""Bounded structural and CodeView validation, not a debugger or stack unwinder.

Layouts follow windows 0.62.2 MINIDUMP_* packed(4) structures.
Run with Python UTF-8 mode. No third-party dependencies.
"""
import argparse
import hashlib
import json
import struct
import uuid
from pathlib import Path, PureWindowsPath


def inspect(path, archive, executable, expected_code=None, expected_tid=None):
    data = path.read_bytes()

    def region(offset, size):
        if offset < 0 or size < 0 or offset + size > len(data):
            raise ValueError(f"out-of-bounds dump region {offset}+{size}/{len(data)}")
        return data[offset:offset + size]

    def u32(offset):
        return struct.unpack("<I", region(offset, 4))[0]

    if region(0, 4) != b"MDMP":
        raise ValueError("not a minidump")
    count, directory = u32(8), u32(12)
    region(directory, count * 12)
    streams = {}
    for i in range(count):
        kind, size, offset = struct.unpack("<III", region(directory + i * 12, 12))
        region(offset, size)
        streams[kind] = (offset, size)
    module_rva, module_size = streams[4]
    module_count = u32(module_rva)
    if 4 + module_count * 108 > module_size:
        raise ValueError("module list exceeds stream")
    matching = []
    for i in range(module_count):
        module = module_rva + 4 + i * 108
        name_rva = u32(module + 20)
        name = region(name_rva + 4, u32(name_rva)).decode("utf-16-le")
        if PureWindowsPath(name).name.casefold() != executable.casefold():
            continue
        cv_size, cv_rva = u32(module + 76), u32(module + 80)
        region(cv_rva, cv_size)
        if cv_size < 24 or region(cv_rva, 4) != b"RSDS":
            raise ValueError("main module lacks RSDS CodeView identity")
        guid = "{" + str(uuid.UUID(bytes_le=region(cv_rva + 4, 16))).upper() + "}"
        age = u32(cv_rva + 20)
        if (guid, age) != (archive["pdb_guid"], archive["pdb_age"]):
            raise ValueError("dump main module does not match archived EXE/PDB")
        matching.append({"name": name, "pdb_guid": guid, "pdb_age": age})
    if len(matching) != 1:
        raise ValueError("expected exactly one matching executable module")
    thread_rva, thread_size = streams[3]
    thread_count = u32(thread_rva)
    if 4 + thread_count * 48 > thread_size:
        raise ValueError("thread list exceeds stream")
    threads = {}
    for i in range(thread_count):
        thread = thread_rva + 4 + i * 48
        stack_size, stack_rva = u32(thread + 32), u32(thread + 36)
        context_size, context_rva = u32(thread + 40), u32(thread + 44)
        region(stack_rva, stack_size)
        region(context_rva, context_size)
        threads[u32(thread)] = {"stack_bytes": stack_size, "context_bytes": context_size}
    result = {"dump": str(path), "sha256": hashlib.sha256(data).hexdigest(),
              "stream_types": sorted(streams), "module_count": module_count,
              "main_module": matching[0], "thread_count": thread_count}
    if expected_code is not None:
        exception_rva, exception_size = streams[6]
        if exception_size < 168:
            raise ValueError("short exception stream")
        tid, code = u32(exception_rva), u32(exception_rva + 8)
        if code != expected_code or tid != expected_tid:
            raise ValueError("exception code or faulting thread mismatch")
        context_size, context_rva = u32(exception_rva + 160), u32(exception_rva + 164)
        region(context_rva, context_size)
        if context_size < 256 or not threads[tid]["stack_bytes"]:
            raise ValueError("fault thread lacks captured context or stack bytes")
        if u32(context_rva + 48) & 0x40:
            raise ValueError("fixed exception context advertises uncopied XSTATE")
        result["exception"] = {"code": hex(code), "tid": tid,
                               "exception_context_bytes": context_size,
                               "rip": hex(struct.unpack("<Q", region(context_rva + 248, 8))[0]),
                               **threads[tid]}
    elif 6 in streams:
        raise ValueError("panic snapshot unexpectedly claims a native exception stream")
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("dump", type=Path)
    parser.add_argument("archive_manifest", type=Path)
    parser.add_argument("--executable", default="crash_probe.exe")
    parser.add_argument("--exception-code", type=lambda s: int(s, 0))
    parser.add_argument("--thread", type=int)
    args = parser.parse_args()
    archive_manifest = json.loads(args.archive_manifest.read_text(encoding="utf-8-sig"))
    print(json.dumps(inspect(args.dump, archive_manifest, args.executable,
                             args.exception_code, args.thread), ensure_ascii=False, indent=2))

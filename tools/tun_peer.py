#!/usr/bin/env python3
"""One-shot Linux peer for the explicit tun_fixture protocol; never proves TUN ingress.

Run only with specific receiver/traffic authorization. No files are written. Stdout
contains bounded ready/accepted/final JSON records; no bytes precede the TCP header.
"""
import argparse
import ipaddress
import json
import os
import socket
import struct
import sys
import time

MAGIC = b"TMTUN001"
UPLOAD = 4096
DOWNLOAD = 2048
CHUNK = 512


def token_bytes(value):
    if len(value) != 32 or any(char not in "0123456789abcdefABCDEF" for char in value):
        raise ValueError("32 ASCII hexadecimal token characters required")
    return value.encode("ascii")


def explicit_ipv4(value):
    address = ipaddress.IPv4Address(value)
    if address.is_loopback or address.is_unspecified or address.is_multicast or int(address) == 0xFFFFFFFF:
        raise ValueError("explicit nonloopback IPv4 unicast bind required")
    return str(address)


def remaining(deadline):
    duration = deadline - time.monotonic()
    if duration <= 0:
        raise TimeoutError("original fixture deadline")
    return duration


def recv_exact(stream, size, deadline, deferred_first_byte=False):
    result = bytearray()
    while len(result) < size:
        duration = remaining(deadline)
        stream.settimeout(duration if deferred_first_byte else min(3.0, duration))
        part = stream.recv(size - len(result))
        if not part:
            raise EOFError("fixture ended before expected bytes")
        result.extend(part)
    remaining(deadline)
    return bytes(result)


def send_bytes(stream, data, deadline):
    pending = memoryview(data)
    while pending:
        stream.settimeout(min(3.0, remaining(deadline)))
        count = stream.send(pending)
        if count == 0:
            raise EOFError("fixture send made no progress")
        pending = pending[count:]
    remaining(deadline)


def payload(token, direction, index):
    return bytes(token[(index + offset) % 32] ^ direction ^ (offset % 251) for offset in range(CHUNK))


def encode_json(record):
    encoded = json.dumps(record, separators=(",", ":"), ensure_ascii=True).encode("utf-8")
    if len(encoded) > 2048:
        raise ValueError("fixture JSON exceeds 2048 bytes")
    return encoded


def endpoint(address):
    return f"{address[0]}:{address[1]}"


def serve_connection(stream, token, deadline, deferred, pid):
    """Linux-peer wire routine; main enforces Linux, tests use synthetic byte streams."""
    if pid <= 0:
        raise ValueError("nonzero peer-local Linux PID required")
    first = recv_exact(stream, 1, deadline, deferred)
    header = first + recv_exact(stream, 47, deadline)
    if header != MAGIC + token + struct.pack("<II", UPLOAD, DOWNLOAD):
        raise ValueError("fixture handshake mismatch")
    for index in range(UPLOAD // CHUNK):
        if recv_exact(stream, 7, deadline) != struct.pack("<BIH", ord("U"), index, CHUNK):
            raise ValueError("fixture chunk lineage mismatch")
        if recv_exact(stream, CHUNK, deadline) != payload(token, ord("U"), index):
            raise ValueError("fixture content mismatch")
    for index in range(DOWNLOAD // CHUNK):
        send_bytes(stream, struct.pack("<BIH", ord("D"), index, CHUNK), deadline)
        send_bytes(stream, payload(token, ord("D"), index), deadline)
    receipt = {
        "platform": "linux", "pid": pid, "birth_filetime": None,
        "run_token": token.decode("ascii"),
        "local": endpoint(stream.getsockname()), "remote": endpoint(stream.getpeername()),
        "upload_payload_bytes": UPLOAD, "download_payload_bytes": DOWNLOAD,
        "content_verified": True,
    }
    encoded = encode_json(receipt)
    send_bytes(stream, struct.pack("<I", len(encoded)), deadline)
    send_bytes(stream, encoded, deadline)
    return receipt


def emit(record):
    print(encode_json(record).decode("ascii"), flush=True)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bind", help="one explicit nonloopback IPv4 address")
    parser.add_argument("port", type=int, help="one explicitly selected port, 1024..65535")
    parser.add_argument("token", help="fresh 32-character ASCII hexadecimal run token")
    parser.add_argument("--deferred-client", action="store_true", help="wait for the first byte only within the original 45-second peer deadline")
    args = parser.parse_args(argv)
    phase = "validate"
    try:
        bind = explicit_ipv4(args.bind)
        token = token_bytes(args.token)
        if not 1024 <= args.port <= 65535:
            raise ValueError("one nonprivileged port 1024..65535 required")
        if sys.platform != "linux":
            raise RuntimeError("Linux peer must run on Linux; no Windows identity is fabricated")
        pid = os.getpid()
        if pid <= 0:
            raise ValueError("nonzero peer-local Linux PID required")
        deadline = time.monotonic() + 45.0
        common = {"platform": "linux", "pid": pid, "birth_filetime": None,
                  "run_token": args.token, "capture_verified": False, "tun_verified": False}
        phase = "bind"
        with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as listener:
            listener.bind((bind, args.port))
            listener.listen(1)
            emit({**common, "event": "ready", "local": endpoint(listener.getsockname()),
                  "deadline_remaining_ms": int(remaining(deadline) * 1000),
                  "token_verified": False, "content_verified": False})
            phase = "accept"
            listener.settimeout(remaining(deadline))
            stream, _ = listener.accept()
            with stream:
                listener.close()  # Exactly one accepted connection; no second client or retry.
                stream.setblocking(True)
                emit({**common, "event": "accepted", "local": endpoint(stream.getsockname()),
                      "remote": endpoint(stream.getpeername()),
                      "deadline_remaining_ms": int(remaining(deadline) * 1000),
                      "token_verified": False, "content_verified": False})
                phase = "transfer"
                receipt = serve_connection(stream, token, deadline, args.deferred_client, pid)
        emit({"event": "final", "transport_passed": True, "token_verified": True,
              "capture_verified": False, "tun_verified": False, "receipt": receipt,
              "upload_wire_bytes": 4200,
              "download_wire_bytes": 2076 + 4 + len(encode_json(receipt))})
        return 0
    except (OSError, EOFError, ValueError, RuntimeError) as error:
        emit({"event": "final", "transport_passed": False, "capture_verified": False,
              "tun_verified": False, "failed_operation": phase,
              "error_kind": type(error).__name__, "error": str(error)})
        return 1


if __name__ == "__main__":
    raise SystemExit(main())

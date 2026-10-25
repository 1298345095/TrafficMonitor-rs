"""Pure fixtures only: no listeners, SSH, native Linux PID or TUN claims."""
import contextlib
import io
import json
from pathlib import Path
import struct
import unittest
from unittest.mock import MagicMock, patch

import tun_peer as peer

VECTORS = json.loads((Path(__file__).parents[1] / "tests/fixtures/tun-protocol-vectors.json").read_text(encoding="utf-8"))
TOKEN = VECTORS["token"].encode("ascii")


class Clock:
    def __init__(self):
        self.now = 0.0

    def __call__(self):
        return self.now


class MemorySocket:
    """An in-memory I/O boundary with synthetic addresses and a controlled clock."""
    def __init__(self, incoming, clock, delays=()):
        self.incoming = io.BytesIO(incoming)
        self.sent = bytearray()
        self.clock = clock
        self.delays = iter(delays)
        self.timeouts = []

    def settimeout(self, timeout):
        self.timeouts.append(timeout)

    def recv(self, size):
        delay = next(self.delays, 0)
        if delay > self.timeouts[-1]:
            self.clock.now += self.timeouts[-1]
            raise TimeoutError("synthetic read timeout")
        self.clock.now += delay
        return self.incoming.read(min(size, 17))

    def send(self, data):
        count = min(len(data), 23)
        self.sent.extend(data[:count])
        return count

    def getsockname(self):
        return ("192.0.2.2", 41010)

    def getpeername(self):
        return ("192.0.2.1", 6000)

    def __enter__(self):
        return self

    def __exit__(self, *_):
        return False

    def setblocking(self, _):
        pass


class PeerProtocolTests(unittest.TestCase):
    def test_exact_vectors_and_delayed_first_byte_complete_same_stream(self):
        clock = Clock()
        stream = MemorySocket(bytes.fromhex(VECTORS["upload_wire_hex"]), clock, [4.0])
        with patch.object(peer.time, "monotonic", clock):
            receipt = peer.serve_connection(stream, TOKEN, 45.0, True, 73)
        self.assertEqual(stream.timeouts[0], 45.0)
        self.assertTrue(all(value <= 3 for value in stream.timeouts[1:]))
        chunks = bytes.fromhex(VECTORS["download_chunks_hex"])
        self.assertEqual(stream.sent[:len(chunks)], chunks)
        size = struct.unpack("<I", stream.sent[len(chunks):len(chunks) + 4])[0]
        self.assertLessEqual(size, 2048)
        self.assertEqual(json.loads(stream.sent[len(chunks) + 4:]), receipt)
        self.assertEqual((receipt["platform"], receipt["pid"], receipt["birth_filetime"]), ("linux", 73, None))
        self.assertTrue(receipt["content_verified"])
        self.assertEqual((receipt["upload_payload_bytes"], receipt["download_payload_bytes"]), (4096, 2048))
        self.assertEqual(peer.payload(TOKEN, 85, 0)[:16].hex(), VECTORS["upload_payload0_first16_hex"])
        self.assertEqual(peer.payload(TOKEN, 85, 0)[248:258].hex(), VECTORS["upload_payload0_offsets248_257_hex"])
        self.assertEqual(peer.payload(TOKEN, 68, 0)[:16].hex(), VECTORS["download_payload0_first16_hex"])

    def test_wrong_handshake_chunks_content_and_eof_never_send_success(self):
        original = bytes.fromhex(VECTORS["upload_wire_hex"])
        for offset in [0, 8, 40, 48, 49, 53, 55]:
            with self.subTest(offset=offset):
                corrupt = bytearray(original)
                corrupt[offset] ^= 1
                clock = Clock()
                stream = MemorySocket(corrupt, clock)
                with patch.object(peer.time, "monotonic", clock), self.assertRaises(ValueError):
                    peer.serve_connection(stream, TOKEN, 45.0, True, 73)
                self.assertEqual(stream.sent, b"")
        clock = Clock()
        stream = MemorySocket(original[:-1], clock)
        with patch.object(peer.time, "monotonic", clock), self.assertRaises(EOFError):
            peer.serve_connection(stream, TOKEN, 45.0, True, 73)
        self.assertEqual(stream.sent, b"")

    def test_deadline_is_not_renewed_and_only_first_byte_gets_deferred_wait(self):
        for deferred, delays, deadline in [(False, [4.0], 45.0), (True, [4.0], 0.15), (True, [0, 4.0], 45.0)]:
            with self.subTest(deferred=deferred, delays=delays, deadline=deadline):
                clock = Clock()
                stream = MemorySocket(bytes.fromhex(VECTORS["upload_wire_hex"]), clock, delays)
                with patch.object(peer.time, "monotonic", clock), self.assertRaises(TimeoutError):
                    peer.serve_connection(stream, TOKEN, deadline, deferred, 73)
                self.assertEqual(stream.sent, b"")
        clock = Clock()
        stream = MemorySocket(b"abc", clock, [0.6, 0.6])
        stream.incoming = io.BytesIO(b"ab")
        with patch.object(peer.time, "monotonic", clock), self.assertRaises(TimeoutError):
            peer.recv_exact(stream, 3, 1.0)
        self.assertLessEqual(clock.now, 1.0)

    def test_json_cap_token_and_explicit_ipv4_scope(self):
        self.assertEqual(peer.token_bytes(VECTORS["token"]), TOKEN)
        for token in ["a" * 31, "g" * 32, "é" * 32]:
            with self.assertRaises(ValueError):
                peer.token_bytes(token)
        for address in ["0.0.0.0", "127.0.0.1", "224.0.0.1", "255.255.255.255", "::1", "localhost"]:
            with self.assertRaises(ValueError):
                peer.explicit_ipv4(address)
        self.assertEqual(peer.explicit_ipv4("192.0.2.2"), "192.0.2.2")
        with self.assertRaises(ValueError):
            peer.encode_json({"extra": "a" * 2048})

    def test_zero_progress_send_and_expired_budget_fail_without_completion(self):
        clock = Clock()
        stream = MemorySocket(b"x", clock)
        with patch.object(peer.time, "monotonic", clock):
            with patch.object(stream, "send", return_value=0), self.assertRaises(EOFError):
                peer.send_bytes(stream, b"x", 45.0)
            with self.assertRaises(TimeoutError):
                peer.recv_exact(stream, 1, 0.0, True)
        self.assertEqual(stream.sent, b"")

    def test_synthetic_linux_cli_reports_unverified_ready_then_same_stream_final(self):
        # Entire environment/identity/socket are fixtures, not a live Linux observation.
        clock = Clock()
        stream = MemorySocket(bytes.fromhex(VECTORS["upload_wire_hex"]), clock)
        listener = MagicMock()
        listener.__enter__.return_value = listener
        listener.getsockname.return_value = ("192.0.2.2", 41010)
        listener.accept.return_value = (stream, ("192.0.2.1", 6000))
        output = io.StringIO()
        with patch.object(peer.sys, "platform", "linux"), patch.object(peer.os, "getpid", return_value=73), patch.object(peer.time, "monotonic", clock), patch.object(peer.socket, "socket", return_value=listener), contextlib.redirect_stdout(output):
            result = peer.main(["192.0.2.2", "41010", VECTORS["token"], "--deferred-client"])
        records = [json.loads(line) for line in output.getvalue().splitlines()]
        self.assertEqual(result, 0)
        self.assertEqual([record["event"] for record in records], ["ready", "accepted", "final"])
        for record in records[:2]:
            self.assertFalse(record["token_verified"])
            self.assertFalse(record["content_verified"])
            self.assertIsNone(record["birth_filetime"])
        self.assertEqual(records[1]["remote"], "192.0.2.1:6000")
        self.assertTrue(records[2]["token_verified"])
        self.assertEqual(records[2]["receipt"]["remote"], records[1]["remote"])
        self.assertTrue(all(not record["tun_verified"] and not record["capture_verified"] for record in records))
        listener.bind.assert_called_once_with(("192.0.2.2", 41010))
        listener.accept.assert_called_once()

    def test_non_linux_execution_refuses_before_any_socket_is_created(self):
        output = io.StringIO()
        with patch.object(peer.sys, "platform", "win32"), patch.object(peer.socket, "socket") as create, contextlib.redirect_stdout(output):
            result = peer.main(["192.0.2.2", "41010", VECTORS["token"], "--deferred-client"])
        create.assert_not_called()
        self.assertEqual(result, 1)
        report = json.loads(output.getvalue())
        self.assertEqual(report["event"], "final")
        self.assertFalse(report["transport_passed"])
        self.assertNotIn("pid", report)
        self.assertFalse(report["tun_verified"])


if __name__ == "__main__":
    unittest.main()

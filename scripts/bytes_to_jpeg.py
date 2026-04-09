#!/usr/bin/env python3
import argparse
import ast
import base64
import re
import sys
import time
from pathlib import Path

try:
    import serial
except ImportError:
    serial = None


BEGIN_MARKER = "BX_CAMERA_BYTES_BEGIN"
END_MARKER = "BX_CAMERA_BYTES_END"
BEGIN_BASE64_MARKER = "BX_CAMERA_BASE64_BEGIN"
END_BASE64_MARKER = "BX_CAMERA_BASE64_END"


def extract_bytes(text: str) -> bytes:
    text = text.strip()
    if not text:
        raise ValueError("input is empty")

    match = re.search(r"\[(?:\s*\d+\s*,?)*\s*\]", text, re.DOTALL)
    if match:
        text = match.group(0)

    try:
        values = ast.literal_eval(text)
    except Exception as exc:
        raise ValueError(f"could not parse byte array: {exc}") from exc

    if not isinstance(values, list):
        raise ValueError("input must parse to a list of integers")

    out = bytearray()
    for idx, value in enumerate(values):
        if not isinstance(value, int):
            raise ValueError(f"value at index {idx} is not an integer: {value!r}")
        if value < 0 or value > 255:
            raise ValueError(f"value at index {idx} is out of byte range: {value}")
        out.append(value)
    return bytes(out)


def read_from_serial(port: str, baudrate: int, timeout: float, echo: bool) -> str:
    if serial is None:
        raise RuntimeError(
            "pyserial is required for --port mode. Install it with: python3 -m pip install pyserial"
        )

    with serial.Serial(port, baudrate=baudrate, timeout=timeout) as ser:
        collecting = False
        lines: list[str] = []
        started_at = time.time()

        while True:
            raw = ser.readline()
            if not raw:
                if collecting:
                    if time.time() - started_at > timeout:
                        raise TimeoutError("timed out while waiting for end marker")
                    continue
                raise TimeoutError("timed out while waiting for begin marker")

            line = raw.decode("utf-8", errors="replace").rstrip()
            if echo:
                print(line)

            if BEGIN_MARKER in line:
                collecting = True
                lines.clear()
                started_at = time.time()
                continue

            if BEGIN_BASE64_MARKER in line:
                collecting = True
                lines.clear()
                started_at = time.time()
                continue

            if END_MARKER in line and collecting:
                return "\n".join(lines)

            if END_BASE64_MARKER in line and collecting:
                return "\n".join(lines)

            if collecting:
                lines.append(line)


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Convert a printed byte array into a JPEG file."
    )
    parser.add_argument(
        "input",
        nargs="?",
        help="Path to a text file containing a byte array. If omitted, stdin is used.",
    )
    parser.add_argument(
        "-o",
        "--output",
        default="capture.jpg",
        help="Output JPEG path. Default: capture.jpg",
    )
    parser.add_argument(
        "--port",
        help="Serial port to read from directly, for example /dev/ttyACM0",
    )
    parser.add_argument(
        "--baudrate",
        type=int,
        default=115200,
        help="Serial baud rate for --port mode. Default: 115200",
    )
    parser.add_argument(
        "--timeout",
        type=float,
        default=30.0,
        help="Read timeout in seconds for --port mode. Default: 30",
    )
    parser.add_argument(
        "--echo",
        action="store_true",
        help="Echo serial output while waiting for byte markers",
    )
    args = parser.parse_args()

    if args.port:
        text = read_from_serial(args.port, args.baudrate, args.timeout, args.echo)
    elif args.input:
        text = Path(args.input).read_text()
    else:
        text = sys.stdin.read()

    stripped = text.strip()
    if stripped.startswith("format:") or "\nformat:" in text or "length:" in text:
        encoded_lines = []
        for line in text.splitlines():
            line = line.strip()
            if not line or ":" in line:
                continue
            encoded_lines.append(line)
        payload = base64.b64decode("".join(encoded_lines))
    else:
        payload = extract_bytes(text)
    output_path = Path(args.output)
    output_path.write_bytes(payload)
    print(f"Wrote {len(payload)} bytes to {output_path}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

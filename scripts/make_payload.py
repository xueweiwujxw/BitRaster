"""Independent PRBS recurrence and zlib check vector for the protocol example."""
from pathlib import Path
from struct import pack
from zlib import crc32


def generate():
    seq = [1] * 15
    for i in range(256 * 928 - 15):
        seq.append(seq[i] ^ seq[i + 14])

    data = bytearray()
    faults = {2: (20, 1), 21: (333, 3), 48: (448, 58), 109: (120, 2), 221: (800, 1)}
    for frame in range(256):
        payload = seq[frame * 928:(frame + 1) * 928]
        block = pack(">II", 0xD3A57C96, frame) + bytes(
            sum(v << (7 - j) for j, v in enumerate(payload[k:k + 8]))
            for k in range(0, 928, 8)
        )
        data.extend(block + pack(">I", crc32(block)))
        start, length = faults.get(frame, (0, 0))
        for col in range(start, start + length):
            data[frame * 128 + 8 + col // 8] ^= 0x80 >> (col % 8)
    return data


if __name__ == "__main__":
    path = Path(__file__).resolve().parents[1] / "samples" / "payload.bin"
    path.write_bytes(generate())

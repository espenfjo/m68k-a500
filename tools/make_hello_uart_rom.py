import struct
from pathlib import Path


class RomBuilder:
    def __init__(self, size: int, code_start: int):
        self.rom = bytearray(size)
        self.code_start = code_start
        self.pc = code_start
        self.labels: dict[str, int] = {}
        self.fixups32: list[tuple[int, str]] = []
        self.fixups8: list[tuple[int, str]] = []
        self.listing: list[tuple[int, int, str]] = []

    def w16(self, addr: int, value: int):
        self.rom[addr : addr + 2] = struct.pack(">H", value & 0xFFFF)

    def w32(self, addr: int, value: int):
        self.rom[addr : addr + 4] = struct.pack(">I", value & 0xFFFF_FFFF)

    def emit8(self, value: int, text: str = "") -> int:
        addr = self.pc
        self.rom[addr] = value & 0xFF
        self.pc += 1
        self.listing.append((addr, value & 0xFF, text))
        return addr

    def emit16(self, value: int, text: str = "") -> int:
        addr = self.pc
        self.w16(addr, value)
        self.pc += 2
        self.listing.append((addr, value & 0xFFFF, text))
        return addr

    def emit32(self, value: int, text: str = "") -> int:
        addr = self.pc
        self.w32(addr, value)
        self.pc += 4
        if text:
            self.listing.append((addr, (value >> 16) & 0xFFFF, text + " [31:16]"))
            self.listing.append((addr + 2, value & 0xFFFF, text + " [15:0]"))
        return addr

    def label(self, name: str):
        self.labels[name] = self.pc

    def emit_abs32_fixup(self, label: str, text: str):
        at = self.pc
        self.emit32(0, text + " (pending)")
        self.fixups32.append((at, label))

    def emit_branch8_fixup(self, opcode_base: int, label: str, text: str):
        at = self.pc
        self.emit16(opcode_base, text + " (pending)")
        self.fixups8.append((at, label))

    def patch(self):
        for at, label in self.fixups32:
            target = self.labels[label]
            self.w32(at, target)

        for at, label in self.fixups8:
            target = self.labels[label]
            disp = target - (at + 2)
            if not -128 <= disp <= 127:
                raise ValueError(f"branch to {label} out of range: {disp}")
            op = struct.unpack(">H", self.rom[at : at + 2])[0]
            self.w16(at, (op & 0xFF00) | (disp & 0xFF))

    def print_listing(self):
        labels_by_addr = {v: k for k, v in self.labels.items()}
        print("\nROM listing:")
        for addr, op, text in self.listing:
            if addr in labels_by_addr:
                print(f"{labels_by_addr[addr]}:")
            print(f"  {addr:08X}: {op:04X}    {text}")


def build_rom() -> RomBuilder:
    rb = RomBuilder(size=0x400, code_start=0x0100)

    # Reset vectors
    rb.w32(0x0000, 0x0001FFFC)
    rb.w32(0x0004, rb.code_start)

    # UART data register address
    UART_DATA = 0x00F000

    # Program (intended):
    #   LEA UART_DATA, A0
    #   LEA msg, A1
    # loop:
    #   MOVE.B (A1)+, D0
    #   TST.B D0
    #   BEQ done
    #   MOVE.B D0, (A0)
    #   BRA loop
    # done:
    #   STOP #$2700

    rb.emit16(0x41F9, "LEA (abs.l), A0")
    rb.emit32(UART_DATA, "UART_DATA")

    rb.emit16(0x43F9, "LEA (abs.l), A1")
    rb.emit_abs32_fixup("msg", "msg addr")

    rb.label("loop")
    rb.emit16(0x1019, "MOVE.B (A1)+, D0")
    rb.emit16(0x4A00, "TST.B D0")
    rb.emit_branch8_fixup(0x6700, "done", "BEQ.S done")
    rb.emit16(0x1080, "MOVE.B D0, (A0)")
    rb.emit_branch8_fixup(0x6000, "loop", "BRA.S loop")

    rb.label("done")
    rb.emit16(0x4E72, "STOP")
    rb.emit16(0x2700, "#$2700")

    rb.label("msg")
    for ch in b"HELLO UART. How big can we make this? Larger than life?\n\x00":
        rb.emit8(
            ch,
            f"DC.B '{chr(ch) if ch not in (0,10) else ('\\n' if ch==10 else 'NUL')}'",
        )

    rb.patch()
    return rb


def main():
    rb = build_rom()
    out = Path("hello_uart.bin")
    out.write_bytes(rb.rom)
    print(f"Wrote {len(rb.rom)} bytes to {out}")
    rb.print_listing()
    print(
        "\nNote: This ROM assumes MOVE.B/TST/LEA/JSR-family forms used above are implemented."
    )


if __name__ == "__main__":
    main()

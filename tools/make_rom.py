import struct
from pathlib import Path


class RomBuilder:
    def __init__(self, size: int, code_start: int):
        self.rom = bytearray(size)
        self.code_start = code_start
        self.pc = code_start
        self.listing: list[tuple[int, int, str]] = []

    def w16(self, addr: int, value: int):
        self.rom[addr : addr + 2] = struct.pack(">H", value & 0xFFFF)

    def w32(self, addr: int, value: int):
        self.rom[addr : addr + 4] = struct.pack(">I", value & 0xFFFFFFFF)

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
            hi = (value >> 16) & 0xFFFF
            lo = value & 0xFFFF
            self.listing.append((addr, hi, text + " [31:16]"))
            self.listing.append((addr + 2, lo, text + " [15:0]"))
        return addr

    def print_listing(self):
        print("\nROM listing:")
        for addr, opword, text in self.listing:
            if text:
                print(f"  {addr:08X}: {opword:04X}    {text}")
            else:
                print(f"  {addr:08X}: {opword:04X}")


def build_rom() -> RomBuilder:
    rb = RomBuilder(size=0x300, code_start=0x0100)

    # Reset vectors
    rb.w32(0x0000, 0x0001FFFC)  # initial SSP
    rb.w32(0x0004, rb.code_start)  # initial PC

    # Program (simple growth path, minimal branch variation):
    #   MOVEQ #2, D0
    #   ADDQ.L #1, D0         ; D0 = 3
    #   CMPI.L #3, D0         ; Z = 1
    #   BEQ.S do_call
    #   STOP #$2700           ; fail path
    # do_call:
    #   JSR (subr)
    #   STOP #$2700           ; success stop after return
    # subr:
    #   ADDQ.L #1, D0
    #   RTS

    rb.emit16(0x7002, "MOVEQ #2, D0")
    rb.emit16(0x5280, "ADDQ.L #1, D0")

    rb.emit16(0x0C80, "CMPI.L #3, D0")
    rb.emit32(0x00000003, "imm32")

    rb.emit16(0x6704, "BEQ.S +4 (to do_call)")

    rb.emit16(0x4E72, "STOP (fail)")
    rb.emit16(0x2700, "#$2700")

    rb.emit16(0x4EB8, "JSR (subr).W")
    rb.emit16(0x0118, "subr addr")

    rb.emit16(0x4E72, "STOP (success)")
    rb.emit16(0x2700, "#$2700")

    rb.emit16(0x5280, "subr: ADDQ.L #1, D0")
    rb.emit16(0x4E75, "RTS")

    return rb


def main():
    rb = build_rom()
    out = Path("rom.bin")
    out.write_bytes(rb.rom)
    print(f"Wrote {len(rb.rom)} bytes to {out}")
    rb.print_listing()

    print("\nExpected behavior (once all listed instructions are implemented):")
    print("  - D0 starts at 2, then ADDQ -> 3")
    print("  - CMPI.L #3,D0 sets Z=1, so BEQ is taken")
    print("  - JSR jumps to subroutine, subroutine ADDQ -> D0=4, then RTS returns")
    print("  - Execution reaches STOP (success path)")
    print("  - Final expected D0: 4")


if __name__ == "__main__":
    main()

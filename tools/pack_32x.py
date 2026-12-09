#!/usr/bin/env python3
import argparse
from hashlib import sha256
from pathlib import Path
from struct import iter_unpack, pack_into


IPL_OFFSET = 0x400
IPL_SIZE = 0x400
MASTER_BIOS_IPL_OFFSET = 0x36c
IPL_SHA256 = '41dbac9e1393c9c75e093e793c0b071c2ad90fa839de4bab4844ab9288dffeae'


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--master-bios', type=Path, required=True)
    parser.add_argument('md', type=Path)
    parser.add_argument('sh2', type=Path)
    parser.add_argument('symbols', type=Path)
    parser.add_argument('out', type=Path)
    args = parser.parse_args()

    bios = args.master_bios.read_bytes()
    ipl = bios[MASTER_BIOS_IPL_OFFSET:MASTER_BIOS_IPL_OFFSET + IPL_SIZE]
    if len(bios) != 0x800 or sha256(ipl).hexdigest() != IPL_SHA256:
        parser.error('expected a 2 KiB big-endian 32X master SH-2 BIOS with the standard IPL')

    md_start = args.md.read_bytes()
    sh2_program = args.sh2.read_bytes()
    symbols = {}
    for line in args.symbols.read_text().splitlines():
        fields = line.split()
        if len(fields) == 3 and fields[2].startswith('mars_'):
            symbols[fields[2]] = int(fields[0], 16)

    sh2_offset = 0x1000
    if len(md_start) > sh2_offset:
        parser.error('68000 startup overlaps the SH-2 program')
    if len(md_start) <= IPL_OFFSET + IPL_SIZE or any(md_start[IPL_OFFSET:IPL_OFFSET + IPL_SIZE]):
        parser.error('68000 startup does not reserve space for the standard IPL')
    if not 0 < symbols['mars_load_size'] <= len(sh2_program):
        parser.error('invalid size for the SH-2 boot image')

    rom = bytearray(md_start.ljust(sh2_offset, b'\0'))
    rom[IPL_OFFSET:IPL_OFFSET + IPL_SIZE] = ipl
    rom.extend(sh2_program)
    rom.extend(bytes(-len(rom) % 8192))
    if len(rom) > 4 * 1024 * 1024:
        parser.error('ROM exceeds the unbanked 32X cartridge window')

    pack_into('>16s8I', rom, 0x3c0, b'JUMPYBALL'.ljust(16, b' '), 0,
              sh2_offset, 0, symbols['mars_load_size'], symbols['mars_master'],
              symbols['mars_slave'], symbols['mars_vectors'], symbols['mars_vectors'])
    pack_into('>I', rom, 0x1a4, len(rom) - 1)
    checksum = sum(word for (word,) in iter_unpack('>H', memoryview(rom)[0x200:]))
    pack_into('>H', rom, 0x18e, checksum & 0xffff)
    args.out.write_bytes(rom)


if __name__ == '__main__':
    main()

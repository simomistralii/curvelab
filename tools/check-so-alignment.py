#!/usr/bin/env python3
"""Report the page alignment of every native library in an APK or AAR.

Android devices are moving to 16 KB memory pages. A library whose LOAD
segments are aligned to 4 KB cannot be mapped on such a device, and the app
crashes when it loads. This reads the ELF program headers of each .so inside
the archive and prints the alignment it finds, then fails if any library is
below the required one.

Usage: check-so-alignment.py <archive.apk|archive.aar> [--require 16384]
"""
import struct
import sys
import zipfile


def load_aligns(b: bytes):
    """The p_align of every PT_LOAD segment, 32-bit and 64-bit ELF alike."""
    if b[:4] != b'\x7fELF':
        return None
    bits = 64 if b[4] == 2 else 32
    little = b[5] == 1
    e = '<' if little else '>'
    if bits == 64:
        phoff = struct.unpack_from(e + 'Q', b, 0x20)[0]
        phentsize, phnum = struct.unpack_from(e + 'HH', b, 0x36)
        align_at, type_at = 48, 0
    else:
        phoff = struct.unpack_from(e + 'I', b, 0x1c)[0]
        phentsize, phnum = struct.unpack_from(e + 'HH', b, 0x2a)
        align_at, type_at = 28, 0
    out = []
    for i in range(phnum):
        o = phoff + i * phentsize
        if o + phentsize > len(b):
            break
        ptype = struct.unpack_from(e + 'I', b, o + type_at)[0]
        if ptype == 1:  # PT_LOAD
            if bits == 64:
                out.append(struct.unpack_from(e + 'Q', b, o + align_at)[0])
            else:
                out.append(struct.unpack_from(e + 'I', b, o + align_at)[0])
    return out


def main():
    args = [a for a in sys.argv[1:]]
    required = 16384
    if '--require' in args:
        i = args.index('--require')
        required = int(args[i + 1])
        del args[i:i + 2]
    if not args:
        print(__doc__)
        return 2
    path = args[0]

    z = zipfile.ZipFile(path)
    sos = sorted(n for n in z.namelist() if n.endswith('.so'))
    if not sos:
        print(f"{path}: no native library inside")
        return 0

    width = max(len(n) for n in sos)
    bad = []
    for n in sos:
        aligns = load_aligns(z.read(n))
        if aligns is None:
            print(f"{n:<{width}}  not an ELF file")
            continue
        worst = min(aligns)
        mark = 'ok' if worst >= required else 'TOO SMALL'
        pretty = ', '.join(sorted({hex(a) for a in aligns}))
        print(f"{n:<{width}}  LOAD align {pretty}  ({worst // 1024} KB)  {mark}")
        if worst < required:
            bad.append((n, worst))

    print()
    if bad:
        for n, worst in bad:
            print(f"::error::{n} is aligned to {worst // 1024} KB, "
                  f"below the {required // 1024} KB a 16 KB-page device needs")
        return 1
    print(f"every library is aligned to at least {required // 1024} KB")
    return 0


if __name__ == '__main__':
    sys.exit(main())

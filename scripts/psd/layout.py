"""Checks every part of a PSD file against Adobe's published layout
("Photoshop File Formats Specification"): signatures, lengths, padding, and
that each part ends exactly where the next begins. Shares no code with
Photogon."""

import struct

MODES = {0: 1, 1: 1, 2: 1, 3: 3, 4: 4, 7: 1, 8: 1, 9: 3}
BLENDS = """pass norm diss dark mul  idiv lbrn dkCl lite scrn div  lddg lgCl over sLit hLit
vLit lLit pLit hMix diff smud fsub fdiv hue  sat  colr lum """
# Blocks of layers and of the whole file that the specification names, and
# those Photoshop is known to write besides.
KNOWN = """SoCo GdFl PtFl brit levl curv expA vibA hue  hue2 blnc blwh phfl mixr clrL nvrt post thrs grdm
selc lrFX tySh luni lyid lfx2 Patt Pat2 Pat3 Anno clbl infx knko lspf lclr fxrp lsct brst vmsk vsms ffxi lnsr
shpa shmd lyvr tsly lmgm vmgm iOpa plLd lnkD lnk2 lnk3 lnkE PlLd SoLd SoLE vscg vstk vogk CgEd Mt16 Mt32 Mtrn
Lr16 Lr32 Layr LMsk FMsk cinf FEid FXid PxSD pths anFX extn artb artd abdd lfxs lmfx vowv TySh Txt2 Alph
nMsk rplc cust pxSc extd CAI  GenI OCIO sn2P TlpD"""
LONG = {b"LMsk", b"Lr16", b"Lr32", b"Layr", b"Mt16", b"Mt32", b"Mtrn", b"Alph", b"FMsk", b"lnk2", b"FEid", b"FXid", b"PxSD"}


def names(text):
    text = text.replace("\n", " ")
    return {text[i : i + 4].encode() for i in range(0, len(text) - 3, 5)}


class Layout:
    def __init__(self, data):
        self.b, self.wrong, self.notes = data, [], []
        self.at = 0

    def bad(self, what):
        self.wrong.append(what)

    def take(self, form):
        size = struct.calcsize(">" + form)
        if self.at + size > len(self.b):
            raise EOFError(f"ends early at {self.at}")
        out = struct.unpack(">" + form, self.b[self.at : self.at + size])
        self.at += size
        return out if len(out) > 1 else out[0]

    def check(self):
        try:
            self.parts()
        except (EOFError, struct.error) as e:
            self.bad(f"cut short: {e}")
        return self.wrong

    def parts(self):
        magic, version, spare, channels, h, w, bits, mode = self.take("4sH6sHIIHH")
        self.wide = version == 2
        self.bits, self.mode = bits, mode
        if magic != b"8BPS" or version not in (1, 2) or any(spare):
            self.bad("header")
        if not 1 <= channels <= 56 or bits not in (1, 8, 16, 32) or mode not in MODES:
            self.bad(f"header values: {channels} channels, {bits} bits, mode {mode}")
        if channels < MODES.get(mode, 1):
            self.bad("too few channels for the mode")
        table = self.take("I")
        if (table != 0) != (mode in (2, 8) or bits == 32):
            self.notes.append(f"color mode data of {table} bytes")
        self.at += table
        end = self.take("I") + self.at
        while self.at < end:
            self.resource(end)
        end = self.take("Q" if self.wide else "I") + self.at
        self.layers_and_masks(end)
        if self.at != end:
            self.bad(f"layer and mask section ends {self.at - end} bytes off")
            self.at = end
        self.picture(channels, h, w, bits)

    def resource(self, end):
        magic, number, size = self.take("4sHB")
        if magic != b"8BIM":
            self.bad(f"resource {number} signed {magic}")
        self.at += size + (1 - size % 2)
        length = self.take("I")
        self.at += length + length % 2
        if self.at > end:
            self.bad(f"resource {number} runs over")

    def layers_and_masks(self, end):
        length = self.take("Q" if self.wide else "I")
        stop = self.at + length
        if length % 2:
            self.bad("layer info of an odd length")
        if length:
            self.layer_info(stop)
        self.at = stop
        if self.at < end:
            size = self.take("I")
            self.at += size
        while self.at + 12 <= end:
            key, start, size = self.block("whole file")
            if key in (b"Lr16", b"Lr32", b"Layr"):
                stop, self.at = self.at, start
                self.layer_info(start + size)
                self.at = stop
        self.at = end if 0 <= end - self.at < 4 else self.at

    def block(self, where):
        magic, key = self.take("4s4s")
        if magic not in (b"8BIM", b"8B64"):
            self.bad(f"{where}: block {key} signed {magic}")
            raise EOFError("lost the blocks")
        if key not in names(KNOWN):
            self.bad(f"{where}: unknown block {key}")
        size = self.take("Q" if self.wide and key in LONG else "I")
        start = self.at
        # Blocks of the whole file are filled up to four bytes, those of a
        # layer to two or four, sometimes inside their length.
        self.at += size + (-size % 4 if where == "whole file" else size % 2)
        return key, start, size

    def layer_info(self, stop):
        count = abs(self.take("h"))
        layers = [self.record(i) for i in range(count)]
        depth = 0
        for name, channels, box, divider in layers:
            depth += {3: 1, 1: -1, 2: -1}.get(divider, 0)
            if depth < 0:
                self.bad(f"{name}: a group ends that was not begun")
            for number, size in channels:
                start = self.at
                packing = self.take("H")
                if packing > 3:
                    self.bad(f"{name}: packing {packing}")
                if packing == 1 and number >= -1:
                    self.rows(name, box, size)
                self.at = start + size
        if depth:
            self.bad("a group has no end")
        if not 0 <= stop - self.at < 4:
            self.bad(f"channel data ends {stop - self.at} bytes before the layer info")

    def rows(self, name, box, size):
        rows = box[2] - box[0]
        form = "I" if self.wide else "H"
        lengths = struct.unpack(f">{rows}{form}", self.b[self.at : self.at + rows * struct.calcsize(form)])
        if 2 + rows * struct.calcsize(form) + sum(lengths) != size:
            self.bad(f"{name}: packed rows do not fill their channel")

    def record(self, i):
        box = self.take("iiii")
        channels = [self.take("hQ" if self.wide else "hI") for _ in range(self.take("H"))]
        magic, blend, _opacity, clipping, _flags, _fill = self.take("4s4sBBBB")
        name = f"layer {i}"
        if magic != b"8BIM" or blend not in names(BLENDS) or clipping > 1:
            self.bad(f"{name}: record {magic} {blend} {clipping}")
        if box[2] < box[0] or box[3] < box[1]:
            self.bad(f"{name}: box {box}")
        end = self.take("I") + self.at
        mask = self.take("I")
        if mask not in (0, 20) and mask < 36:
            self.notes.append(f"{name}: mask data of {mask} bytes")
        self.at += mask
        ranges = self.take("I")
        if ranges % 8:
            self.bad(f"{name}: blending ranges of {ranges} bytes")
        self.at += ranges
        size = self.take("B")
        name = f"{name} {self.b[self.at : self.at + size].decode('mac_roman')!r}"
        self.at += size + (-(size + 1) % 4)
        divider = 0
        while self.at < end:
            key, start, _size = self.block(name)
            if key == b"lsct":
                divider = struct.unpack(">I", self.b[start : start + 4])[0]
        if self.at != end:
            self.bad(f"{name}: extra data ends {self.at - end} bytes off")
            self.at = end
        return name, channels, box, divider

    def picture(self, channels, h, w, bits):
        packing, row = self.take("H"), (w * bits + 7) // 8
        rows = channels * h
        if packing == 0:
            size = rows * row
        elif packing == 1:
            form = "I" if self.wide else "H"
            table = self.take(f"{rows}{form}")
            size = sum(table) if rows > 1 else table
        else:
            self.bad(f"flattened picture packed as {packing}")
            return
        if len(self.b) - self.at != size:
            self.bad(f"flattened picture: {len(self.b) - self.at} bytes for {size}")

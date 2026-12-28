#!/usr/bin/env python3
"""Write the independently authored .xlsx fixtures of tests/excel_tables.rs.

The workbooks are assembled by hand so that each ZIP and DEFLATE form the
reader accepts appears: stored members, stored blocks, fixed Huffman codes
and dynamic Huffman codes. Run from the repository root.
"""

import struct
import zlib
from pathlib import Path

DATA = Path(__file__).parent
NS = "http://schemas.openxmlformats.org/spreadsheetml/2006/main"
REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships"


def deflate(data, level=9, strategy=zlib.Z_DEFAULT_STRATEGY):
    stream = zlib.compressobj(level, zlib.DEFLATED, -15, 8, strategy)
    return stream.compress(data) + stream.flush()


def write_zip(path, parts):
    out, directory = bytearray(), bytearray()
    for name, text, pack in parts:
        data = text.encode()
        method, body = (0, data) if pack is None else (8, pack(data))
        common = struct.pack(
            "<HHHIIIHH", 0, method, 0, zlib.crc32(data), len(body), len(data), len(name), 0
        )
        directory += b"PK\x01\x02" + struct.pack("<HH", 20, 20) + common[:2]
        directory += common[2:4] + struct.pack("<H", 0) + common[4:] 
        directory += struct.pack("<HHHII", 0, 0, 0, 0, len(out)) + name.encode()
        out += b"PK\x03\x04" + struct.pack("<H", 20) + common[:4] + struct.pack("<H", 0)
        out += common[4:] + name.encode() + body
    end = struct.pack(
        "<4sHHHHIIH", b"PK\x05\x06", 0, 0, len(parts), len(parts), len(directory), len(out), 0
    )
    path.write_bytes(bytes(out + directory + end))


def workbook(sheets):
    entries = "".join(
        f'<sheet name="{name}" sheetId="{i}" r:id="rId{i}"/>' for i, name in enumerate(sheets, 1)
    )
    return f'<?xml version="1.0"?><workbook xmlns="{NS}" xmlns:r="{REL}"><sheets>{entries}</sheets></workbook>'


def relations(count):
    entries = "".join(
        f'<Relationship Id="rId{i}" Target="worksheets/sheet{i}.xml"/>' for i in range(1, count + 1)
    )
    return f'<?xml version="1.0"?><Relationships>{entries}</Relationships>'


def column(index):
    letters = ""
    index += 1
    while index:
        index, rest = divmod(index - 1, 26)
        letters = chr(ord("A") + rest) + letters
    return letters


def sheet(rows):
    """rows: {row number: [cell XML without the reference, or None]}"""
    body = ""
    for number, cells in rows.items():
        body += f'<row r="{number}">'
        for index, cell in enumerate(cells):
            if cell is not None:
                body += f'<c r="{column(index)}{number}" {cell[0]}>{cell[1]}</c>'
        body += "</row>"
    return f'<?xml version="1.0"?><worksheet xmlns="{NS}"><sheetData>{body}</sheetData></worksheet>'


def number(value):
    return ("", f"<v>{value}</v>")


def inline(text):
    return ('t="inlineStr"', f"<is><t>{text}</t></is>")


def shared_workbook(path, pack):
    """Shared strings, a formula, a Boolean, gaps and two sheets."""
    strings = ["regs", "name", "width", "ctrl", "stat", "note", "a &amp; b &lt;c&gt; &#x41;"]

    def s(text):
        return ('t="s"', f"<v>{strings.index(text)}</v>")

    table = "".join(f"<si><t>{text}</t></si>" for text in strings[:-1])
    # A rich-text item with a phonetic run, which is not part of the text.
    table += f"<si><r><t>{strings[-1]}</t></r><rPh sb=\"0\" eb=\"1\"><t>no</t></rPh></si>"
    first = {
        1: [s("regs")],
        2: [s("name"), s("width"), s("note")],
        3: [s("ctrl"), number(8), s("a &amp; b &lt;c&gt; &#x41;")],
        4: [s("stat"), ("", "<f>2+2</f><v>4</v>")],
        # Row 5 is absent: it ends the table.
        6: [inline("flags")],
        7: [inline("name"), inline("on")],
        8: [("t=\"str\"", "<v>irq</v>"), ('t="b"', "<v>1</v>")],
    }
    second = {1: [inline("big")], 2: [inline("index"), inline("value")]}
    for i in range(400):
        second[i + 3] = [number(i), number((i * 37) % 101)]
    write_zip(
        path,
        [
            ("xl/workbook.xml", workbook(["Sheet1", "Big data"]), pack),
            ("xl/_rels/workbook.xml.rels", relations(2), pack),
            ("xl/sharedStrings.xml", f'<sst xmlns="{NS}">{table}</sst>', pack),
            ("xl/worksheets/sheet1.xml", sheet(first), pack),
            ("xl/worksheets/sheet2.xml", sheet(second), pack),
        ],
    )


if __name__ == "__main__":
    shared_workbook(DATA / "regs.xlsx", deflate)
    shared_workbook(DATA / "regs-stored.xlsx", None)
    shared_workbook(DATA / "regs-blocks.xlsx", lambda data: deflate(data, level=0))
    shared_workbook(DATA / "regs-fixed.xlsx", lambda data: deflate(data, strategy=zlib.Z_FIXED))

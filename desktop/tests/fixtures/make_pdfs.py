#!/usr/bin/env python3
"""Writes the two tiny PDFs of the pdf_import tests (no dependencies).

    python3 desktop/tests/fixtures/make_pdfs.py

notes.pdf: one page with two lines of Helvetica text.
blank.pdf: one page without any content stream (a PDF with no text, like a scan).
"""
import os

HERE = os.path.dirname(os.path.abspath(__file__))


def pdf(objects):
    out = bytearray(b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n")
    offsets = []
    for i, body in enumerate(objects, start=1):
        offsets.append(len(out))
        out += b"%d 0 obj\n" % i + body + b"\nendobj\n"
    xref = len(out)
    out += b"xref\n0 %d\n0000000000 65535 f \n" % (len(objects) + 1)
    for off in offsets:
        out += b"%010d 00000 n \n" % off
    out += b"trailer\n<< /Size %d /Root 1 0 R >>\nstartxref\n%d\n%%%%EOF\n" % (
        len(objects) + 1,
        xref,
    )
    return bytes(out)


def text_pdf():
    stream = (
        b"BT /F1 14 Tf 72 720 Td (Ohm's law: the current is the voltage divided by the resistance.) Tj "
        b"0 -20 Td (I = U / R) Tj ET"
    )
    return pdf(
        [
            b"<< /Type /Catalog /Pages 2 0 R >>",
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R "
            b"/Resources << /Font << /F1 5 0 R >> >> >>",
            b"<< /Length %d >>\nstream\n" % len(stream) + stream + b"\nendstream",
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
        ]
    )


def blank_pdf():
    return pdf(
        [
            b"<< /Type /Catalog /Pages 2 0 R >>",
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>",
        ]
    )


if __name__ == "__main__":
    for name, data in (("notes.pdf", text_pdf()), ("blank.pdf", blank_pdf())):
        with open(os.path.join(HERE, name), "wb") as f:
            f.write(data)

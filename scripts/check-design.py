#!/usr/bin/env python3
"""check-design.py - mechanical guardrails for the DESIGN-* skills.

Usage:
    python check-design.py page.html [more.css ...]
    python check-design.py --quiet page.html

ERROR (fails the build):
  no-token-system      >8 colour literals in one file - the page invents its own palette
  radius-over-20       border-radius above 20px (hard ceiling in DESIGN-TOKENS.md)
  glass-on-data        backdrop-filter / blur on a table, list, log, chart or data grid
  font-size-too-small  font-size below 11px
  img-without-alt      <img> missing alt
WARN (printed only):
  hardcoded-color      #hex / rgb() / hsl() outside design-tokens.css
  bare-duration        transition/animation with a literal time instead of --dur-*
  zindex-literal       z-index above 1000 instead of --z-*
  no-dark-theme        html without data-theme / prefers-color-scheme
Exit code: 1 if any ERROR, else 0.
"""
import os
import re
import sys

TOKEN_FILES = {"design-tokens.css"}
HEX = re.compile(r"#(?:[0-9a-fA-F]{8}|[0-9a-fA-F]{6}|[0-9a-fA-F]{3,4})\b")
RGB = re.compile(r"\b(?:rgba?|hsla?)\(\s*[0-9.%]")
RADIUS = re.compile(r"border-radius\s*:\s*([^;}\"']+)")
ZIDX = re.compile(r"z-index\s*:\s*(-?\d+)")
FSIZE = re.compile(r"font-size\s*:\s*([\d.]+)px")
GLASS = re.compile(r"backdrop-filter|blur\(", re.I)
DATA_SEL = re.compile(
    r"(table|tbl|thead|tbody|tfoot|\btr\b|log|list-?view|data-?grid|chart)", re.I
)
DURATION = re.compile(r"(transition|animation)[^;{}\n]*?(?<![\w-])(\d*\.?\d+)(m?s)\b")
IMG = re.compile(r"<img\b[^>]*>", re.I)
ALT = re.compile(r"\balt\s*=", re.I)
THEME_HINT = re.compile(r"data-theme|prefers-color-scheme", re.I)

findings = []  # (path, line, severity, code, message)


def add(path, line, sev, code, msg):
    findings.append((path, line, sev, code, msg))


def scan_css(path, text, start_line):
    """Track the selector that opens each rule; flag glass on data containers."""
    selector, sel_line = "", start_line
    for idx, raw in enumerate(text.splitlines()):
        line = raw.strip()
        if not line:
            continue
        if "{" in line and not line.startswith("@"):
            selector = line.split("{", 1)[0].strip()
            sel_line = start_line + idx
        if GLASS.search(line) and selector and DATA_SEL.search(selector):
            add(path, sel_line, "ERROR", "glass-on-data",
                "glass/blur applied to a data selector: " + selector[:60])


def style_blocks(html):
    """(start_line, css) for every <style> block, so findings point at real lines."""
    blocks = []
    for m in re.finditer(r"<style[^>]*>(.*?)</style>", html, re.S | re.I):
        blocks.append((html[: m.start()].count("\n") + 1, m.group(1)))
    return blocks


def check_file(path):
    try:
        text = open(path, encoding="utf-8", errors="replace").read()
    except OSError as exc:
        add(path, 0, "ERROR", "read-failed", str(exc))
        return

    is_token = os.path.basename(path) in TOKEN_FILES
    lines = text.splitlines()
    blocks = [(1, text)] if path.lower().endswith(".css") else style_blocks(text)

    if not is_token:
        literal_count = 0
        for i, line in enumerate(lines, 1):
            hits = HEX.findall(line) + RGB.findall(line)
            if hits:
                literal_count += len(hits)
                add(path, i, "WARN", "hardcoded-color",
                    "colour literal outside design-tokens.css: " + ", ".join(hits[:3]))
        if literal_count > 8:
            add(path, 0, "ERROR", "no-token-system",
                "%d colour literals - use design-tokens.css, not a private palette" % literal_count)

    for i, line in enumerate(lines, 1):
        m = RADIUS.search(line)
        if m:
            for val in re.findall(r"([\d.]+)px", m.group(1)):
                v = float(val)
                if v > 20 and v not in (999.0, 9999.0):
                    add(path, i, "ERROR", "radius-over-20",
                        "border-radius %spx > 20px ceiling" % val)
        m = FSIZE.search(line)
        if m and float(m.group(1)) < 11:
            add(path, i, "ERROR", "font-size-too-small", "font-size %spx < 11px" % m.group(1))
        m = ZIDX.search(line)
        if m and int(m.group(1)) > 1000 and "var(--z" not in line:
            add(path, i, "WARN", "zindex-literal", "z-index %s - use --z-*" % m.group(1))
        if DURATION.search(line) and "var(--dur" not in line:
            add(path, i, "WARN", "bare-duration", "literal duration - use --dur-1..4")

    for i, line in enumerate(lines, 1):
        for tag in IMG.findall(line):
            if not ALT.search(tag):
                add(path, i, "ERROR", "img-without-alt", tag[:60])

    if path.lower().endswith((".html", ".htm")) and not THEME_HINT.search(text):
        add(path, 1, "WARN", "no-dark-theme", "no data-theme / prefers-color-scheme - dark theme missing")

    for start, css in blocks:
        scan_css(path, css, start)


def main(argv):
    quiet = "--quiet" in argv
    files = [a for a in argv if not a.startswith("-")]
    if not files:
        print("usage: python check-design.py file.html [file.css ...]", file=sys.stderr)
        return 2
    for f in files:
        check_file(f)

    findings.sort(key=lambda f: (f[0], f[1], 0 if f[2] == "ERROR" else 1))
    for path, line, sev, code, msg in findings:
        loc = "%s:%d" % (path, line) if line else path
        print("%s: %-5s %-22s %s" % (loc, sev, code, msg))

    errs = sum(1 for f in findings if f[2] == "ERROR")
    warns = len(findings) - errs
    if not quiet or errs:
        print("\n%d error(s), %d warning(s) across %d file(s)" % (errs, warns, len(files)))
    return 1 if errs else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
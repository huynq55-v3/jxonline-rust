#!/usr/bin/env python3
"""Chuyển cú pháp Lua 4 sang Lua 5.4; mặc định chỉ kiểm tra.

    python3 scripts/chuyen_lua4.py --kiem-tra --bao-cao /tmp/bao-cao.json data
    python3 scripts/chuyen_lua4.py --ghi duong/dan/file.lua

Cần luac5.4 thuần. Chế độ ghi chỉ sửa file qua được kiểm tra cú pháp.
Kiểm tra cú pháp không bảo đảm tương đương hành vi. Hãy xem diff trước khi dùng.
"""
import argparse
import json
import re
import shutil
import subprocess
import tempfile
from pathlib import Path

# Đọc byte qua latin-1 để giữ nguyên bảng mã và kiểu xuống dòng của file.
TOKEN = re.compile(r"""--\[(?P<ce>=*)\[.*?\](?P=ce)\]|--[^\r\n]*|/\*.*?\*/|\[(?P<se>=*)\[.*?\](?P=se)\]|"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|[A-Za-z_][A-Za-z_0-9]*|\d+(?:\.\d+)?|\s+|\.\.\.|\.\.|.""", re.S)
IDENT = re.compile(r"[A-Za-z_][A-Za-z_0-9]*\Z")
LIB = {
    "strfind": "string.find", "strsub": "string.sub", "strlen": "string.len",
    "strlower": "string.lower", "strupper": "string.upper", "gsub": "string.gsub",
    "format": "string.format", "tinsert": "table.insert", "tremove": "table.remove",
    "sort": "table.sort", "unpack": "table.unpack", "mod": "math.fmod",
    "floor": "math.floor", "ceil": "math.ceil", "abs": "math.abs",
    "random": "math.random", "date": "os.date",
}
HELPERS = {
    "getn": "function(t) return t and (t.n or #t) or 0 end",
    "getglobal": "function(n) return _G[n] end",
    "call": "function(f, t) t = t or {}; return f(table.unpack(t, 1, t.n or #t)) end",
}
KEYWORDS = set("and break do else elseif end false for function goto if in local nil not or repeat return then true until while".split())


def fix_string(token):
    """Giữ dấu gạch chéo của đường dẫn khi Lua 5.4 không nhận escape."""
    if len(token) < 2 or token[:1] not in ("'", '"') or token[-1] != token[0]:
        return token
    out = [token[0]]
    i = 1
    while i < len(token) - 1:
        c = token[i]
        if c == "\\" and i + 1 < len(token) - 1:
            nxt = token[i + 1]
            if nxt in "abfnrtvzxu0123456789\\'\"\r\n":
                out.extend((c, nxt))
            else:
                out.extend(("\\", "\\", nxt))
            i += 2
        elif c == "\n":
            out.extend(("\\", "\n"))
            i += 1
        else:
            out.append(c)
            i += 1
    return "".join(out) + token[-1]


def convert(source):
    # Giữ BOM ở đầu file, trước các helper được thêm vào.
    if source.startswith("\xef\xbb\xbf"):
        return "\xef\xbb\xbf" + convert(source[3:])
    tokens = [m.group() for m in TOKEN.finditer(source)]
    significant = [i for i, t in enumerate(tokens)
                   if not t.isspace() and not t.startswith(("--", "/*"))]
    words = [tokens[i] for i in significant]
    n = len(words)
    before = {}
    scopes = [set()]
    blocks = []
    functions = []
    signature_ends = set()
    replacements = {}
    helpers = {}
    identifiers = set(words)

    def helper(name):
        if name not in helpers:
            candidate = "__jx_lua4_" + name
            while candidate in identifiers:
                candidate += "_"
            identifiers.add(candidate)
            helpers[name] = candidate
        return helpers[name]
    for i, token in enumerate(tokens):
        if token[:1] in ("'", '"'):
            replacements[i] = fix_string(token)
        if token.startswith("/*") and token.endswith("*/"):
            body = token[2:-2]
            eq = ""
            while f"]{eq}]" in body:
                eq += "="
            replacements[i] = f"--[{eq}[{body}]{eq}]"

    def word(j):
        return words[j] if 0 <= j < n else ""

    def declared(name):
        return any(name in scope for scope in reversed(scopes))

    def bind(name):
        if IDENT.fullmatch(name):
            scopes[-1].add(name)

    def open_scope(kind):
        blocks.append(kind)
        scopes.append(set())

    def close_scope():
        if blocks:
            kind = blocks.pop()
            scopes.pop()
            if kind == "function" and functions:
                functions.pop()
            return kind
        return ""

    # Theo dõi phạm vi khai báo; giữ nguyên chuỗi và chú thích.
    for j, t in enumerate(words):
        i = significant[j]
        prev, nxt = word(j - 1), word(j + 1)
        if t == "local":
            k = j + 1
            if word(k) == "function":
                bind(word(k + 1))
            else:
                while IDENT.fullmatch(word(k)):
                    bind(word(k))
                    if word(k + 1) != ",":
                        break
                    k += 2
        if t == "function":
            open_scope("function")
            k = j + 1
            while k < n and word(k) != "(" and word(k) not in ("end", ";"):
                k += 1
            params = []
            p = k + 1
            while p < n and word(p) != ")":
                params.append(word(p))
                if IDENT.fullmatch(word(p)):
                    bind(word(p))
                p += 1
            functions.append((len(scopes) - 1, "..." in params, p))
            signature_ends.add(p)
        elif t in ("then", "do", "repeat"):
            open_scope(t)
            if t == "do":
                k = j - 1
                while k >= 0 and word(k) not in ("for", "while", "do", "end", "then", ";"):
                    k -= 1
                if word(k) == "for":
                    p = k + 1
                    while IDENT.fullmatch(word(p)) and word(p) != "in":
                        bind(word(p))
                        if word(p + 1) != ",":
                            break
                        p += 2
        elif t in ("elseif", "else"):
            if blocks and blocks[-1] == "then":
                close_scope()
            if t == "else":
                open_scope("then")
        elif t in ("end", "until"):
            close_scope()

        if t == "in":
            # Chỉ bọc đường dẫn bảng, giữ nguyên iterator, lời gọi và danh sách nhiều giá trị.
            k = j - 1
            while k >= 0 and word(k) not in ("for", "do", "end", "then", ";"):
                k -= 1
            if word(k) == "for":
                start = j + 1 + int(nxt == "%")
                end = start
                if IDENT.fullmatch(word(start)) and word(start) not in ("next", "pairs", "ipairs"):
                    end += 1
                    while True:
                        if word(end) == "." and IDENT.fullmatch(word(end + 1)):
                            end += 2
                        elif word(end) == "[":
                            depth = 1
                            end += 1
                            while end < n and depth:
                                depth += int(word(end) == "[") - int(word(end) == "]")
                                end += 1
                            if depth:
                                break
                        else:
                            break
                    if word(end) == "do":
                        if nxt == "%":
                            replacements[significant[j + 1]] = ""
                        first, last = significant[start], significant[end - 1]
                        replacements[first] = "pairs(" + word(start)
                        before[last] = before.get(last, "") + ")"

        if t == "%" and IDENT.fullmatch(nxt) and significant[j + 1] == i + 1:
            new_line = j > 0 and "\n" in "".join(tokens[significant[j - 1] + 1:i])
            ends_expr = (bool(IDENT.fullmatch(prev)) and prev not in KEYWORDS
                         or prev in (")", "]", "}") or prev[:1].isdigit()
                         or prev.startswith(("'", '"')) or (prev.startswith("[") and len(prev) > 1))
            if not ends_expr or new_line or j - 1 in signature_ends:
                replacements[i] = ""
        if (t in LIB or t in HELPERS) and nxt == "(" and prev not in (".", ":", "function") and not declared(t):
            replacements[i] = helper(t) if t in HELPERS else LIB[t]
        if t == "arg" and prev not in (".", ":") and functions:
            depth, vararg, close = functions[-1]
            if vararg and "arg" not in scopes[depth]:
                insert_at = significant[close]
                before[insert_at] = (before.get(insert_at, "") +
                    " local arg = {...}; arg.n = select('#', ...); ")
                scopes[depth].add("arg")

    result = "".join(replacements.get(i, t) + before.get(i, "") for i, t in enumerate(tokens))
    if helpers:
        newline = "\r\n" if "\r\n" in source else "\n"
        prefix = "".join(f"local {alias} = {HELPERS[name]}{newline}" for name, alias in helpers.items())
        if result.startswith("#!"):
            line, sep, rest = result.partition("\n")
            return line + (sep or newline) + prefix + rest
        return prefix + result
    return result


def check(source, luac):
    result = subprocess.run([luac, "-p", "-"], input=source.encode("latin-1"),
                            capture_output=True, check=False)
    return result.stderr.decode("utf-8", "replace").strip() if result.returncode else None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--kiem-tra", action="store_true")
    mode.add_argument("--ghi", action="store_true")
    parser.add_argument("--luac", default="luac5.4", help="đường dẫn luac Lua 5.4")
    parser.add_argument("--bao-cao", type=Path, help="lưu báo cáo JSON")
    parser.add_argument("paths", nargs="*", type=Path, default=[Path("data")])
    args = parser.parse_args()
    luac = shutil.which(args.luac)
    if not luac:
        parser.error("không tìm thấy luac 5.4")
    version = subprocess.run([luac, "-v"], capture_output=True, text=True)
    if "Lua 5.4" not in version.stdout + version.stderr:
        parser.error("cần luac Lua 5.4 thuần")
    files = set()
    for path in args.paths:
        if not path.exists():
            parser.error(f"không tìm thấy: {path}")
        files.update(path.rglob("*.lua") if path.is_dir() else [path])
    report = {"tong": 0, "can_chuyen": 0, "da_ghi": 0, "loi": []}
    for path in sorted(files):
        raw = path.read_bytes()
        source = raw.decode("latin-1")
        converted = convert(source)
        report["tong"] += 1
        changed = converted != source
        report["can_chuyen"] += int(changed)
        error = check(converted, luac)
        if error:
            report["loi"].append({"file": str(path), "loi": error})
        elif args.ghi and changed:
            # Chỉ ghi khi cú pháp hợp lệ.
            path.write_bytes(converted.encode("latin-1"))
            report["da_ghi"] += 1
    if args.bao_cao:
        args.bao_cao.write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")
    print(f"Tổng: {report['tong']}; cần chuyển: {report['can_chuyen']}; "
          f"đã ghi: {report['da_ghi']}; lỗi cú pháp: {len(report['loi'])}")
    for error in report["loi"]:
        print(f"{error['file']}: {error['loi']}")
    return int(bool(report["loi"]))


if __name__ == "__main__":
    raise SystemExit(main())

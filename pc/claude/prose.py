"""What of Claude's answer is worth hearing: the sentences. No code, tables,
diffs or logs, and nothing that looks like a secret."""
import re

SECRETS = [
    (re.compile(r"-----BEGIN [A-Z ]*PRIVATE KEY-----.*?(-----END [A-Z ]*PRIVATE KEY-----|\Z)", re.S), "[khoá riêng]"),
    (re.compile(r"\b(sk-[\w-]{16,}|gh[pousr]_\w{20,}|github_pat_\w{20,}|xox[a-z]-[\w-]{10,}|AKIA[0-9A-Z]{16}|AIza[\w-]{30,}|eyJ[\w-]{10,}\.[\w-]{10,}[\w.-]*)"), "[đã ẩn]"),
    (re.compile(r"(?i)\b(pass(?:word|wd|phrase)?|mật khẩu|psk|secret|token|api[_-]?key|authorization)(\"?\s*[:=]\s*\"?(?:bearer\s+)?)[^\s\"',;]{4,}"), r"\1\2[đã ẩn]"),
    # one long word with letters and digits: a key, a hash
    (re.compile(r"\b(?=[\w+=-]*\d)(?=[\w+=-]*[A-Za-z])[\w+=-]{32,}"), "[mã dài]"),
]


def redact(s):
    for r, to in SECRETS:
        s = r.sub(to, s)
    return s


SUMMARY = re.compile(r"^\s*(?:\*\*)?NÓI:(?:\*\*)?\s*(.+)$", re.M)


def split(text):
    """(what to say first, the whole answer in sentences)"""
    said = SUMMARY.findall(text)
    body = clean(SUMMARY.sub("", text))
    first = clean(said[-1]) if said else ""
    if not first:
        # no summary line: the first sentences
        parts = re.split(r"(?<=[.!?…])\s+", body.replace("\n", " "))
        for p in parts:
            if first and len(first) + len(p) > 260:
                break
            first = (first + " " + p).strip()
        first = first[:400]
    return redact(first), redact(body)


def clean(text):
    t = re.sub(r"```.*?(```|\Z)", "\n", text, flags=re.S)
    t = re.sub(r"<!--.*?-->|</?[a-zA-Z][^>\n]*>", "", t, flags=re.S)
    out = []
    for line in t.split("\n"):
        s = line.strip()
        if s.startswith("|") or re.fullmatch(r"[-=*_\s|:]{3,}", s):
            continue
        # output, diffs: indented by four, or a prompt
        if re.match(r"^( {4}|\t)(?![-*\d])", line) or re.match(r"^(\$|>>>|@@|\+\+\+|---) ", s):
            continue
        s = re.sub(r"^#{1,6}\s+|^>\s?", "", s)
        s = re.sub(r"^[-*+]\s+(\[[ xX]\]\s+)?", "", s)
        s = re.sub(r"!?\[([^\]]*)\]\([^)]*\)", r"\1", s)
        s = re.sub(r"https?://\S+", "đường dẫn", s)
        # a path is heard as its last name
        s = re.sub(r"(?<![\w/])[~.]?(?:/[\w.@+-]+)+/([\w.@+-]+)", r"\1", s)
        s = re.sub(r"\*\*([^*]+)\*\*|__([^_]+)__", lambda m: m.group(1) or m.group(2), s)
        s = re.sub(r"(?<!\w)[*_]([^*_\n]+)[*_](?!\w)", r"\1", s)
        s = s.replace("`", "")
        out.append(s)
    return re.sub(r"\n{2,}", "\n", "\n".join(out)).strip()

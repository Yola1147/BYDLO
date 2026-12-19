"""Check repository Markdown links and GitHub heading fragments without network access."""

import posixpath
import re
import subprocess
from pathlib import Path
from urllib.parse import unquote, urlsplit

files = set(subprocess.check_output(["git", "ls-files", "-z"]).decode().split("\0")) - {""}
targets = files | {parent.as_posix() for name in files for parent in Path(name).parents}
docs = {}
anchors = {}
for name in sorted(files):
    if not name.endswith(".md"):
        continue
    text = Path(name).read_text(encoding="utf-8")
    docs[name] = re.sub(r"(?ms)^```.*?^```\s*$", "", text)
    anchors[name] = set()
    for title in re.findall(r"^#{1,6} +(.+)$", docs[name], re.M):
        slug = re.sub(r"[^\w -]", "", title.strip().lower()).replace(" ", "-")
        anchor = slug
        suffix = 0
        while anchor in anchors[name]:
            suffix += 1
            anchor = f"{slug}-{suffix}"
        anchors[name].add(anchor)

# Inline links, images, reference definitions and HTML used by the README headers.
link = re.compile(r"""(?:\]\(<?|^\[[^\]]+\]:\s*<?|\b(?:href|src|srcset)=["'])([^\s"')>]+)""", re.M)
errors = []
for name, text in docs.items():
    for url in link.findall(text):
        parts = urlsplit(url)
        if parts.scheme or parts.netloc:
            continue
        path = unquote(parts.path)
        target = posixpath.normpath(posixpath.join(posixpath.dirname(name), path)) if path else name
        if target not in targets or (
            parts.fragment and target in docs and unquote(parts.fragment) not in anchors[target]
        ):
            errors.append(f"{name}: {url}")
if errors:
    raise SystemExit("\n".join(errors))
print(f"Checked relative links in {len(docs)} Markdown files.")

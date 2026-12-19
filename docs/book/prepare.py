"""Derive the reading edition from the tested tutorial at the source revision."""
from pathlib import Path
import re
import subprocess

source = Path("INTRODUCTION.md").read_text()
parallel = Path("examples/recall/ordered_recall.ml").read_text()
for start, end in [("open Verified", "let matches"), ("let matches", "let compare")]:
    excerpt = parallel[parallel.index(start):parallel.index(end)].strip()
    if source.count(f"```ocaml\n{excerpt}\n```") != 1:
        raise SystemExit(f"Update {start} in the Vox chapter from examples/recall/ordered_recall.ml")
revision = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()


def source_link(match):
    target = match[1]
    if target == "cover/dudley-cafe.png":
        return match[0]
    path = Path(target.split("#")[0])
    assert path.exists(), target
    kind = "tree" if path.is_dir() else "blob"
    return f"](https://github.com/querygraph/vermod/{kind}/{revision}/{target})"


# The publisher supplies the title page. Give the opening scene a TOC entry.
body = source.split("\n", 1)[1]
body = re.sub(r"^#(?=#+ )", "", body, flags=re.MULTILINE)
body = re.sub(r"\]\((?!https?://|#)([^)]+)\)", source_link, body)
Path("docs/book/build/vermod.md").write_text("# A question about pistachio\n" + body)

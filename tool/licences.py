#!/usr/bin/env python3
"""Writes the open-source licences the About page shows (#894), or checks that they are current.

The list comes from the build: the Maven modules of the release runtime classpath and their POMs
(`:app:releaseDependencies`), the crates cargo links into libgatuno_ffi.so for the two ABIs, the
fonts of :design-system and the Lucide icons. Nothing is read from the network here: the crates and
the POMs are what cargo and Gradle fetched against Cargo.lock and verification-metadata.xml.

A dependency whose licence is not in ACCEPTED, or whose text cannot be found, fails the run.

usage: tool/licences.py [--check]      (after `./gradlew :app:releaseDependencies`)
exit: 0 written or current; 1 stale, or a dependency with no known licence.
"""

import functools
import json
import pathlib
import re
import subprocess
import sys
import tomllib
import xml.etree.ElementTree as ElementTree

ROOT = pathlib.Path(__file__).resolve().parent.parent
TEXTS = ROOT / "tool/licences"
NATIVE = ROOT / "android-native"
MODULES = NATIVE / "app/build/licences/release-dependencies.txt"
OUTPUT = NATIVE / "features/settings/src/main/res/raw/licences.json"
FONTS = NATIVE / "design-system/src/main/res/font"
FONT_LICENCES = ROOT / "assets/fonts"
RUST_TARGETS = ("aarch64-linux-android", "x86_64-linux-android")

# The licences the app may ship under, and which one it takes where a dependency offers a choice:
# the first. Read the terms before you add one.
ACCEPTED = ("Apache-2.0", "MIT", "ISC", "BSD-3-Clause", "Zlib", "Unicode-3.0", "MPL-2.0")

# These have one text for every project; the others name their authors, so theirs is the project's own.
SHARED = ("Apache-2.0", "MPL-2.0")

# What a POM calls a licence, by its name or its URL.
POM_LICENCES = {
    "Apache-2.0": re.compile(r"apache.*2\.0", re.IGNORECASE),
    "MIT": re.compile(r"\bMIT\b"),
}

# A module that is the Kotlin half of a crate, at the version of the crate, and whose POM has no licence:
# the entry of the crate covers it.
CRATE_OF_MODULE = {"org.rustls:rustls-platform-verifier": "rustls-platform-verifier-android"}

# In the order of the page.
GROUPS = ("asset", "android", "rust")

LICENCE_FILE = re.compile(r"^(licen[sc]e|copying|notice|copyright)", re.IGNORECASE)


class Unknown(Exception):
    """A dependency with no licence the app can show."""


def readable(text):
    """The text with the line breaks of its 80 columns taken out, so that a phone wraps it.

    A line that ends well short of the margin keeps its break: a title, a copyright line.
    """
    paragraphs = []
    for block in re.split(r"\n\s*\n", text.replace("\r\n", "\n").strip()):
        joined = ""
        for line in (line.strip() for line in block.split("\n")):
            if re.fullmatch(r"[-=*]{3,}", line):
                continue
            wrapped = len(last_line(joined)) >= 55 and not line.startswith("Copyright")
            joined += (" " if wrapped else "\n") + line if joined else line
        if joined:
            paragraphs.append(joined)
    return "\n\n".join(paragraphs)


def last_line(text):
    return text.rsplit("\n", 1)[-1]


def shared_text(licence):
    return (TEXTS / f"{licence}.txt").read_text()


def choose(expression):
    """The licences of an SPDX expression the app takes: all of an AND, the first accepted of an OR."""
    if "(" in expression:
        raise Unknown(f"`{expression}` has parentheses, which this script does not read")
    offers = [offer.split(" AND ") for offer in re.split(r" OR |/", expression)]
    accepted = [offer for offer in offers if all(name in ACCEPTED for name in offer)]
    if not accepted:
        raise Unknown(f"`{expression}` is not an accepted licence")
    return min(accepted, key=lambda offer: [ACCEPTED.index(name) for name in offer])


def crate_texts(directory, licences, only):
    """The licence files of a crate. [only]: the crate has one licence, so every file it ships is about it."""
    files = sorted(path for path in directory.iterdir() if path.is_file() and LICENCE_FILE.match(path.name))
    if not only:
        # A choice was made. The file of the other licence is not shown; a notice always is.
        if licences == ["Apache-2.0"]:
            notices = [path for path in files if path.name.lower().startswith("notice")]
            return [shared_text("Apache-2.0")] + [path.read_text() for path in notices]
        files = [path for path in files if any(name.lower() in path.name.lower() for name in licences)]
    if files:
        return [path.read_text() for path in files]
    if all(name in SHARED for name in licences):
        return [shared_text(name) for name in licences]
    raise Unknown("ships no licence text")


@functools.cache
def linked_crates():
    """`name version` of what cargo links: no build script, no procedural macro, no dev-dependency."""
    linked = set()
    for target in RUST_TARGETS:
        command = ["cargo", "tree", "--locked", "-p", "gatuno-ffi", "-e", "normal,no-proc-macro"]
        command += ["--target", target, "--prefix", "none", "-f", "{p}"]
        for line in run(command).splitlines():
            name, version = line.split()[:2]
            linked.add((name, version.removeprefix("v")))
    return linked


def run(command):
    return subprocess.run(command, cwd=ROOT, check=True, stdout=subprocess.PIPE, text=True).stdout


def rust():
    linked = linked_crates()
    command = ["cargo", "metadata", "--locked", "--format-version", "1"]
    for target in RUST_TARGETS:
        command += ["--filter-platform", target]
    for package in json.loads(run(command))["packages"]:
        name, version = package["name"], package["version"]
        # A crate with no source is one of this workspace.
        if (name, version) not in linked or package["source"] is None:
            continue
        directory = pathlib.Path(package["manifest_path"]).parent
        expression = package["license"] or ""

        def licence(directory=directory, expression=expression):
            chosen = choose(expression)
            return chosen, crate_texts(directory, chosen, " OR " not in expression and "/" not in expression)

        yield "rust", name, version, f"https://crates.io/crates/{name}/{version}", licence

    toolchain = tomllib.loads((ROOT / "rust-toolchain.toml").read_text())["toolchain"]["channel"]
    apache = lambda: (["Apache-2.0"], [shared_text("Apache-2.0")])
    yield "rust", "Rust standard library", toolchain, "https://github.com/rust-lang/rust", apache


def children(element, name):
    return [child for child in element if child.tag.rsplit("}", 1)[-1] == name]


def child_text(element, name):
    found = children(element, name)
    return (found[0].text or "").strip() if found else ""


def coordinates(project):
    parent = (children(project, "parent") or [None])[0]
    group, version = (
        child_text(project, name) or (child_text(parent, name) if parent is not None else "")
        for name in ("groupId", "version")
    )
    above = None if parent is None else tuple(child_text(parent, name) for name in ("groupId", "artifactId", "version"))
    return (group, child_text(project, "artifactId"), version), above


def inherited(poms, module, name):
    """The children of the element [name] in the POM of [module], or in the nearest parent that has it."""
    while module is not None:
        if module not in poms:
            raise Unknown("has no POM")
        project, module = poms[module]
        found = children(project, name)
        if found and (len(found[0]) or (found[0].text or "").strip()):
            return found[0]
    return None


def android():
    if not MODULES.exists():
        sys.exit(f"{MODULES.relative_to(ROOT)} is missing: run `./gradlew :app:releaseDependencies` first")
    lines = [line.split(" ", 1) for line in MODULES.read_text().splitlines()]
    poms = {}
    for path in (value for kind, value in lines if kind == "pom"):
        project = ElementTree.parse(path).getroot()
        module, above = coordinates(project)
        poms[module] = (project, above)
    linked = linked_crates()
    for module in (tuple(value.split(":")) for kind, value in lines if kind == "module"):
        if (CRATE_OF_MODULE.get(":".join(module[:2])), module[2]) in linked:
            continue

        def licence(module=module):
            declared = inherited(poms, module, "licenses")
            offers = [f"{child_text(offer, 'name')} {child_text(offer, 'url')}" for offer in (declared if declared is not None else [])]
            named = {name for name, shape in POM_LICENCES.items() if any(shape.search(offer) for offer in offers)}
            if not named:
                raise Unknown(f"its POM names {offers or 'no licence'}")
            # A POM lists licences to choose from.
            chosen = choose(" OR ".join(sorted(named)))
            if chosen[0] not in SHARED:
                raise Unknown(f"is under {chosen[0]}, whose text the POM does not have")
            return chosen, [shared_text(chosen[0])]

        url = inherited(poms, module, "url")
        yield "android", ":".join(module[:2]), module[2], (url.text or "").strip() if url is not None else "", licence


def assets():
    # A family by the start of its file names: `PlusJakartaSans` is `plus_jakarta_sans_*`.
    families = {re.sub(r"(?<=[a-z])(?=[A-Z])", "_", path.name).lower(): path for path in FONT_LICENCES.iterdir()}
    used = set()
    for path in FONTS.iterdir():
        family = next((family for family in families if path.name.startswith(family + "_")), None)
        if family is None:
            raise Unknown(f"the font {path.name} has no OFL.txt under {FONT_LICENCES.relative_to(ROOT)}")
        used.add(family)
    for family in used:
        path = families[family] / "OFL.txt"
        title = re.sub(r"(?<=[a-z])(?<!Open)(?=[A-Z])", " ", families[family].name)
        yield "asset", title, "", "", lambda path=path: (["OFL-1.1"], [path.read_text()])
    lucide = lambda: (["ISC", "MIT"], [(TEXTS / "Lucide.txt").read_text()])
    yield "asset", "Lucide", "", "https://lucide.dev", lucide


def collect():
    texts, entries, failures = {}, [], []
    # The order decides the numbers of the texts, so it must not depend on the machine.
    order = lambda found: (GROUPS.index(found[0]), found[1].lower(), found[2])
    for group, name, version, source, licence in sorted([*assets(), *android(), *rust()], key=order):
        try:
            chosen, found = licence()
        except Unknown as error:
            failures.append(f"{name} {version}: {error}")
            continue
        numbers = [texts.setdefault(readable(text), len(texts)) for text in found]
        entry = {"group": group, "name": name, "version": version, "licence": " AND ".join(chosen)}
        entries.append(entry | {"source": source, "texts": numbers})
    if failures:
        sys.exit("No known licence:\n  " + "\n  ".join(failures))
    return entries, list(texts)


def render(entries, texts):
    """One line for each entry and each text, so that a diff names what changed."""
    line = lambda value: json.dumps(value, ensure_ascii=False)
    return (
        '{\n"entries": [\n' + ",\n".join(map(line, entries)) + '\n],\n"texts": [\n' + ",\n".join(map(line, texts)) + "\n]\n}\n"
    )


def names(content):
    found = json.loads(content)["entries"] if content else []
    return {f"{entry['name']} {entry['version']} ({entry['licence']})" for entry in found}


def main():
    try:
        content = render(*collect())
    except Unknown as error:
        sys.exit(f"No known licence: {error}")
    committed = OUTPUT.read_text() if OUTPUT.exists() else ""
    if sys.argv[1:] != ["--check"]:
        OUTPUT.parent.mkdir(parents=True, exist_ok=True)
        OUTPUT.write_text(content)
        print(f"{len(names(content))} licences in {OUTPUT.relative_to(ROOT)}")
    elif content != committed:
        now, before = names(content), names(committed)
        changes = [f"  + {name}" for name in sorted(now - before)] + [f"  - {name}" for name in sorted(before - now)]
        print("\n".join(changes or ["  only a text or a link changed"]), file=sys.stderr)
        sys.exit("The licences of the About page are stale: run `just licences-gen` and commit the result.")


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""One word for one thing in the texts of the native app (#1004).

Reads every <string> and <plurals> of android-native/*/src/main/res/values* (English and Portuguese)
and fails on a word that the list of docs/figma.md, "Brand", replaces, on an exclamation mark and on
a capital letter after the first word. A text that has a reason to keep one goes in ALLOWED.

Run with --self-test to check the rules themselves.
"""

import re
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent / "android-native"

# (rule, pattern, what to write instead), per language. Patterns ignore case.
RULES = {
    "pt": [
        ("device", r"\bdispositivos?\b", "aparelho"),
        ("try-again", r"\b(tent\w+ (de novo|outra vez)|repetir)\b", "Tentar novamente / Tente novamente"),
        ("sign-in", r"\b(log[io]n|logar|logue|logad[oa])\b", "entrar (a saved sign-in is 'o acesso')"),
        ("request", r"\bsolicit\w*", "pedir / pedido"),
        ("delete", r"\b(apag(a|ar|am|ue|uem|ad[oa]s?|ando|ará|arão)|delet\w+)\b", "excluir (remover from a list)"),
        ("delete-data", r"\blimpar (os )?dados\b", "excluir dados"),
        ("exclamation", r"!", "a full stop"),
    ],
    "en": [
        ("try-again", r"\bretry\b", "Try again"),
        ("sign-in", r"\blog[ -]?(in|on)\b", "sign in"),
        ("delete-data", r"\bclear (app )?data\b", "delete data"),
        ("exclamation", r"!", "a full stop"),
    ],
}

# Words that keep their capital letter in the middle of a sentence.
NAMES = {
    "Gatuno": "the name of the app",
    "Next": "'Gatuno Next', the name of the app until the cutover",
    "Wi": "Wi-Fi",
    "Fi": "Wi-Fi",
    "Android": "a product",
    "Rust": "a language",
    "Dracula": "the name of a theme",
    "Hyperlegible": "the font Atkinson Hyperlegible",
    "Leveling": "the book title of an example, Solo Leveling",
}

# (language, resource name, rule): why this text keeps what the rule refuses.
ALLOWED: dict[tuple[str, str, str], str] = {
    ("pt", "settings_settings_download_network_notice", "capital"): "it quotes the option 'Só Wi-Fi'",
}

# A capitalised word that does not start the text or a sentence. "·" separates two labels.
CAPITAL = re.compile(r"(?<![.?·…]\s)(?<=[\s(\-/])[A-ZÀ-Ý][a-zà-ÿ]+\b")


def unescape(raw: str) -> str:
    text = raw.strip().removeprefix('"').removesuffix('"')
    return text.replace("\\n", "\n").replace("\\'", "'").replace('\\"', '"')


def texts(path: Path):
    """Yields (resource name, text) for every string and plural item of one file."""
    for element in ET.parse(path).getroot():
        if element.tag == "string":
            yield element.get("name"), unescape("".join(element.itertext()))
        elif element.tag in ("plurals", "string-array"):
            for item in element:
                yield element.get("name"), unescape("".join(item.itertext()))


def broken(language: str, text: str):
    """Yields (rule, found, instead) for every rule that the text breaks."""
    for rule, pattern, instead in RULES[language]:
        for match in re.finditer(pattern, text, re.IGNORECASE):
            yield rule, match.group(0), instead
    for match in CAPITAL.finditer(text):
        if match.group(0) not in NAMES:
            yield "capital", match.group(0), "a capital letter on the first word only"


def language_of(values: str) -> str | None:
    if values == "values":
        return "en"
    return "pt" if values == "values-pt" or values.startswith("values-pt-") else None


def check(root: Path, allowed: dict[tuple[str, str, str], str]) -> list[str]:
    problems: list[str] = []
    used: set[tuple[str, str, str]] = set()
    read = {"en": 0, "pt": 0}
    for path in sorted(root.glob("**/src/*/res/values*/*.xml")):
        language = language_of(path.parent.name)
        if language is None or "build" in path.relative_to(root).parts:
            continue
        for name, text in texts(path):
            read[language] += 1
            for rule, found, instead in broken(language, text):
                key = (language, name, rule)
                if key in allowed:
                    used.add(key)
                else:
                    problems.append(f"{path.relative_to(root.parent)}: {name}: '{found}', write {instead}")
    problems += [f"ALLOWED has an entry that nothing uses, remove it: {key}" for key in allowed.keys() - used]
    problems += [f"no {language} text was found under {root}" for language, count in read.items() if not count]
    return problems


def self_test() -> None:
    def rules(language: str, text: str) -> set[str]:
        return {rule for rule, _, _ in broken(language, text)}

    refused = {
        ("pt", "Salvo neste dispositivo."): "device",
        ("pt", "Tentar de novo"): "try-again",
        ("pt", "Tente outra vez."): "try-again",
        ("pt", "Faça login para continuar"): "sign-in",
        ("pt", "Muitas solicitações."): "request",
        ("pt", "Isto apaga tudo."): "delete",
        ("pt", "Os livros serão apagados."): "delete",
        ("pt", "Limpar dados"): "delete-data",
        ("pt", "Pedido enviado!"): "exclamation",
        ("pt", "Pedidos de Livros"): "capital",
        ("en", "Retry"): "try-again",
        ("en", "Log in"): "sign-in",
        ("en", "Clear app data?"): "delete-data",
        ("en", "Sign In"): "capital",
    }
    for (language, text), rule in refused.items():
        assert rule in rules(language, text), f"{rule} accepts: {text}"
    accepted = [
        ("pt", "Você pode baixá-lo de novo depois."),
        ("pt", "Entre de novo para baixar."),
        ("pt", "Limpar busca"),
        ("pt", "Continuar · Capítulo %1$s"),
        ("pt", "Não encontrado. Tente novamente."),
        ("en", "Welcome to Gatuno on Wi-Fi? Try again."),
        ("en", "Contains ANY tag (selected)"),
    ]
    for language, text in accepted:
        assert not rules(language, text), f"{rules(language, text)} refuses: {text}"


def main() -> int:
    if "--self-test" in sys.argv:
        self_test()
        return 0
    problems = check(ROOT, ALLOWED)
    for problem in problems:
        print(problem, file=sys.stderr)
    if problems:
        print(
            "\nThe words of the app are listed in docs/figma.md, \"Brand\". "
            "A text with a reason to differ goes in ALLOWED of tool/check-words.py.",
            file=sys.stderr,
        )
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())

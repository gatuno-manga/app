"""Unit tests for the `sizes` check of tool/check_design_tokens.py (issue #388).

Run with: python3 -m unittest discover -s tool -p 'test_*.py'
"""
import copy
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check_design_tokens as checker  # noqa: E402


def token(name, value):
    return {
        "figma": {"name": name, "collection": "Gatuno / Tamanhos"},
        "value": value,
        "flutter": {"status": "match", "target": "lib/x.dart"},
    }


VALID = {
    "sizes": {
        "size/breakpoint-medium": token("size/breakpoint-medium", 600),
        "size/breakpoint-expanded": token("size/breakpoint-expanded", 840),
        "size/rail": token("size/rail", 80),
        "size/pane-list": token("size/pane-list", 400),
        "size/pane-detail-max": token("size/pane-detail-max", 720),
    },
    "windowSizeClasses": {
        "railWidth": 80,
        "classes": [
            {"name": "Compact", "minWidth": 0},
            {"name": "Medium", "minWidth": 600},
            {"name": "Expanded", "minWidth": 840},
        ],
    },
}
DESIGN = " ".join(f"`{k}`" for k in VALID["sizes"])


class CheckSizesTest(unittest.TestCase):
    def setUp(self):
        checker.errors.clear()

    def run_check(self, data, design=DESIGN):
        checker.check_sizes(data, design)
        return list(checker.errors)

    def test_valid_sizes_pass(self):
        self.assertEqual(self.run_check(VALID), [])

    def test_missing_token_fails(self):
        data = copy.deepcopy(VALID)
        del data["sizes"]["size/pane-list"]
        self.assertTrue(any("missing token size/pane-list" in e for e in self.run_check(data)))

    def test_breakpoint_must_agree_with_window_size_classes(self):
        data = copy.deepcopy(VALID)
        data["sizes"]["size/breakpoint-medium"]["value"] = 560
        self.assertTrue(any("differs from windowSizeClasses" in e for e in self.run_check(data)))

    def test_flutter_mapping_is_required(self):
        data = copy.deepcopy(VALID)
        del data["sizes"]["size/rail"]["flutter"]
        self.assertTrue(any("flutter.status" in e for e in self.run_check(data)))

    def test_value_must_be_a_positive_number(self):
        data = copy.deepcopy(VALID)
        data["sizes"]["size/pane-detail-max"]["value"] = "720"
        self.assertTrue(any("positive number" in e for e in self.run_check(data)))

    def test_design_md_must_mention_every_size(self):
        design = DESIGN.replace("`size/rail`", "")
        self.assertTrue(any("does not mention token `size/rail`" in e for e in self.run_check(VALID, design)))

    def test_collection_name_is_checked(self):
        data = copy.deepcopy(VALID)
        data["sizes"]["size/rail"]["figma"]["collection"] = "Gatuno / Tokens (código)"
        self.assertTrue(any("figma.collection" in e for e in self.run_check(data)))


if __name__ == "__main__":
    unittest.main()

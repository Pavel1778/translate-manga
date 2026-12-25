import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

from canonical_artifact_name import canonical_name


class CanonicalArtifactNameTest(unittest.TestCase):
    def test_product_name_bundles(self):
        self.assertEqual(
            canonical_name("Zato Pereveli Studio_1.5.2_amd64.AppImage"),
            "zato-pereveli-studio_1.5.2_amd64.AppImage",
        )
        self.assertEqual(
            canonical_name("Zato Pereveli Studio_1.5.2_amd64.deb"),
            "zato-pereveli-studio_1.5.2_amd64.deb",
        )
        self.assertEqual(
            canonical_name("Zato Pereveli Studio_1.5.2_x64-setup.exe"),
            "zato-pereveli-studio_1.5.2_x64-setup.exe",
        )

    def test_keeps_extension_case_and_collapses_spaces(self):
        self.assertEqual(canonical_name("My  App.AppImage"), "my-app.AppImage")
        self.assertEqual(canonical_name("already-name.tar.gz"), "already-name.tar.gz")
        self.assertEqual(canonical_name("NoExt"), "noext")


if __name__ == "__main__":
    unittest.main()

from pathlib import Path
import struct
import sys
import unittest
import xml.etree.ElementTree as ET

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import listings


class ListingTests(unittest.TestCase):
    def test_generated_catalog_matches_appstream(self):
        catalog = listings.read_listings()
        self.assertEqual(listings.OUTPUT.read_text(), listings.render_json(catalog))
        self.assertEqual(listings.MARKDOWN.read_text(), listings.render_markdown(catalog))
        self.assertEqual(catalog["name"], "Potoo IDE")
        self.assertEqual(set(catalog["locales"]),
                         {"en-us", "pt-br", "es-es", "ar-sa", "de-de", "el-gr", "fr-fr", "ru-ru"})
        for entry in catalog["locales"].values():
            self.assertLessEqual(len(entry["summary"]), 78)
            self.assertLessEqual(len(entry["description"]), 10000)
            self.assertTrue(all(len(term) <= 30 for term in entry["keywords"]))
            self.assertLessEqual(len(set(" ".join(entry["keywords"][:7]).split())), 21)
            self.assertIn("Potigol", entry["description"])

    def test_screenshots_match_appstream_and_store_limits(self):
        catalog = listings.read_listings()
        images = ET.parse(listings.APPSTREAM).findall("./screenshots/screenshot/image")
        self.assertEqual(len(catalog["screenshots"]), len(images))
        for shot, image in zip(catalog["screenshots"], images):
            content = (listings.ROOT / shot["path"]).read_bytes()
            self.assertEqual(content[:8], b"\x89PNG\r\n\x1a\n")
            width, height = struct.unpack(">II", content[16:24])
            self.assertEqual((width, height), (int(image.get("width")), int(image.get("height"))))
            self.assertTrue(1366 <= width <= 3840 and 768 <= height <= 2160)
            self.assertTrue(0.5 <= width / height <= 2)
            self.assertLessEqual(len(content), 2 * 1024 * 1024)
            self.assertEqual(set(shot["captions"]), set(catalog["locales"]))


if __name__ == "__main__":
    unittest.main()

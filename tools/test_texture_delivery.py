"""Run with python -I tools/test_texture_delivery.py."""

from io import BytesIO
from pathlib import Path
import runpy
import unittest
from unittest.mock import patch
from urllib.error import HTTPError

module = runpy.run_path(str(Path(__file__).with_name("texture_delivery.py")))
unavailable = module["unavailable"]


class TextureDeliveryTests(unittest.TestCase):
	@patch("urllib.request.urlopen")
	def test_only_equivalent_appearances_stored_together_can_supply_a_denied_pack(self, get):
		look = dict(maps=["7", None, None, None, None], alphaMode=0, pixelated=False)
		clients = [
			dict(requestedAssetIds=["1", "2"], surfacePacks={"1": look, "2": dict(look, alphaMode=1)}),
			dict(requestedAssetIds=["3"], surfacePacks={"3": look}),
		]
		get.side_effect = lambda url, timeout: BytesIO(b'{"location":"example"}' if url.endswith("/3") else b'{"errors":[{"code":401}]}')
		self.assertEqual(module["exclusions"](clients, False), (3, ["1", "2"]))
		self.assertEqual(module["exclusions"](clients, True), (3, ["2"]))

	@patch("urllib.request.urlopen")
	def test_public_and_refused_packs(self, get):
		get.side_effect = [BytesIO(b'{"location":"example"}'), BytesIO(b'{"errors":[{"code":401}]}'),
			HTTPError("", 403, "", {}, None)]
		self.assertFalse(unavailable("1"))
		self.assertTrue(unavailable("2"))
		self.assertTrue(unavailable("3"))

	@patch("urllib.request.urlopen")
	def test_transient_failures_are_not_exclusions(self, get):
		get.side_effect = [BytesIO(b'{"errors":[{"code":429}]}'), HTTPError("", 503, "", {}, None)]
		with self.assertRaises(ValueError):
			unavailable("1")
		with self.assertRaises(HTTPError):
			unavailable("1")

	@patch("urllib.request.urlopen")
	def test_only_positive_decimal_ids(self, get):
		for asset in ["", "0", "012", "1/version/2", "rbxassetid://3"]:
			with self.assertRaises(ValueError):
				unavailable(asset)
		get.assert_not_called()


if __name__ == "__main__":
	unittest.main()

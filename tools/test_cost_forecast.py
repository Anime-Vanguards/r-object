"""Run with python -I tools/test_cost_forecast.py."""

import math
from pathlib import Path
import runpy
import unittest

predict = runpy.run_path(str(Path(__file__).with_name("cost_forecast.py")))["predict"]


class ForecastTests(unittest.TestCase):
	def setUp(self):
		self.cpu = dict(metric="uiCpu", session="b", start=20, profile="pc", family="inventory", rawMs=[0, .2, .7])
		self.blank = dict(session="a", profile="pc", available=19, blanks=[
			dict(family="hud", ms=1.9), dict(family="inventory", ms=5), dict(family="dialog", ms=1.92)])
		self.gpu = dict(metric="overlayGpu", session="b", start=20, profile="pc", overlay="test",
						gameMs=[.25, 1, 2], overlayMs=3)
		self.opening = dict(session="b", profile="pc", available=19, overlay="test",
							onMs=[6, 8, 24], offMs=[.5, 1.5])

	def test_blank_excludes_family_and_scales_only_increments(self):
		cost = predict(self.cpu, self.blank)
		self.assertIsNone(cost["fallback"])
		self.assertEqual(cost["rawMs"], [0, .2, .7])
		self.assertEqual(cost["samples"], 2)
		self.assertEqual(cost["source"], "a")
		self.assertEqual(cost["forecastMs"], [0, .4, 1.4])

	def test_overlay_replaces_only_the_overlay(self):
		cost = predict(self.gpu, self.opening)
		self.assertIsNone(cost["fallback"])
		self.assertEqual(cost["rawMs"], [3.25, 4, 5])
		self.assertEqual(cost["measuredOverlayMs"], 7)
		self.assertEqual(cost["forecastMs"], [7.25, 8, 9])

	def test_fallback_keeps_the_original_estimate(self):
		for request, control, extra in [
			(self.cpu, self.blank, [dict(session="b"), dict(blanks=[self.blank["blanks"][1]]),
									dict(blanks=[dict(family="hud", ms=0)])]),
			(self.gpu, self.opening, [dict(session="a"), dict(overlay="other"), dict(onMs=[.8])]),
		]:
			for change in [None, dict(profile="other"), dict(available=20), dict(available=21), *extra]:
				with self.subTest(metric=request["metric"], change=change):
					cost = predict(request, None if change is None else dict(control, **change))
					self.assertTrue(cost["fallback"])
					self.assertEqual(cost["forecastMs"], cost["rawMs"])

	def test_rejects_observations_and_invalid_values(self):
		for change in [dict(measuredMs=[1]), dict(start=True), dict(profile=" "), dict(gameMs=[]),
					   dict(overlayMs=math.nan), dict(gameMs=[-1]), dict(overlayMs=1e308, gameMs=[1e308])]:
			with self.assertRaises(ValueError):
				predict(dict(self.gpu, **change), self.opening)
		with self.assertRaises(ValueError):
			predict(self.cpu, dict(self.blank, blanks=[dict(family="hud", ms=math.inf)]))

	def test_missing_timer_samples_cannot_set_a_rate(self):
		mixed = self.blank["blanks"] + [dict(family="hud", ms=0)]
		for request, control in [
			(self.cpu, dict(self.blank, blanks=mixed)),
			(self.gpu, dict(self.opening, offMs=[0])),
			(self.gpu, dict(self.opening, onMs=[0, 7, 8])),
		]:
			with self.subTest(control=control):
				cost = predict(request, control)
				self.assertTrue(cost["fallback"])
				self.assertEqual(cost["forecastMs"], cost["rawMs"])

	def test_control_collections_are_arrays(self):
		for bad in ("", {}, False, [None], [dict(family="hud")]):
			with self.subTest(bad=bad), self.assertRaises(ValueError):
				predict(self.cpu, dict(self.blank, blanks=bad))
		for bad in ("", {}, False, [], [None]):
			with self.subTest(bad=bad), self.assertRaises(ValueError):
				predict(self.gpu, dict(self.opening, onMs=bad))


if __name__ == "__main__":
	unittest.main()

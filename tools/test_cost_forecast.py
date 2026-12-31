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
		self.frame = dict(metric="clockGpu", session="b", start=1000, profile="pc", rawMs=[0, .1, .2])
		self.clock = dict(session="b", profile="pc", sampled=900, available=910, graphicsMHz=1890)

	def test_clock_uses_only_the_prior_sample_for_the_same_session(self):
		cost = predict(self.frame, self.clock)
		self.assertEqual(cost["rawMs"], [0, .1, .2])
		self.assertEqual(cost["factor"], 1.5)
		self.assertEqual(cost["ageMs"], 100)
		self.assertAlmostEqual(cost["forecastMs"][1], .15)
		self.assertAlmostEqual(cost["forecastMs"][2], .30)
		for mhz in [2835, 2850]:
			self.assertEqual(predict(self.frame, dict(self.clock, graphicsMHz=mhz))["factor"], 1)

	def test_clock_rejects_malformed_readings_and_post_hoc_data(self):
		for change in [dict(graphicsMHz=-1), dict(graphicsMHz=True), dict(graphicsMHz=math.inf),
					   dict(graphicsMHz=math.nan), dict(sampled=911), dict(measuredMs=.2)]:
			with self.subTest(change=change), self.assertRaises(ValueError):
				predict(self.frame, dict(self.clock, **change))
		with self.assertRaises(ValueError):
			predict(dict(self.frame, measuredMs=.3), self.clock)

	def test_clock_requires_a_recent_completed_poll_with_time_to_spare(self):
		for sampled in [800, 979.99]:
			self.assertIsNone(predict(self.frame, dict(self.clock, sampled=sampled, available=990))["fallback"])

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
			(self.frame, self.clock, [dict(session="a"), dict(graphicsMHz=0), dict(sampled=799),
									  dict(sampled=980, available=980)]),
		]:
			start = request["start"]
			for change in [None, dict(profile="other"), dict(available=start), dict(available=start+1), *extra]:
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


class RecentFrameTests(unittest.TestCase):
	def setUp(self):
		self.request = dict(metric="recentGpu", profile="pc", session="one", stream="game",
							start=1000, frame=10, rawMs=[1.0])
		self.history = [dict(stream="game", frame=i) for i in range(3, 10)]
		for row, observed in zip(self.history, [0.97, 1.24, 1.06, 1.05, 2.0]):
			row.update(rawMs=1, measuredMs=observed)
		self.control = dict(profile="pc", session="one", available=999, history=self.history)

	def test_median_error_between_matched_frames(self):
		cost = predict(self.request, self.control)
		self.assertIsNone(cost["fallback"])
		self.assertEqual(cost["rawMs"], [1])
		self.assertEqual(cost["forecastMs"], [1.06])
		self.assertEqual(cost["samples"], 5)
		self.assertEqual(cost["offsetMs"], .06)
		for i, row in enumerate(self.history[:5]):
			row.update(rawMs=i+2, measuredMs=i+.1)
		cost = predict(self.request, self.control)
		self.assertEqual(cost["offsetMs"], -1.9)
		self.assertEqual(cost["forecastMs"], [0])

	def test_gaps_and_late_or_unmatched_controls_leave_the_estimate_alone(self):
		for control in (None, dict(self.control, session="other"), dict(self.control, profile="phone"),
						dict(self.control, available=1000), dict(self.control, available=1001),
						dict(self.control, history=self.history[1:]), dict(self.control, history=[])):
			with self.subTest(control=control):
				cost = predict(self.request, control)
				self.assertTrue(cost["fallback"])
				self.assertEqual(cost["forecastMs"], [1])
		for index, change in [(0, dict(frame=2)), (4, dict(frame=10)), (6, dict(frame=8)),
							  (5, dict(stream="other")), (1, dict(stream="other")),
							  (0, dict(rawMs=0)), (3, dict(measuredMs=0))]:
			rows = self.history.copy()
			rows[index] = dict(rows[index], **change)
			with self.subTest(index=index, change=change):
				cost = predict(self.request, dict(self.control, history=rows))
				self.assertTrue(cost["fallback"])
				self.assertEqual(cost["forecastMs"], [1])

	def test_rejects_bad_frames_and_outcomes_in_the_request(self):
		for change in (dict(measuredMs=1), dict(frame=True), dict(frame=1.5), dict(frame=-1),
					   dict(stream=" "), dict(rawMs=[1, 2])):
			with self.subTest(change=change), self.assertRaises(ValueError):
				predict(dict(self.request, **change), self.control)
		for index, change in ((0, dict(measuredMs=math.nan)), (1, dict(rawMs=-1)), (3, dict(rawMs=True)),
							  (2, dict(frame=4.5)), (5, dict(measuredMs=1)), (6, dict(rawMs=1))):
			rows = self.history.copy()
			rows[index] = dict(rows[index], **change)
			with self.subTest(change=change), self.assertRaises(ValueError):
				predict(self.request, dict(self.control, history=rows))
		with self.assertRaises(ValueError):
			predict(self.request, dict(self.control, measuredMs=1))


if __name__ == "__main__":
	unittest.main()

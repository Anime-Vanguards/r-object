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


class ReturningGpuTests(unittest.TestCase):
	def setUp(self):
		self.request = dict(metric="returningGpu", session="one", sequence="front", profile="desktop",
							start=100, stream="main", frame=10, rawMs=[1.0])
		history = [dict(stream="panel" if 4 <= i <= 6 else "main", frame=i) for i in range(10)]
		for row, observed in zip(history, [1.01, 1.09, 1.02, 1.06, 3.0, 3.0, 3.0, 1.05]):
			row.update(rawMs=1, measuredMs=observed)
		self.control = dict(session="one", sequence="front", profile="desktop", available=99, history=history)

	def test_first_new_reading_confirms_the_median(self):
		cost = predict(self.request, self.control)
		self.assertEqual(cost["rawMs"], [1])
		self.assertEqual(cost["forecastMs"], [1.05])
		self.assertEqual(cost["samples"], 5)
		self.assertIsNone(cost["fallback"])
		self.control["history"][7]["measuredMs"] = 1.50
		self.assertTrue(predict(self.request, self.control)["fallback"])

	def test_refuse_an_old_median_after_another_change_or_a_gap(self):
		for i, changes in [(8, dict(stream="other")), (9, dict(stream="other")),
						   (7, dict(measuredMs=0)), (2, dict(rawMs=0)), (0, dict(frame=1))]:
			history = self.control["history"].copy()
			history[i] = dict(history[i], **changes)
			with self.subTest(i=i):
				cost = predict(self.request, dict(self.control, history=history))
				self.assertEqual(cost["forecastMs"], [1])
				self.assertTrue(cost["fallback"])

	def test_same_sequence_and_preceding_frames_only(self):
		for changes in [dict(session="two"), dict(profile="mobile"), dict(sequence="back"),
						dict(available=100), dict(history=self.control["history"][1:])]:
			self.assertTrue(predict(self.request, dict(self.control, **changes))["fallback"])
		self.control["history"][-1].update(rawMs=1, measuredMs=1)
		with self.assertRaises(ValueError):
			predict(self.request, self.control)

	def test_zero_gpu_estimate_or_interrupted_readings_keep_the_baseline(self):
		zero = predict(dict(self.request, rawMs=[0]), self.control)
		self.assertEqual(zero["forecastMs"], [0])
		self.assertTrue(zero["fallback"])
		for field in ("rawMs", "measuredMs"):
			history = self.control["history"].copy()
			history[5] = dict(history[5], **{field: 0})
			answer = predict(self.request, dict(self.control, history=history))
			self.assertTrue(answer["fallback"])
			self.assertEqual(answer["forecastMs"], [1])

	def test_oldest_frame_limit_and_zero_floor(self):
		history = self.control["history"]
		history[4:4] = [dict(stream="panel", rawMs=1, measuredMs=1) for _ in range(170)]
		for i, row in enumerate(history):
			row["frame"] = i + 1
		self.request["frame"] = 181
		self.assertEqual(predict(self.request, self.control)["forecastMs"], [1.05])
		history.insert(0, dict(history[0], frame=0))
		self.assertTrue(predict(self.request, self.control)["fallback"])
		history[:] = history[-7:]
		for row in history[:5]:
			row.update(stream="main", rawMs=3, measuredMs=1)
		here = predict(self.request, self.control)
		self.assertEqual(here["forecastMs"], [0])
		self.assertEqual(here["offsetMs"], -2)


class SceneCountTests(unittest.TestCase):
	def setUp(self):
		self.request = dict(metric="recentCounts", frame=7, profile="desktop", session="one",
			stream="main", inventory="full", rawCounts=[10, 200, 1, 0], start=100)
		self.history = [dict(frame=i, stream="main") for i in range(7)]
		for i, row in enumerate(self.history[:5]):
			# The latest errors have shrunk, changed sign, stayed large or appeared from zero.
			row.update(rawCounts=[10, 200, 8, 0], measuredCounts=[13, 190, 5, 6] if i < 4 else [11, 202, 3, 10])
		self.control = dict(profile="desktop", session="one", inventory="full", history=self.history, available=99)

	def test_offsets_are_limited_by_the_latest_error_and_predictions_are_nonnegative(self):
		result = predict(self.request, self.control)
		self.assertIsNone(result["fallback"])
		self.assertEqual(result["offsetCounts"], [1, 0, -3, 6])
		self.assertEqual(result["forecastCounts"], [11, 200, 0, 6])
		self.assertEqual(result["rawCounts"], [10, 200, 1, 0])
		self.assertEqual(result["samples"], 5)
		self.assertNotIn("forecastMs", result)
		self.assertTrue(all(type(x) is int for x in result["forecastCounts"]))

	def test_each_error_is_paired_and_the_result_survives_reusing_the_request(self):
		for i, error in enumerate([8, 1, 4, 3, 5]):
			self.history[i]["rawCounts"][0] = 100 - 10 * i
			self.history[i]["measuredCounts"][0] = 100 - 10 * i + error
		result = predict(self.request, self.control)
		fallback = predict(self.request, None)
		self.request["rawCounts"][0] = 300
		self.assertEqual(result["offsetCounts"][0], 4)
		self.assertEqual(result["forecastCounts"][0], 14)
		self.assertEqual(result["rawCounts"][0], 10)
		self.assertEqual(fallback["rawCounts"][0], 10)
		self.assertEqual(fallback["forecastCounts"][0], 10)

	def test_zero_counts_are_observations(self):
		self.history[4]["measuredCounts"] = [10, 190, 8, 0]
		self.assertEqual(predict(self.request, self.control)["forecastCounts"], [10, 190, 1, 0])

	def test_ineligible_controls_leave_raw_counts_visible(self):
		for control in (None, dict(self.control, inventory=None), dict(self.control, inventory="partial"),
						dict(self.control, available=100), dict(self.control, session="two"),
						dict(self.control, history=self.history[1:]), dict(self.control, profile="other")):
			with self.subTest(control=control):
				result = predict(self.request, control)
				self.assertTrue(result["fallback"])
				self.assertEqual(result["rawCounts"], result["forecastCounts"])
		for i, change in [(1, dict(frame=2)), (4, dict(stream="other")), (6, dict(stream="panel"))]:
			rows = self.history.copy()
			rows[i] = dict(rows[i], **change)
			self.assertTrue(predict(self.request, dict(self.control, history=rows))["fallback"])

	def test_no_future_or_non_integer_counts(self):
		for bad in ([1, 0, 0], [1, -1, 1, 1], [1, 2, 1.0, 0], [False, 1, 2, 3], None):
			with self.subTest(counts=bad), self.assertRaises(ValueError):
				predict(dict(self.request, rawCounts=bad), self.control)
			with self.subTest(counts=bad), self.assertRaises(ValueError):
				rows = self.history.copy()
				rows[4] = dict(rows[4], measuredCounts=bad)
				predict(self.request, dict(self.control, history=rows))
		with self.assertRaises(ValueError):
			predict(dict(self.request, measuredCounts=[1] * 4), self.control)
		self.history[5]["measuredCounts"] = [1] * 4
		with self.assertRaises(ValueError):
			predict(self.request, self.control)


class LoadedCountTests(unittest.TestCase):
	def setUp(self):
		self.facts = dict(meshes={"oak": 4, "ash": 2}, failed=[], mutedTargets=[],
						  lateFields={}, excludedByClass={}, late=0, parts=12, tracks=6, hidden=[], hiddenParts=0,
						  hiddenTargets=[])
		self.reduced = dict(self.facts, meshes={"oak": 4}, failed=["ash", "elm"], mutedTargets=[2, 1],
							lateFields={"MeshId": 2}, excludedByClass={"MeshPart": 2}, late=2, parts=10, tracks=3)
		self.full = [[3, 500, 7, 240], [4, 600, 6, 180]]
		self.small = [[2, 200, 3, 160], [0, 0, 0, 0]]
		self.plans = [dict(inventory="full", facts=self.facts, frames=self.full),
					  dict(inventory="reduced", facts=self.reduced, frames=self.small)]
		self.request = dict(metric="loadedCounts", session="one", sequence="front", profile="desktop",
							start=2, plans=self.plans)
		self.control = dict(session="one", sequence="front", profile="desktop", available=1, facts=self.reduced)

	def test_one_inventory_for_the_whole_sequence(self):
		observed = dict(self.reduced, failed=["elm", "ash"], mutedTargets=[1, 2])
		answer = predict(self.request, dict(self.control, facts=observed))
		self.assertEqual(answer["rawCounts"], self.full)
		self.assertEqual(answer["forecastCounts"], self.small)
		self.assertEqual(answer["inventory"], "reduced")
		self.assertIsNone(answer["fallback"])
		answer["forecastCounts"][0][0] = 9
		self.assertEqual(self.small[0][0], 2)
		answer = predict(self.request, dict(self.control, facts=self.facts))
		self.assertEqual(answer["forecastCounts"], self.full)
		self.assertEqual(answer["inventory"], "full")
		self.assertIsNone(answer["fallback"])

	def test_deliberate_omissions_are_separate_from_failures(self):
		hidden = dict(self.facts, hidden=["ash"], hiddenParts=2, hiddenTargets=[1, 2], tracks=3)
		self.plans.append(dict(inventory="hidden", facts=hidden, frames=self.small))
		answer = predict(self.request, dict(self.control, facts=hidden))
		self.assertEqual(answer["inventory"], "hidden")
		for unknown in [dict(hidden, hiddenTargets=[1]), dict(hidden, mutedTargets=[2], hiddenTargets=[1])]:
			self.assertIsNone(predict(self.request, dict(self.control, facts=unknown))["inventory"])
		self.assertEqual(predict(self.request, self.control)["inventory"], "reduced")

	def test_fallback_does_not_authorize_frame_history(self):
		controls = [None, dict(self.control, facts=None), dict(self.control, available=2),
					dict(self.control, available=3), dict(self.control, sequence="back"),
					dict(self.control, session="two"), dict(self.control, profile="laptop")]
		for change in [dict(meshes={"oak": 2}), dict(failed=["elm"]), dict(mutedTargets=[2]),
					   dict(lateFields={"Image": 2}), dict(excludedByClass={}), dict(tracks=4),
					   dict(parts=9), dict(late=3, lateFields={"MeshId": 3}), dict(hidden=["oak"], hiddenParts=1)]:
			controls.append(dict(self.control, facts=dict(self.reduced, **change)))
		for control in controls:
			with self.subTest(control=control):
				answer = predict(self.request, control)
				self.assertEqual(answer["forecastCounts"], self.full)
				self.assertIsNone(answer["inventory"])
				self.assertTrue(answer["fallback"])

	def test_first_plan_can_preserve_a_confirmed_visibility_setting(self):
		facts = dict(self.facts, hidden=["ash"], hiddenParts=2, hiddenTargets=[1, 2], tracks=3)
		frames = [[2, 200, 3, 160], [1, 60, 2, 90]]
		self.plans.insert(0, dict(inventory="hidden", facts=facts, frames=frames))
		answer = predict(self.request, dict(self.control, facts=None))
		self.assertEqual(answer["forecastCounts"], frames)
		self.assertIsNone(answer["inventory"])
		self.assertTrue(answer["fallback"])
		answer = predict(self.request, self.control)
		self.assertEqual(answer["rawCounts"], frames)
		self.assertEqual(answer["forecastCounts"], self.small)
		self.assertEqual(answer["inventory"], "reduced")

	def test_use_history_only_for_known_plans(self):
		history = []
		for i in range(7):
			entry = dict(frame=i, stream="main")
			if i < 5:
				entry.update(rawCounts=self.full[0], measuredCounts=self.small[0])
			history.append(entry)
		self.plans[0]["frames"] = self.full * 4
		self.plans[1]["frames"] = self.small * 4
		for facts in [None, self.facts]:
			plan = predict(self.request, dict(self.control, facts=facts))
			frame = plan["forecastCounts"][7]
			if plan["inventory"] is not None:
				context = dict(session="one", profile="desktop", inventory=plan["inventory"])
				target = dict(context, metric="recentCounts", frame=7, stream="main", start=10, rawCounts=frame)
				frame = predict(target, dict(context, history=history, available=9))["forecastCounts"]
			self.assertEqual(frame, self.full[1] if facts is None else [3, 300, 2, 100])

	def test_ambiguous_or_malformed_plans(self):
		for wrong in [dict(inventory="full"), dict(facts=self.facts), dict(frames=[self.small[0]]),
					  dict(frames=[self.small[0], [1, 2, 3, True]]), dict(measuredCounts=self.small)]:
			plans = [self.plans[0], dict(self.plans[1], **wrong)]
			with self.subTest(wrong=wrong), self.assertRaises(ValueError):
				predict(dict(self.request, plans=plans), None)
		with self.assertRaises(ValueError):
			predict(dict(self.request, plans=[]), self.control)

	def test_only_inventory_information_in_control(self):
		for wrong in [dict(failed=["ash", "ash"]), dict(failed=["oak"]), dict(mutedTargets=[2, 2]),
					  dict(hidden=["ash"], hiddenParts=1), dict(hiddenParts=1), dict(hidden=["oak"]),
					  dict(meshes={"oak": True}), dict(lateFields={"item": 0}),
					  dict(late=1), dict(lateFields={}), dict(parts=1.5), dict(tracks=-1),
					  dict(hiddenTargets=[4]), dict(hidden=["oak"], hiddenParts=2, hiddenTargets=[2]),
					  dict(measuredCounts=self.small)]:
			with self.subTest(wrong=wrong), self.assertRaises(ValueError):
				predict(self.request, dict(self.control, facts=dict(self.reduced, **wrong)))
		with self.assertRaises(ValueError):
			predict(self.request, dict(self.control, measuredCounts=self.small))
		with self.assertRaises(ValueError):
			predict(self.request, dict(self.control, facts={"parts": 10}))


if __name__ == "__main__":
	unittest.main()

"""Estimate desktop times from completed control measurements. See docs/cost-loop.md."""

import argparse
import json
import math
from decimal import Decimal
from pathlib import Path
from statistics import median


# The reference used to normalize desktop UI timings in notes/cost.md.
EMPTY_MS = 0.955
# Full graphics clock on the desktop used to price frames in notes/cost.md.
FULL_MHZ = 2835
INPUTS = {
	"uiCpu": {"family", "rawMs"},
	"overlayGpu": {"overlay", "gameMs", "overlayMs"},
	"clockGpu": {"rawMs"},
	"recentGpu": {"stream", "frame", "rawMs"},
}


def number(value):
	if type(value) not in (int, float) or not math.isfinite(value) or value < 0:
		raise ValueError("expected a finite nonnegative number")
	return value


def times(values):
	if not isinstance(values, list) or not values:
		raise ValueError("expected a nonempty array of times in ms")
	return [number(x) for x in values]


def label(value):
	if not isinstance(value, str) or not value.strip():
		raise ValueError("expected a nonempty identifier")
	return value


def frame_number(value):
	if type(value) is not int or value < 0:
		raise ValueError("expected a nonnegative integer frame number")
	return value


def recent_gpu(request, control, raw, result):
	"""Use the five earlier errors ending three updates before this frame."""
	if set(control) != {"profile", "session", "available", "history"}:
		raise ValueError("expected a frame history and its context")
	if control["session"] != request["session"]:
		return result("need earlier frames in this session")
	history = control["history"]
	if not isinstance(history, list):
		raise ValueError("expected a list of earlier frames")
	if len(history) != 7:
		return result("need the seven preceding frames")
	errors = []
	for index, entry in enumerate(history):
		# The two newest updates only establish continuity. Their timings may still be pending.
		fields = {"frame", "stream"}
		if index < 5:
			fields.update(("rawMs", "measuredMs"))
		if not isinstance(entry, dict) or set(entry) != fields:
			raise ValueError("expected times only on the first five frames")
		if frame_number(entry["frame"]) != request["frame"] - 7 + index:
			return result("gap in frame history")
		if label(entry["stream"]) != request["stream"]:
			return result("frame stream changed")
		if index < 5:
			expected, measured = number(entry["rawMs"]), number(entry["measuredMs"])
			if not expected or not measured:
				return result("zero GPU time in frame history")
			errors.append(Decimal(str(measured)) - Decimal(str(expected)))
	offset = median(errors)
	forecast = number(float(max(0, Decimal(str(raw[0])) + offset)))
	return result(None, [forecast], offsetMs=float(offset), samples=len(errors))


def predict(request, control):
	"""Use the chosen control only if it was available before this estimate was needed."""
	if not isinstance(request, dict) or not isinstance(request.get("metric"), str) or request["metric"] not in INPUTS:
		raise ValueError("expected uiCpu, overlayGpu, clockGpu or recentGpu")
	metric = request["metric"]
	if set(request) != INPUTS[metric] | {"metric", "profile", "session", "start"}:
		raise ValueError("supply only the simulated times and their context")
	profile = label(request["profile"])
	session = label(request["session"])
	start = number(request["start"])
	if metric == "overlayGpu":
		overlay = label(request["overlay"])
		game = times(request["gameMs"])
		sheet = number(request["overlayMs"])
		raw = [number(x + sheet) for x in game]
	else:
		raw = times(request["rawMs"])
		if metric == "uiCpu":
			family = label(request["family"])
		elif metric == "recentGpu":
			frame_number(request["frame"])
			label(request["stream"])
			if len(raw) != 1:
				raise ValueError("expected one whole-frame estimate")

	def result(reason, forecast=None, **details):
		return dict(metric=request["metric"], session=session, profile=profile, rawMs=raw,
					forecastMs=raw.copy() if forecast is None else forecast, fallback=reason, **details)

	if control is None:
		return result("no control")
	if not isinstance(control, dict):
		raise ValueError("expected a control object or null")
	if label(control["profile"]) != profile:
		return result("different desktop profile")
	available = number(control["available"])
	if available >= start:
		return result("control was not ready before the start")
	same = label(control["session"]) == session
	if metric == "recentGpu":
		return recent_gpu(request, control, raw, result)
	if metric == "clockGpu":
		if set(control) != {"profile", "session", "sampled", "available", "graphicsMHz"}:
			raise ValueError("expected only the graphics clock reading and its context")
		if not same:
			return result("need the clock from this session")
		sampled = number(control["sampled"])
		if sampled > available:
			raise ValueError("reading predates its sample")
		mhz = number(control["graphicsMHz"])
		age = start - sampled
		if not 20 < age <= 200 or not mhz:
			return result("need a positive graphics clock sampled over 20 and at most 200 ms earlier")
		factor = number(max(1, FULL_MHZ / mhz))
		return result(None, [number(x * factor) for x in raw], graphicsMHz=mhz, ageMs=age, factor=factor)

	if metric == "uiCpu":
		if same:
			return result("need an earlier session")
		# Each blank brackets a particular screen. Leave that screen's whole family out.
		if not isinstance(control["blanks"], list):
			raise ValueError("expected an array of blank readings")
		blanks = []
		for reading in control["blanks"]:
			if not isinstance(reading, dict) or set(reading) != {"family", "ms"}:
				raise ValueError("expected family and ms for each blank")
			if label(reading["family"]) != family:
				blanks.append(number(reading["ms"]))
		if not blanks:
			return result("no independent blank readings")
		if 0 in blanks:
			return result("zero blank time")
		blank = number(median(blanks))
		scale = number(blank / EMPTY_MS)
		return result(None, [number(x * scale) for x in raw], blankMs=blank, factor=scale,
					  source=control["session"], samples=len(blanks))

	if not same or label(control["overlay"]) != overlay:
		return result("need the same overlay in this session")
	# Replace just the overlay term. The control says nothing about the cost of the scene.
	on, off = times(control["onMs"]), times(control["offMs"])
	if 0 in on or 0 in off:
		return result("zero GPU time")
	active, empty = number(median(on)), number(median(off))
	if active <= empty:
		return result("no positive overlay cost")
	premium = active - empty
	return result(None, [number(x + premium) for x in game], overlay=overlay,
				  rawOverlayMs=sheet, measuredOverlayMs=premium)


def main():
	parser = argparse.ArgumentParser(description=__doc__)
	parser.add_argument("request", type=Path)
	parser.add_argument("control", type=Path)
	args = parser.parse_args()
	try:
		request = json.loads(args.request.read_text(encoding="utf-8"))
		control = json.loads(args.control.read_text(encoding="utf-8"))
		print(json.dumps(predict(request, control), indent=2, allow_nan=False))
	except (OSError, KeyError, TypeError, ValueError, OverflowError) as error:
		parser.error(f"forecast input: {error}")


if __name__ == "__main__":
	main()

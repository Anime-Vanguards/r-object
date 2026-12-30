"""Estimate desktop UI times from completed control measurements. See docs/cost-loop.md."""

import argparse
import json
import math
from pathlib import Path
from statistics import median


# The reference used to normalize desktop UI timings in notes/cost.md.
EMPTY_MS = 0.955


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


def predict(request, control):
	"""Use the chosen control only if it was available before this estimate was needed."""
	if not isinstance(request, dict) or request["metric"] not in ("uiCpu", "overlayGpu"):
		raise ValueError("expected uiCpu or overlayGpu")
	cpu = request["metric"] == "uiCpu"
	fields = {"family", "rawMs"} if cpu else {"overlay", "gameMs", "overlayMs"}
	if set(request) != fields | {"metric", "profile", "session", "start"}:
		raise ValueError("supply only the simulated times and their context")
	profile = label(request["profile"])
	session = label(request["session"])
	start = number(request["start"])
	if cpu:
		family = label(request["family"])
		raw = times(request["rawMs"])
	else:
		overlay = label(request["overlay"])
		game = times(request["gameMs"])
		sheet = number(request["overlayMs"])
		raw = [number(x + sheet) for x in game]

	def result(reason, forecast=None, **details):
		return dict(metric=request["metric"], session=session, profile=profile, rawMs=raw,
					forecastMs=raw.copy() if forecast is None else forecast, fallback=reason, **details)

	if control is None:
		return result("no control")
	if not isinstance(control, dict):
		raise ValueError("expected a control object or null")
	if label(control["profile"]) != profile:
		return result("different desktop profile")
	if number(control["available"]) >= start:
		return result("control was not ready before the start")
	same = label(control["session"]) == session
	if cpu:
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

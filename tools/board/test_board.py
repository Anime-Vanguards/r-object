"""Tests of board.py: python tools/board/test_board.py"""
import contextlib
import io
import json
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import board  # noqa: E402

OTHER = (7, "a timing run")


class Machine:
	"""A queue and a clock: which session is exclusive, from the second each starts."""

	def __init__(self, *sessions):
		self.sessions, self.now, self.reads = sessions, 0.0, 0

	def read(self):
		self.reads += 1
		running = [session for start, session in self.sessions if start <= self.now]
		return [running[-1]] if running and running[-1] else []

	def sleep(self, seconds):
		self.now += seconds

	def gate(self, **env):
		return board.ExclusiveGate(self.read, self.sleep, lambda: self.now, env)


def waited(gate):
	"""What the gate says while a case waits at it."""
	said = io.StringIO()
	with contextlib.redirect_stdout(said), contextlib.redirect_stderr(said):
		gate.wait()
	return said.getvalue().splitlines()


class Exclusive(unittest.TestCase):
	def test_waits_for_a_running_session_and_says_so_once(self):
		machine = Machine((0, OTHER), (90, None))
		said = waited(machine.gate())
		self.assertEqual(machine.now, 90)
		self.assertEqual(len(said), 1)
		self.assertIn("a timing run", said[0])

	def test_pauses_between_cases_when_one_starts(self):
		machine = Machine((60, OTHER), (200, None))
		gate = machine.gate()
		self.assertEqual((waited(gate), machine.now), ([], 0))
		machine.now = 100
		self.assertEqual(len(waited(gate)), 1)
		self.assertEqual(machine.now, 200)

	def test_goes_on_with_a_warning_after_twenty_minutes_and_waits_for_the_next(self):
		machine = Machine((0, OTHER), (5000, (8, "the next")), (5100, None))
		gate = machine.gate()
		said = waited(gate)
		self.assertEqual((machine.now, len(said)), (20 * 60, 2))
		self.assertIn("warning", said[1])
		machine.now = 2000
		self.assertEqual((waited(gate), machine.now), ([], 2000))
		machine.now = 5000
		self.assertIn("the next", waited(gate)[0])
		self.assertEqual(machine.now, 5100)

	def test_a_variable_turns_it_off_and_a_session_does_not_wait_for_itself(self):
		inside = {"AV_SESSION_DRAIN": "id", "AV_SESSION_LEASE_SIM": "7:sim.lock"}
		for env in ({"BOARD_WAIT_EXCLUSIVE": "0"}, {"AV_SESSION_DRAIN": "id"}, inside):
			machine = Machine((0, OTHER))
			self.assertEqual((waited(machine.gate(**env)), machine.now), ([], 0), env)
		# (inside a session of its own, shared or not, it still waits for another's)
		machine = Machine((0, (8, "another")), (60, None))
		self.assertEqual(len(waited(machine.gate(**inside))), 1)
		self.assertEqual(machine.now, 60)

	def test_cases_close_together_read_the_queue_once(self):
		machine = Machine()
		gate = machine.gate()
		for _ in range(20):
			waited(gate)
		self.assertEqual(machine.reads, 1)

	def test_reads_the_queue(self):
		exclusive = '{"kinds": {"sim": {"holder": null}, "studio": {"holder": {"pid": 7, "who": "a timing run", "shared": false}}}}'
		shared = exclusive.replace("false", "true")
		answers = (
			(f"console.log({exclusive!r})", [OTHER]),
			(f"console.log({shared!r})", []),
			("console.log('not json')", []),
			("process.exit(1)", []),
		)
		with tempfile.TemporaryDirectory() as folder:
			script = Path(folder) / "queue.mjs"
			for text, expected in answers:
				script.write_text(text, encoding="utf-8")
				with mock.patch.dict(board.MACHINE, sessionQueue=str(script)):
					self.assertEqual(board.exclusive_sessions(), expected, text)
			with mock.patch.dict(board.MACHINE, sessionQueue=str(Path(folder) / "none.mjs")):
				self.assertEqual(board.exclusive_sessions(), [])
		with mock.patch.object(board, "session_queue", return_value=None):
			self.assertEqual(board.exclusive_sessions(), [])


class Check(unittest.TestCase):
	def check(self, **stale):
		case = {"group": "shapes", "name": "block", "status": "stale", "reason": "its maps were replaced", **stale}
		with tempfile.TemporaryDirectory() as folder:
			frames = Path(folder) / "frames" / "shapes"
			frames.mkdir(parents=True)
			(frames / "block.client.webp").write_bytes(b"")
			(Path(folder) / "board.json").write_text(json.dumps({"measured": "2026-12-09T00:00:00Z", "cases": [case]}), encoding="utf-8")
			with mock.patch.object(board, "HERE", Path(folder)), contextlib.redirect_stdout(io.StringIO()):
				board.cmd_check(None)

	def test_a_stale_scene_gives_its_reason_and_keeps_no_pictures(self):
		self.check()
		for wrong in ({"frames": [{"src": "shapes/block.client.webp"}]}, {"reason": ""}):
			with self.assertRaisesRegex(SystemExit, "stale scenes"):
				self.check(**wrong)


class Scripts(unittest.TestCase):
	def test_every_case_makes_a_script(self):
		for case in board.all_cases():
			script = board.r_object_script(case)
			self.assertIn("return build(CONTEXT)", script)


if __name__ == "__main__":
	unittest.main()

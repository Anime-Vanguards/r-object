"""Check public delivery of the texture IDs in cost reports for a signed-out client.

    python tools/texture_delivery.py out/cost.json --out unavailable.json

Only requests delivery metadata. Uses no account or local asset cache. A delivery
URL says the public request was accepted, not which mips a client loaded.
"""

import argparse
import json
from pathlib import Path
from urllib.error import HTTPError
import urllib.request


def unavailable(asset):
	if not (asset.isascii() and asset.isdecimal() and not asset.startswith("0")):
		raise ValueError("expected a positive decimal asset ID")
	try:
		with urllib.request.urlopen(f"https://assetdelivery.roblox.com/v1/assetId/{asset}", timeout=15) as response:
			reply = json.load(response)
	except HTTPError as error:
		if error.code in (401, 403, 404):
			return True
		raise
	if reply.get("location"):
		return False
	# A refusal can arrive inside a successful HTTP response. Never classify throttling as refusal.
	if any(error.get("code") in (401, 403, 404) for error in reply.get("errors", [])):
		return True
	raise ValueError(f"unresolved delivery for asset {asset}")


def main():
	parser = argparse.ArgumentParser(description=__doc__)
	parser.add_argument("reports", type=Path, nargs="+")
	parser.add_argument("--out", type=Path, required=True)
	args = parser.parse_args()
	ids = sorted({asset for path in args.reports for asset in json.loads(path.read_bytes())["memory"]["client"].get("requestedAssetIds", [])})
	if not ids:
		parser.error("no requested asset IDs in the reports")
	denied = [asset for asset in ids if unavailable(asset)]
	args.out.write_text(json.dumps(denied) + "\n", encoding="utf-8")
	print(f"{len(denied)} of {len(ids)} texture IDs unavailable to a signed-out client")


if __name__ == "__main__":
	main()

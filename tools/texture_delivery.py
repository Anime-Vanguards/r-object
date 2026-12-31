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


def exclusions(clients, same_place):
	ids = sorted({asset for client in clients for asset in client.get("requestedAssetIds", [])})
	if not ids:
		raise ValueError("no requested asset IDs in the reports")
	denied = {asset for asset in ids if unavailable(asset)}
	if same_place:
		# A matching public appearance in ReplicatedStorage can supply the visible one.
		packs = {asset: json.dumps(look, sort_keys=True) for client in clients
			for asset, look in client.get("surfacePacks", {}).items() if asset in ids}
		available = {look for asset, look in packs.items() if asset not in denied}
		denied = {asset for asset in denied if packs.get(asset) not in available}
	return len(ids), sorted(denied)


def main():
	parser = argparse.ArgumentParser(description=__doc__)
	parser.add_argument("reports", type=Path, nargs="+")
	parser.add_argument("--out", type=Path, required=True)
	parser.add_argument("--same-place", action="store_true", help="share equivalent surface packs across scenes stored together in one place")
	args = parser.parse_args()
	clients = [json.loads(path.read_bytes())["memory"]["client"] for path in args.reports]
	count, denied = exclusions(clients, args.same_place)
	args.out.write_text(json.dumps(denied) + "\n", encoding="utf-8")
	print(f"{len(denied)} of {count} texture IDs excluded for a signed-out client")


if __name__ == "__main__":
	main()

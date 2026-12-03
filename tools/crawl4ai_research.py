"""Bounded local research crawling; remote content is untrusted source material.

This product includes software developed by UncleCode (https://x.com/unclecode)
as part of the Crawl4AI project (https://github.com/unclecode/crawl4ai).
"""

from __future__ import annotations

import argparse
import asyncio
import hashlib
import importlib.metadata
import ipaddress
import json
import re
import time
from datetime import UTC, datetime
from pathlib import Path
from urllib.parse import urlsplit

from tools.crawl4ai_tool import ATTRIBUTION, ROOT, VERSION, text_identity
from tools.json_input import decode_json

MAX_MARKDOWN_BYTES = 2 * 1024 * 1024
MAX_CAPTURE_BYTES = 8 * 1024 * 1024
MAX_SITES_BYTES = 64 * 1024
CAPTURE_FIELDS = frozenset(
    {
        "url",
        "html",
        "success",
        "status_code",
        "redirected_url",
        "redirected_status_code",
        "response_headers",
        "error_message",
        "metadata",
        "crawl_stats",
    }
)
SITES = ROOT / "tools/crawl4ai_sites.json"


def read_sites(path: Path) -> list[dict[str, str]]:
    """Read the reviewed qualification targets in manifest order.

    Args:
        path: UTF-8 JSON manifest containing public HTTPS URLs and content markers.

    Returns:
        The admitted URL and marker pairs.

    Raises:
        ValueError: The manifest exceeds its bounds or a target fails validation.
    """
    with path.open("rb") as source:
        payload = source.read(MAX_SITES_BYTES + 1)
    if not payload or len(payload) > MAX_SITES_BYTES:
        raise ValueError("Crawler site manifest must contain 1..65536 bytes")
    try:
        document = decode_json(payload)
    except (ValueError, RecursionError) as error:
        raise ValueError("Crawler site manifest must be unambiguous UTF-8 JSON") from error
    if (
        not isinstance(document, dict)
        or set(document) != {"schema", "purpose", "sites"}
        or type(document["schema"]) is not int
        or document["schema"] != 1
    ):
        raise ValueError("Crawler site manifest fields or schema are invalid")
    purpose, sites = document["purpose"], document["sites"]
    if not isinstance(purpose, str) or not purpose.strip() or len(purpose) > 1000:
        raise ValueError("Crawler site manifest purpose is absent or too long")
    if not isinstance(sites, list) or not 20 <= len(sites) <= 100:
        raise ValueError("Crawler qualification requires 20-100 reviewed sites")
    admitted, hosts = [], set()
    for site in sites:
        if not isinstance(site, dict) or set(site) != {"url", "marker"}:
            raise ValueError("Crawler site fields are missing or unknown")
        url, marker = site["url"], site["marker"]
        if (
            not isinstance(url, str)
            or len(url) > 2048
            or not isinstance(marker, str)
            or not marker.strip()
            or marker != marker.strip()
            or len(marker) > 200
            or any(ord(character) < 32 for character in marker)
        ):
            raise ValueError("Crawler site URL or marker is invalid")
        parsed = urlsplit(url)
        try:
            port = parsed.port
        except ValueError as error:
            raise ValueError("Crawler sites require unambiguous public HTTPS URLs") from error
        host = (parsed.hostname or "").casefold()
        try:
            ipaddress.ip_address(host)
        except ValueError:
            numeric_host = False
        else:
            numeric_host = True
        labels = host.split(".")
        if (
            parsed.scheme != "https"
            or parsed.username is not None
            or parsed.password is not None
            or port not in (None, 443)
            or parsed.query
            or parsed.fragment
            or numeric_host
            or len(host) > 253
            or len(labels) < 2
            or any(not re.fullmatch(r"[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?", label) for label in labels)
            or host in hosts
        ):
            raise ValueError("Crawler sites require distinct named public HTTPS origins")
        hosts.add(host)
        admitted.append({"url": url, "marker": marker})
    return admitted


def ordinary_launch_args(options: dict) -> dict:
    """Remove the upstream automation-masking flag from the pinned launch configuration."""
    flags = options.get("args")
    if not isinstance(flags, list) or not all(isinstance(flag, str) for flag in flags):
        raise ValueError("Unexpected crawler browser launch arguments")
    masking = "--disable-blink-features=AutomationControlled"
    if masking not in flags:
        raise ValueError("Pinned crawler browser flags changed; review the provider before use")
    return {**options, "args": [flag for flag in flags if flag != masking]}


def crawler():
    """Return a temporary-context crawler from the pinned provider build."""
    if importlib.metadata.version("crawl4ai") != VERSION:
        raise ValueError("Crawler version does not match the reviewed integration")
    from crawl4ai import AsyncWebCrawler, BrowserConfig

    config = BrowserConfig(headless=True, ignore_https_errors=False,
                           use_persistent_context=False, enable_stealth=False,
                           verbose=False)
    # The pinned upstream defaults also impersonate an old Linux Chrome.
    # Identify the research client explicitly; the robots parser requires a
    # nonempty user-agent string.
    config.user_agent = "WaypointResearch/1.0"
    config.browser_hint = ""
    config.headers.pop("sec-ch-ua", None)
    instance = AsyncWebCrawler(config=config)
    manager = instance.crawler_strategy.browser_manager
    upstream = manager._build_browser_args
    manager._build_browser_args = lambda: ordinary_launch_args(upstream())
    return instance


def inspect_result(result, marker: str = "") -> dict:
    """Classify the provider response and identify its Markdown bytes.

    Args:
        result: Native crawler response, including final status and extracted text.
        marker: Expected case-insensitive text. An empty marker skips that check.

    Returns:
        Access and content diagnosis with the Markdown byte length and digest.
    """
    markdown = str(result.markdown.raw_markdown) if result.markdown else ""
    content = markdown.encode("utf-8")
    status = int(result.status_code or 0)
    final_status = int(getattr(result, "redirected_status_code", None) or status)
    headers = {key.casefold(): str(value) for key, value in (result.response_headers or {}).items()}
    error = str(result.error_message or "")
    expected = not marker or marker.casefold() in markdown.casefold()
    # Use the provider's access diagnosis and documented response headers, not
    # words in an article that might itself explain anti-bot mechanisms.
    outcomes = (
        (headers.get("x-robots-status") == "Blocked by robots.txt", "robots_denied"),
        (error == "Access denied by robots.txt", "robots_denied"),
        (error.startswith("Blocked by anti-bot protection:"), "access_challenge"),
        (headers.get("cf-mitigated", "").casefold() == "challenge", "access_challenge"),
        (final_status in (401, 403), "access_denied"),
        (final_status == 429, "rate_limited"),
        (bool(final_status) and not 200 <= final_status < 300, "http_error"),
        (not result.success, "native_failure"),
        (not 200 <= final_status < 300, "http_error"),
        (len(content) > MAX_MARKDOWN_BYTES, "content_too_large"),
        (len(content) < 200, "insufficient_content"),
        (not expected, "unexpected_content"),
    )
    category = next((name for failed, name in outcomes if failed), "")
    return {
        "success": not category,
        "native_success": bool(result.success),
        "http_status": status,
        "final_http_status": final_status,
        "markdown_bytes": len(content),
        "markdown_sha256": hashlib.sha256(content).hexdigest(),
        "expected_content": expected,
        "failure_category": category,
        "error": error[:500],
    }


def retain_capture(path: Path, url: str, result, row: dict) -> dict:
    """Write one capture and return its filename and SHA-256 digest.

    Args:
        path: New output file in the external research cache.
        url: Original requested URL.
        result: Native provider response, or None when no response arrived.
        row: Recorded diagnosis for the same request.

    Raises:
        FileExistsError: A capture already exists at path.
        ValueError: The serialized evidence exceeds the capture limit.
    """
    try:
        provider_version = importlib.metadata.version("crawl4ai")
    except importlib.metadata.PackageNotFoundError:
        provider_version = None
    capture = {
        "schema": 1,
        "requested_url": url,
        "provider_version": provider_version,
        "diagnosis": row,
        # The public serializer adds Markdown. Limit other fields to the
        # research contract, excluding deprecated properties and binary artifacts.
        "native_result": result.model_dump(mode="json", include=CAPTURE_FIELDS) if result is not None else None,
    }
    content = (json.dumps(capture, ensure_ascii=False, indent=2) + "\n").encode("utf-8")
    if len(content) > MAX_CAPTURE_BYTES:
        raise ValueError("Native research capture exceeds the evidence byte budget")
    with path.open("xb") as output:
        output.write(content)
    return {"capture": path.name, "capture_sha256": hashlib.sha256(content).hexdigest()}


async def fetch(owner, url: str, marker: str = "", settle_seconds: float = 0.1) -> tuple[dict, object | None]:
    """Crawl with a finite lifetime and return the diagnosis and native result."""
    from crawl4ai import CacheMode, CrawlerRunConfig

    started = time.monotonic()
    row = {"url": url, "success": False}
    result = None
    try:
        config = CrawlerRunConfig(cache_mode=CacheMode.BYPASS, check_robots_txt=True,
                                  delay_before_return_html=settle_seconds, page_timeout=30000)
        result = await asyncio.wait_for(owner.arun(url=url, config=config), timeout=45)
        row.update(inspect_result(result, marker))
    except TimeoutError as error:
        row.update(failure_category="timeout", error=str(error)[:500] or "Page exceeded the 45-second deadline")
    except Exception as error:
        row.update(failure_category="request_error", error=f"{type(error).__name__}: {error}"[:500])
    row["seconds"] = round(time.monotonic() - started, 3)
    return row, result


def source_identity() -> dict[str, str]:
    """Return the source digests used to bind a qualification receipt."""
    from tools import crawl4ai_source_build, nltk_distribution

    paths = (
        "tools/crawl4ai_tool.py",
        "tools/crawl4ai_research.py",
        "tools/owned_process.py",
        "tools/json_input.py",
        "tools/requirements/crawl4ai.txt",
        "tools/crawl4ai_sites.json",
        "tools/nltk_distribution.py",
        "tools/python_wheel.py",
        "tools/test_nltk_model_security.py",
        "tools/requirements/python-build.txt",
        "tools/crawl4ai_source_build.py",
        "tools/crawl4ai_download_opener.py",
        "tools/test_crawl4ai_downloads.py",
    )
    identities = {path: text_identity(ROOT / path) for path in paths}
    record = nltk_distribution.SOURCE_ROOT / "distribution.json"
    identities[record.relative_to(ROOT).as_posix()] = text_identity(record)
    identities["nltk_upstream_wheel"] = nltk_distribution.digest(nltk_distribution.wheel_path())
    identities["crawl4ai_source_build"] = crawl4ai_source_build.identity()
    return identities


async def execute(args) -> int:
    """Run the parsed command and return its exit status.

    Args:
        args: Doctor, capture or qualification options accepted by the CLI.

    Returns:
        The exit code after reporting diagnostics or writing the requested evidence.
    """
    if args.command == "doctor":
        from crawl4ai import CacheMode, CrawlerRunConfig

        async with crawler() as owner:
            result = await asyncio.wait_for(
                owner.arun(
                    url=("raw:<html><body><h1>Waypoint crawler contract</h1><p>Local extraction.</p></body></html>"),
                    config=CrawlerRunConfig(cache_mode=CacheMode.DISABLED, word_count_threshold=0),
                ),
                timeout=45,
            )
        passed = result.success and "Waypoint crawler contract" in str(result.markdown)
        print(
            json.dumps({"doctor_passed": bool(passed), "version": VERSION, "browser_configuration": "upstream-default"})
        )
        return 0 if passed else 1
    if args.command == "capture":
        if (len(args.url) > 2048 or any(ord(character) < 32 for character in args.url)
                or len(args.marker) > 200 or not 0 <= args.settle_seconds <= 10):
            raise ValueError("Research URL or expected marker exceeds its limit")
        parsed = urlsplit(args.url)
        if (parsed.scheme != "https" or not parsed.hostname or parsed.username or parsed.password
                or parsed.hostname.casefold().rstrip('.') == "localhost" or parsed.port not in (None, 443)):
            raise ValueError("Research capture requires a public HTTPS URL without credentials")
        try:
            address = ipaddress.ip_address(parsed.hostname)
        except ValueError:
            address = None
        if address is not None and not address.is_global:
            raise ValueError("Research capture refuses nonpublic addresses")
        destination = args.capture.resolve()
        if destination.is_relative_to(ROOT) and not destination.is_relative_to(ROOT / 'target'):
            raise ValueError("Research captures must stay outside Git or under target")
        if destination.exists():
            raise FileExistsError("Research capture already exists; select a new evidence destination")
        destination.parent.mkdir(parents=True, exist_ok=True)
        row, result = {"url": args.url, "success": False}, None
        try:
            async with crawler() as owner:
                row, result = await fetch(owner, args.url, args.marker, args.settle_seconds)
        except Exception as error:
            row.update(success=False, failure_category="provider_error", error=f"{type(error).__name__}: {error}"[:500])
        try:
            row.update(retain_capture(destination, args.url, result, row))
        except ValueError as error:
            row.update(success=False, failure_category="capture_error", error=str(error)[:500])
            row.update(retain_capture(destination, args.url, None, row))
        print(json.dumps(row), flush=True)
        return 0 if row['success'] else 1
    sites = read_sites(SITES)
    if args.receipt.exists():
        raise FileExistsError("Research receipt already exists; select a new evidence destination")
    captures = args.receipt.with_suffix(args.receipt.suffix + ".captures")
    captures.mkdir(parents=True, exist_ok=False)
    rows = []
    before = source_identity()
    async with crawler() as owner:
        for index, site in enumerate(sites):
            url = site["url"]
            row, result = await fetch(owner, url, site["marker"])
            row.update(retain_capture(captures / f"{index:04d}.json", url, result, row))
            rows.append(row)
            print(json.dumps(row), flush=True)
    successful_domains = {urlsplit(row["url"]).hostname for row in rows if row["success"]}
    qualified = len(successful_domains) >= 20 and before == source_identity()
    receipt = {
        "schema": 2,
        "completed_utc": datetime.now(UTC).isoformat(),
        "version": VERSION,
        "browser_configuration": "upstream-default",
        "robots_checked": True,
        "custom_browser_overrides": False,
        "source_identity": before,
        "capture_directory": captures.name,
        "attempted": len(rows),
        "successful_domains": len(successful_domains),
        "qualified": qualified,
        "results": rows,
    }
    args.receipt.parent.mkdir(parents=True, exist_ok=True)
    with args.receipt.open("x", encoding="utf-8") as output:
        json.dump(receipt, output, indent=2)
        output.write("\n")
    print(json.dumps({key: receipt[key] for key in ("attempted", "successful_domains", "qualified")}), flush=True)
    return 0 if qualified else 1


def main() -> int:
    """Parse the research command and return its exit status."""
    parser = argparse.ArgumentParser(description=__doc__, epilog=ATTRIBUTION)
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("doctor")
    capture = commands.add_parser("capture")
    capture.add_argument("url")
    capture.add_argument("--capture", type=Path, required=True, help="New native result file; never overwrite")
    capture.add_argument("--marker", default="", help="Optional expected content marker")
    capture.add_argument("--settle-seconds", type=float, default=0.1,
                         help="Bounded wait after page load for client rendering (0 to 10 seconds)")
    qualify = commands.add_parser("qualify")
    qualify.add_argument("--receipt", type=Path, required=True, help="New local JSON evidence file; never overwrite")
    return asyncio.run(execute(parser.parse_args()))


if __name__ == "__main__":
    raise SystemExit(main())

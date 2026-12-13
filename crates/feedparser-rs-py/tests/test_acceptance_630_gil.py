"""Acceptance tests for #630: the GIL is released while the core parses or fetches."""

import threading
import time

import feedparser_rs
import pytest

MIN_WINDOW_SECONDS = 0.5

BIG_XML = (
    "<rss version='2.0'><channel><title>t</title>"
    + "".join(
        f"<item><title>item {i}</title><description>{'x' * 3000}</description></item>"
        for i in range(2500)
    )
    + "</channel></rss>"
)


class Ticker:
    def __init__(self):
        self.ticks = 0
        self._stop = threading.Event()
        self._thread = threading.Thread(target=self._run, daemon=True)

    def _run(self):
        while not self._stop.is_set():
            self.ticks += 1
            time.sleep(0.001)

    def __enter__(self):
        self._thread.start()
        while self.ticks == 0:
            time.sleep(0.001)
        return self

    def __exit__(self, *exc):
        self._stop.set()
        self._thread.join()


def test_other_thread_progresses_during_an_in_memory_parse():
    assert len(BIG_XML) > 7_000_000
    with Ticker() as ticker:
        before = ticker.ticks
        started = time.perf_counter()
        elapsed = 0.0
        # A short window holds too few sleeps on a loaded runner to compare tick counts.
        while elapsed < MIN_WINDOW_SECONDS:
            d = feedparser_rs.parse(BIG_XML)
            elapsed = time.perf_counter() - started
        gained = ticker.ticks - before
    assert len(d.entries) == 2500
    with Ticker() as control_ticker:
        control_before = control_ticker.ticks
        time.sleep(elapsed)
        control = control_ticker.ticks - control_before
    required = max(3, 0.3 * control)
    assert gained >= required, (
        f"ticker gained {gained} ticks during parse, control {control} ticks "
        f"in an idle sleep, required >= {required:.1f}, elapsed {elapsed:.2f}s"
    )


def test_url_path_still_raises_without_hanging_for_a_blocked_address():
    with Ticker(), pytest.raises(RuntimeError):
        feedparser_rs.parse_url("http://127.0.0.1/")

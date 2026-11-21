"""Renode capture sequence for RSS Viewer.

Run from xous-dev-toolkit:
    python3 scripts/renode_capture.py --app rss-viewer --script ../precursor-rss/capture.py

Contract: run(ctl, outdir) -> number of failed steps. The app is already launched.
Not yet run: written against the toolkit's RenodeController API.
"""
import os


def run(ctl, outdir) -> int:
    failures = 0

    def shot(name):
        nonlocal failures
        if not ctl.try_screenshot(os.path.join(outdir, name)):
            failures += 1

    shot("01_samples.png")
    ctl.inject_line("")                  # Enter: open "Tech (RSS)"
    ctl.sleep(1.0)
    shot("02_feed.png")
    ctl.timed_key("Down", after=1.0)
    ctl.inject_line("")                  # Enter: read the article
    ctl.sleep(1.0)
    shot("03_article.png")
    ctl.timed_key("BackSpace", after=1.0)
    ctl.timed_key("BackSpace", after=1.0)
    shot("04_back_to_samples.png")
    return failures

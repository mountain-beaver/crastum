"""The conversation shown in README.md, taken from the real program on the fixture host, and the
samples automation/readme/record.py uses. The text of the tutor is a sample written here. Not collected by default:

    python -m pytest ui/tests/mvp2/shots_readme.py --runs <new folder>
    cp <new folder>/*/{chat-dark,chat-light}.png docs/media/
"""

from __future__ import annotations

import json

from mvp2_support import T, connect_model, goto, open_desktop, settle, shot, wait_done
from test_look import set_theme
from test_sine import CARD, open_sine_from_sidebar, say

QUESTION = "Why do 30° and 150° have the same sine?"
SCENE = {"kind": "scene_update", "params": [150], "lens": "compare", "start": 30, "target": 150, "marks": [30, 150]}
REPLY = "\n".join(
    [
        "Sine is the **height** of the point on the circle, and both angles stop at the same height:",
        "",
        "$$\\sin 150^\\circ = \\sin(180^\\circ - 30^\\circ) = \\sin 30^\\circ = \\tfrac{1}{2}$$",
        "",
        "```atlas-visual",
        json.dumps(SCENE),
        "```",
        "",
        "The two points mirror each other across the vertical axis, so only $\\cos$ changes its sign.",
    ]
)
TASKS = {
    "title": "Sine as a height",
    "locale": "en",
    "tasks": [
        {
            "kind": "core",
            "id": "same-height",
            "title": "The same height",
            "prompt": "Which angle has the same sine as 40°?",
            "hint": "Mirror the point across the vertical axis.",
            "answer": {
                "kind": "choice",
                "options": [
                    {"key": "a", "text": "140°"},
                    {"key": "b", "text": "220°"},
                    {"key": "c", "text": "320°"},
                ],
                "correct": "a",
            },
        },
        {
            "kind": "core",
            "id": "sine-150",
            "title": "A sine by symmetry",
            "prompt": "What is the sine of 150°, as a decimal?",
            "hint": "Compare it with 30°.",
            "answer": {"kind": "numeric", "value": 0.5},
        },
    ],
}


def look(page, theme: str):
    goto(page, "settings/interface")
    set_theme(page, theme)
    settle(page)


def test_readme_pictures(launch, host, open_model, run_dir):
    ctx, page, _ = open_desktop(launch("chromium"), host)
    connect_model(page, open_model, label="My model")
    look(page, "dark")
    open_sine_from_sidebar(page)
    open_model.script({"text": REPLY, "chunks": 10})
    say(page, QUESTION)
    done = wait_done(page)
    done.locator(CARD).wait_for(timeout=T)
    settle(page)
    page.wait_for_timeout(1500)
    shot(page, run_dir, "chat-dark")

    page.emulate_media(color_scheme="light")
    page.evaluate("document.documentElement.dataset.theme = 'light'")
    page.wait_for_timeout(800)
    shot(page, run_dir, "chat-light")
    ctx.close()

#!/usr/bin/env python3
"""Writes packs/fixtures/sine-v3-draft.json (tutor pedagogy WP-12a).

The texts of the lesson are written here by hand. The only generated part is the list
of angle sets of the primary form: it is chosen by a seeded search among every set that
meets the rules of LESSONS-AND-SKILLS 4.0, so that no surface strategy (sorting by the
size of the angle, a fixed place for zero, "the first listed is the highest") works
more often than a blind guess between the remaining orders. The core checks every
instance again when it reads the pack; crates/core/tests/sine_v3_draft.rs checks the
set against the rules independently of this script.

Run from the repository root: python3 automation/gen-sine-v3-draft.py
"""
import itertools
import json
import math
import random
import sys

OUT = "packs/fixtures/sine-v3-draft.json"
SEED = 20261219
PER_SPLIT = 16  # sets with one, two and three points below the centre line


def ref(a):
    r = a % 180
    return r if r < 90 else 180 - r


def quadrant(a):
    return a // 90 + 1


def height(a):
    return math.sin(math.radians(a))


def valid(s):
    refs = sorted(ref(a) for a in s)
    if any(b - a < 15 for a, b in zip(refs, refs[1:])):
        return False
    below = sum(a > 180 for a in s)
    if below in (0, 4):
        return False
    return any(quadrant(a) in (2, 4) for a in s)


def key(s):
    return "".join(str(quadrant(a)) for a in sorted(s, key=ref))


def truth(s):
    """The key: the angles from the lowest height to the highest, 'z' for the centre line."""
    items = [(height(a), a) for a in s] + [(0.0, "z")]
    return [x for _, x in sorted(items, key=lambda p: p[0])]


def by_sides(s, below_desc, above_desc):
    """Knows the sides, then sorts each side by the size of the angle."""
    below = sorted((a for a in s if a > 180), reverse=below_desc)
    above = sorted((a for a in s if a < 180), reverse=above_desc)
    return below + ["z"] + above


def by_angle(s, descending, zero_at):
    """Sorts everything by the size of the angle and puts zero at a fixed place."""
    out = sorted(s, reverse=descending)
    out.insert(zero_at, "z")
    return out


def stats(sets):
    n = len(sets)
    rate = lambda f: sum(f(s) == truth(s) for s in sets) / n
    return {
        # Blind order inside known sides passes 0.19 (1/4 with two and two, 1/6 else).
        "sides_then_angle_size": max(
            rate(lambda s, b=b, a=a: by_sides(s, b, a)) for b in (False, True) for a in (False, True)
        ),
        "angle_size_zero_anywhere": max(
            rate(lambda s, d=d, z=z: by_angle(s, d, z)) for d in (False, True) for z in range(5)
        ),
        "place_in_sentence_lowest": max(sum(truth(s)[0] == s[i] for s in sets) / n for i in range(4)),
        "place_in_sentence_highest": max(sum(truth(s)[-1] == s[i] for s in sets) / n for i in range(4)),
        "listed_in_key_order": sum([a for a in truth(s) if a != "z"] == list(s) for s in sets) / n,
    }


EXAMPLE_ANGLES = {20, 200, 100, 70, 250, 340, 10, 140, 310}
# The structures of the application stories and of the check stay out of the lesson.
STORY_SETS = [(40, 115, 165, 275), (15, 110, 215, 310), (50, 165, 215, 290)]


def choose():
    # The angles the examples of the ladder work through are never in a set: an example
    # must not settle a part of the task it is shown for.
    angles = [a for a in range(5, 360, 5) if a % 90 and a not in EXAMPLE_ANGLES]
    pool = [s for s in itertools.combinations(angles, 4) if valid(s)]
    by_split = {k: [s for s in pool if sum(a > 180 for a in s) == k] for k in (1, 2, 3)}
    rng = random.Random(SEED)
    best = None
    for _ in range(4000):
        picked, keys = [], {key(s) for s in STORY_SETS}
        for k in (1, 2, 3):
            got = 0
            for s in rng.sample(by_split[k], 400):
                if key(s) in keys:
                    continue
                keys.add(key(s))
                picked.append(s)
                got += 1
                if got == PER_SPLIT:
                    break
        # The prompt lists the angles in a fixed shuffled order, so that the place of an
        # angle in the sentence says nothing about its height.
        def listed(s):
            while True:
                t = tuple(rng.sample(s, 4))
                heights = [a for a in truth(t) if a != "z"]
                # Neither the order of the answer nor its reverse.
                if heights != list(t) and heights[::-1] != list(t):
                    return t

        picked = [listed(s) for s in picked]
        st = stats(picked)
        # Every quadrant is used about equally, and no single angle more than five times.
        quads = [sum(quadrant(a) == q for s in picked for a in s) for q in (1, 2, 3, 4)]
        most = max(sum(a in s for s in picked) for a in angles)
        # Hard caps first (a large penalty), then the smaller the better.
        over = (
            max(0, st["sides_then_angle_size"] - 0.25)
            + max(0, st["angle_size_zero_anywhere"] - 0.07)
            + max(0, st["place_in_sentence_lowest"] - 0.30)
            + max(0, st["place_in_sentence_highest"] - 0.30)
        )
        score = (
            100 * over
            + st["sides_then_angle_size"]
            + st["angle_size_zero_anywhere"]
            + (max(quads) - min(quads)) / 100
            + max(0, most - 5) / 10
        )
        if best is None or score < best[0]:
            best = (score, picked, st)
    assert best is not None
    return sorted(best[1], key=sorted), best[2]


ORDER_SETS, ORDER_STATS = choose()

PLUS, MINUS = "+ sin", "− sin"

# One vocabulary for the whole lesson: "the centre line" is the horizontal line through
# the centre of the circle; its ends are at 0° (and 360°) and at 180°. "How far a point is
# from the centre line" is told by how many degrees its angle is from the nearest end.

LADDER_ORDER = {
    "focus": "Before comparing anything, sort the angles into two groups: points above the centre line and points below it.",
    "examples": [
        {
            "text": "Take sin 20°, sin 200° and sin 100°. Only 200° is more than 180°, so only that point is in the lower half: sin 200° is below 0. 20° and 100° are in the upper half. 100° is 80° from the nearest end of the centre line, 20° is 20° from it, so the point at 100° is nearer the top and sin 100° is higher. From the bottom up: sin 200°, 0, sin 20°, sin 100°.",
            "show": [[200], [20], [100]],
        },
        {
            "text": "Take sin 70°, sin 250° and sin 340°. 250° and 340° are more than 180°, so both points are in the lower half. 250° is 70° from the nearest end of the centre line and 340° is 20° from it. The point at 250° is nearer the bottom, so sin 250° is lower than sin 340°. Only sin 70° is above 0. From the bottom up: sin 250°, sin 340°, 0, sin 70°.",
            "show": [[250], [340], [70]],
        },
        {
            "text": "Take sin 10°, sin 140° and sin 310°. Only 310° is more than 180°, so sin 310° is below 0. 10° and 140° are in the upper half. 140° is 40° from the nearest end of the centre line (180 − 140), 10° is 10° from it, so sin 140° is higher, although its point is on the left. From the bottom up: sin 310°, 0, sin 10°, sin 140°.",
            "show": [[310], [10], [140]],
        },
    ],
    "each": {
        "of": "angles",
        "derive": {"ref": "axis_distance"},
        "above": "{item}: {x}° is between 0° and 180°, so its point is in the upper half of the circle, above the centre line. It is {ref}° from the nearest end of the line.",
        "below": "{item}: {x}° is between 180° and 360°, past the half turn, so its point is in the lower half of the circle, below the centre line. It is {ref}° from the nearest end of the line.",
    },
    "solution_steps": [
        "So the sides are settled. Below the centre line: {below}. Above it: {above}.",
        "On each side, compare the degree counts found above. The more degrees an angle is from the nearest end of the line, the nearer its point is to the top or the bottom of the circle. Above the line more degrees means higher, below it lower.",
        "From the bottom up: {answer}.",
    ],
}

LADDER_REDUCE = {
    "focus": "These are two separate questions. How many degrees is this angle from the nearest end of the centre line? Is its point in the upper half of the circle or the lower half?",
    # The examples use angles that are not instances of the family (not multiples of 5),
    # so an example never shows the angle a learner has to type.
    "examples": [
        {
            "text": "sin 198°: 198° is 18° beyond 180°. The point at 198° is exactly opposite the point at 18°, straight through the centre, so it is as far below the centre line as the point at 18° is above it. That is written sin 198° = − sin 18°."
        },
        {
            "text": "sin 112°: 112° is 68° before 180°. The point at 112° is the mirror image, left to right, of the point at 68°. A mirror image left to right moves a point sideways, not up or down, so the two are equally high: sin 112° = + sin 68°."
        },
        {
            "text": "sin 327°: 327° is 33° before 360°. The point at 327° is the mirror image of the point at 33° in the centre line itself: as far below the line as that one is above it. That is written sin 327° = − sin 33°."
        },
    ],
    "solution_steps": [
        "{angle}° is {ref}° from the nearest end of the centre line, so its point is as far from the line as the point at {ref}°.",
        "An angle between 0° and 180° is in the upper half of the circle (+); an angle between 180° and 360° is in the lower half (−).",
        "sin {angle}° = {answer}°.",
    ],
}

LADDER_SIGN = {
    "focus": "Picture the point at this angle. Is it in the upper half of the circle, in the lower half, or on the centre line itself?",
    "examples": [
        {
            "text": "sin 150°: 150° is less than 180°, so the point is in the upper half of the circle, on its left side. It is above the centre line, so sin 150° is positive. Left or right plays no part.",
            "params": {"angle": 150},
        },
        {
            "text": "sin 300°: 300° is more than 180°, so the point is in the lower half of the circle, on its right side. It is below the centre line, so sin 300° is negative, although the point is on the right.",
            "params": {"angle": 300},
        },
        {
            "text": "sin 180°: after half a turn the point is at the left end of the centre line, level with the centre. Its height is zero.",
            "params": {"angle": 180},
        },
    ],
    "solution_steps": [
        "Find the half. An angle between 0° and 180° is in the upper half of the circle, an angle between 180° and 360° in the lower half; exactly 0°, 180° or 360° is on the centre line.",
        "Above the line a height is positive, below it negative, on it zero. sin {angle}° is: {answer}.",
    ],
}

SIGN_ANGLES = [0, 20, 40, 50, 65, 80, 90, 100, 115, 130, 150, 165, 180,
               195, 210, 230, 245, 260, 270, 280, 295, 310, 330, 345]

QUARTER_TABLE = {
    "caption": "Height of the point at the quarter turns",
    "columns": ["angle (degrees)", "height (sine)"],
    "rows": [[0, 0], [90, 1], [180, 0], [270, -1]],
}


def circle(angle, table=None):
    return {"kind": "unit_circle", "params": [angle], "table": table or QUARTER_TABLE}


def options(*pairs):
    return [{"key": k, "text": t} for k, t in pairs]


def sequence(items, order):
    return {"kind": "sequence", "items": options(*items), "order": order}


ALL_OPEN = ["geometry", "controls", "readout", "table", "play"]

LESSON = [
    # ---------------------------------------------------------------- exploration
    {
        "id": "explore-circle",
        "skill": "read-height",
        "objective": "measure",
        "evidence": "formative",
        "open": ALL_OPEN,
        "title": "Explore the circle",
        "intro": [
            {"text": "This is a circle of radius 1. The horizontal line through its centre is the centre line; it meets the circle at its right end and its left end.", "show": [[0]]},
            {"text": "A point starts at the right end of that line and travels counterclockwise. Its angle says how far it has turned.", "show": [[40]]},
            {"text": "A quarter turn is 90°. Half a turn is 180°. A full turn, 360°, brings the point back to the start.", "show": [[90], [180]]},
            {"text": "Watch the thick vertical line from the centre line up to the point. It shows the height of the point: how far it is above the centre line.", "show": [[60]]},
            {"text": "The curve on the right keeps a record of that height. The last step of this lesson returns to it.", "show": [[60]]},
            {"text": "Below the centre line the height is counted as negative.", "show": [[240]]},
            {"text": "That signed height is called the sine of the angle. sin 30° is the height of the point at 30°.", "show": [[30]]},
        ],
        "prompt": "Move the point all the way round and watch its height. Then leave it at the very top of the circle, where the height is greatest.",
        "hint": "The height is greatest where the point is furthest above the centre line. Because the radius is 1, the height can never be more than 1.",
        "scene": circle(0, {
            "caption": "Height of the point on the circle at selected angles",
            "columns": ["angle (degrees)", "height (sine)"],
            "rows": [[0, 0], [30, 0.5], [60, 0.866], [150, 0.5], [180, 0], [210, -0.5], [270, -1], [330, -0.5]],
        }),
        "answer": {"kind": "scene", "goal": [90]},
        "misconceptions": [{
            "tag": "largest-angle-highest",
            "repair": "Look at the height readout at 360° and compare it with the height at the start.",
            "answers": [[360]],
        }],
        "ladder": {
            "focus": "The readout is rounded, so near the top it shows 1.00 over several degrees. Look at the picture instead: which position is the very top of the circle?",
            "solution_steps": [
                "The point climbs during the first quarter turn and comes down during the second.",
                "It is highest at the top of the circle, a quarter turn from the start: 90°. There its height equals the radius, 1.",
            ],
        },
    },
    # ---------------------------------------------------------------- prerequisite probes
    {
        "id": "probe-locate-210",
        "skill": "locate-angle",
        "evidence": "formative",
        "title": "Where is 210°?",
        "prompt": "Angles are counted counterclockwise from the right end of the centre line. A full turn is 360°. The centre line and the vertical line through the centre cut the circle into four quarters. In which quarter is the point at 210°?",
        "hint": "Each quarter turn is 90°. Counting counterclockwise from the right: 0° to 90° is the upper right quarter, 90° to 180° the upper left, 180° to 270° the lower left, 270° to 360° the lower right.",
        "answer": {
            "kind": "choice",
            "options": options(("ur", "Upper right"), ("ul", "Upper left"), ("ll", "Lower left"), ("lr", "Lower right")),
            "correct": "ll",
        },
        "ladder": {
            "focus": "Count how many whole quarter turns of 90° fit into 210°.",
            "examples": [{"text": "Take 130°. One quarter turn is 90°, and 130° is 40° more, so the point is in the second quarter counted from the right: the upper left."}],
            "solution_steps": [
                "210° is more than 180°, two quarter turns, and less than 270°, three quarter turns.",
                "So the point is in the third quarter counted counterclockwise from the right: the lower left.",
            ],
        },
    },
    {
        "id": "probe-locate-lower-right",
        "skill": "locate-angle",
        "evidence": "formative",
        "title": "Which angle is lower right?",
        "prompt": "Which of these angles puts the point in the lower right quarter of the circle?",
        "hint": "The lower right quarter is the last one before the full turn: between 270° and 360°.",
        "answer": {
            "kind": "choice",
            "options": options(("a60", "60°"), ("a120", "120°"), ("a240", "240°"), ("a300", "300°")),
            "correct": "a300",
        },
        "ladder": {
            "focus": "Start at the right end of the centre line and go counterclockwise. Which quarter do you reach last?",
            "examples": [{"text": "Take the upper left quarter. It is the second quarter reached from the right, so its angles lie between 90° and 180°: 120° is one of them."}],
            "solution_steps": [
                "The lower right quarter is the fourth one reached, between 270° and 360°.",
                "Of the four angles only 300° lies between 270° and 360°.",
            ],
        },
    },
    {
        "id": "probe-grows-20-70",
        "skill": "height-grows",
        "evidence": "formative",
        "title": "Which point is higher?",
        "prompt": "Two points are in the upper right quarter, at 20° and at 70°. Which one is higher above the centre line?",
        "hint": "In the first quarter turn the point climbs all the way from the centre line to the top of the circle.",
        "answer": {"kind": "choice", "options": options(("a20", "The point at 20°"), ("a70", "The point at 70°"), ("same", "They are equally high")), "correct": "a70"},
        "ladder": {
            "focus": "Picture the point leaving the right end of the centre line and climbing. Which of the two angles does it reach later?",
            "examples": [{"text": "Take 10° and 50°. The point passes 10° first, barely above the centre line, and keeps climbing until 50°. So at 50° it is higher than at 10°."}],
            "solution_steps": [
                "From 0° to 90° the point only climbs.",
                "It reaches 20° before 70°, so it is higher at 70°.",
            ],
        },
    },
    {
        "id": "probe-grows-100-160",
        "skill": "height-grows",
        "evidence": "formative",
        "title": "Higher on the way down",
        "prompt": "Two points are in the upper left quarter, at 100° and at 160°. Which one is higher above the centre line?",
        "hint": "After the top of the circle, at 90°, the point comes down again and reaches the centre line at 180°. What counts is how near the point is to the top, not how large the angle is.",
        "answer": {"kind": "choice", "options": options(("a100", "The point at 100°"), ("a160", "The point at 160°"), ("same", "They are equally high")), "correct": "a100"},
        "misconceptions": [{
            "tag": "largest-angle-highest",
            "repair": "Follow the point from 90° to 180°. Is it climbing or coming down on that stretch?",
            "answers": ["a160"],
        }],
        "ladder": {
            "focus": "How many degrees is each angle from 180°, the left end of the centre line?",
            "examples": [{"text": "Take 95° and 175°. 175° is only 5° before 180°, so that point is almost down on the centre line. 95° is 85° before 180°, almost at the top. So at 95° the point is higher."}],
            "solution_steps": [
                "160° is 20° before 180°; 100° is 80° before 180°.",
                "The further an angle is from the end of the centre line, the nearer its point is to the top. So the point at 100° is the higher one.",
            ],
        },
    },
    {
        "id": "probe-below-zero",
        "skill": "height-grows",
        "evidence": "formative",
        "title": "Lower below the line",
        "prompt": "Two points are below the centre line. One has height −0.9 and the other −0.3. Which point is lower?",
        "hint": "A negative height says how far below the centre line the point is. The lower point is the one further below the line.",
        "answer": {"kind": "choice", "options": options(("a", "The point with height −0.9"), ("b", "The point with height −0.3"), ("same", "They are equally low")), "correct": "a"},
        "ladder": {
            "focus": "Which of the two points is further from the centre line?",
            "examples": [{"text": "Take heights −0.1 and −0.8. The first point is just under the centre line; the second is far below it, near the bottom of the circle. So −0.8 is the lower height, and −0.8 is less than −0.1."}],
            "solution_steps": [
                "−0.9 means 0.9 below the centre line; −0.3 means 0.3 below it.",
                "0.9 below is further down than 0.3 below, so the first point is lower: −0.9 is less than −0.3.",
            ],
        },
    },
    {
        "id": "probe-exact-30",
        "skill": "exact-values",
        "evidence": "formative",
        "open": ["geometry"],
        "title": "The height at 30°",
        "prompt": "The point is at 30° on the circle of radius 1. What is its height, sin 30°?",
        "hint": "Mirror the point in the centre line: you get the point at 330°, just as far below the line. Join these two points to the centre and to each other. What kind of triangle is that?",
        "scene": circle(30),
        "answer": {"kind": "numeric", "value": 0.5, "abs_tol": 0.005},
        "misconceptions": [{
            "tag": "cosine-for-sine",
            "repair": "Check which distance you measured: the height is measured straight up from the centre line to the point.",
            "answers": [0.866],
        }],
        "ladder": {
            "focus": "Look at the point, its mirror image below the centre line, and the centre. How long are the two sides that meet at the centre, and what is the angle between them?",
            "solution_steps": [
                "The point at 30° and its mirror image at 330° are both at distance 1 from the centre, and the angle between them at the centre is 30° + 30° = 60°.",
                "A triangle with two equal sides and 60° between them has three equal sides. So the two points are also at distance 1 from each other.",
                "The centre line cuts that vertical side in half, so the height of the point is half of 1: sin 30° = 0.5.",
            ],
        },
    },
    # ---------------------------------------------------------------- discovery predictions
    {
        "id": "predict-125",
        "skill": "same-height",
        "interaction": "predict",
        "evidence": "formative",
        "open": ["geometry"],
        "title": "From 55° to 125°",
        "prompt": "The point is at 55°. It will move on to 125°. Compared with now, will it end up higher, lower, or at the same height?",
        "observe": [125],
        "hint": "Two points on the same side of the centre line whose angles are the same number of degrees from its ends are equally high.",
        "scene": circle(55),
        "answer": {"kind": "choice", "options": options(("higher", "Higher"), ("lower", "Lower"), ("same", "The same height")), "correct": "same"},
        "ladder": {
            "focus": "How many degrees is 125° from 180°?",
            "examples": [{"text": "Take 40° and 140°. 140° is 40° before 180°, so the point at 140° is the mirror image, left to right, of the point at 40°. A mirror image left to right moves a point sideways, not up or down. So the two points are equally high.", "show": [[40], [140]]}],
            "solution_steps": [
                {"text": "A larger angle does not always mean a higher point: after the top, at 90°, the point comes down again.", "show": [[90]]},
                {"text": "125° is 55° before 180°, and 55° is 55° after 0°.", "show": [[125], [55]]},
                {"text": "So the two points are mirror images of each other, left to right, in the vertical line through the centre.", "show": [[125], [55]]},
                {"text": "A mirror image left to right moves a point sideways, not up or down: sin 125° = sin 55°.", "show": [[125], [55]]},
            ],
        },
    },
    {
        "id": "predict-210",
        "skill": "signed-height",
        "interaction": "predict",
        "evidence": "formative",
        "open": ["geometry"],
        "title": "Half a turn further",
        "prompt": "The point is at 30°, where its height is 0.5. It will move on by half a turn, to 210°. Will it be above the centre line, below it, or on it?",
        "observe": [210],
        "hint": "Moving on by half a turn takes a point to the exactly opposite point of the circle, straight through the centre.",
        "scene": circle(30),
        "answer": {"kind": "choice", "options": options(("above", "Above the centre line"), ("below", "Below the centre line"), ("on", "On the centre line")), "correct": "below"},
        "misconceptions": [{
            "tag": "distance-unsigned",
            "repair": "Follow the point: where is it at 180°, and which way does it go during the next 30°?",
            "answers": ["above"],
        }],
        "ladder": {
            "focus": "Where is the point when it passes 180°? Which way is it moving there?",
            "examples": [{"text": "Take the point at 60°, high in the upper right quarter. Half a turn further, at 240°, it is in the lower left quarter: exactly opposite, straight through the centre, and as far from the centre line as before.", "show": [[60], [240]]}],
            "solution_steps": [
                {"text": "At 180° the point is on the centre line, at its left end, and it is moving downwards.", "show": [[180]]},
                {"text": "So just past 180° it is already below the line.", "show": [[195]]},
                {"text": "At 210° it is exactly opposite the point at 30°: just as far from the centre line, on the other side. Its height is −0.5, and that is why a sine can be negative: sin 210° = −0.5.", "show": [[210], [30]]},
            ],
        },
    },
    # ---------------------------------------------------------------- worked example, fading
    {
        "id": "worked-three",
        "skill": "signed-height",
        "evidence": "formative",
        "open": ALL_OPEN,
        "title": "Worked example: three heights and the centre line",
        "intro": [
            {"text": "A worked example. The task: stack sin 40°, sin 110°, sin 220° and 0 (the centre line) by height, the lowest at the bottom and the highest at the top.", "show": [[40], [110], [220]]},
            {"text": "Sides first. 220° is more than 180°, so its point is in the lower half of the circle, below the centre line.", "show": [[220]]},
            {"text": "40° and 110° are less than 180°, so their points are above the line.", "show": [[40], [110]]},
            {"text": "Below the line there is only sin 220°, so it is the lowest. The centre line, 0, comes next.", "show": [[220]]},
            {"text": "Above the line the point climbs from the right end to the top, at 90°, and comes down to the left end, at 180°.", "show": [[90]]},
            {"text": "So above the line, the more degrees an angle is from the nearest end of the centre line, the higher its point.", "show": [[90]]},
            {"text": "Count those degrees. 40° is 40° from the right end.", "show": [[40]]},
            {"text": "110° is 70° from the left end, because 180 − 110 = 70. 70° is more than 40°, so the point at 110° is higher.", "show": [[110], [40]]},
            {"text": "Result, from the bottom up: sin 220°, 0, sin 40°, sin 110°.", "show": [[220], [40], [110]]},
        ],
        "prompt": "One question about the last comparison. Why is the point at 110° higher than the point at 40°? All three statements below are true of it, but only one is the reason.",
        "hint": "The height grows while the point climbs from 0° to 90° and shrinks while it comes down from 90° to 180°. Follow it on the model.",
        "scene": circle(40),
        "answer": {
            "kind": "choice",
            "options": options(
                ("top", "It is nearer the top of the circle"),
                ("larger", "Its angle is larger"),
                ("left", "It is on the left side of the circle"),
            ),
            "correct": "top",
        },
        "misconceptions": [{
            "tag": "largest-angle-highest",
            "repair": "Test that idea on the model: compare the heights at 110° and at 170°.",
            "answers": ["larger"],
        }],
        "ladder": {
            "focus": "The top of the circle is at 90°. How far from 90° is each of the two angles?",
            "solution_steps": [
                {"text": "The height is greatest at 90° and falls off towards both ends of the centre line, at 0° and at 180°.", "show": [[90]]},
                {"text": "110° is only 20° from 90°; 40° is 50° from 90°. Being 70° from an end of the centre line is the same as being 20° from 90°.", "show": [[110], [40]]},
                {"text": "So the reason is the position, not the size of the angle or the side: at 110° the point is nearer the top of the circle.", "show": [[110], [40]]},
            ],
        },
    },
    {
        "id": "faded-three",
        "skill": "signed-height",
        "evidence": "formative",
        "title": "Decide the sides yourself",
        "model": "unit_circle",
        "prompt": "Now with less support. The degree counts are done for you: 130° is 50° from the nearest end of the centre line, 250° is 70° from it, and 340° is 20° from it. Decide the sides yourself and arrange by height, the lowest at the bottom and the highest at the top: sin 130°, sin 250°, sin 340°, and 0 (the centre line).",
        "hint": "Angles between 0° and 180° are the upper half of the circle, angles between 180° and 360° the lower half. In the lower half, the more degrees an angle is from the nearest end of the centre line, the lower its point.",
        "answer": sequence(
            [("s130", "sin 130°"), ("s250", "sin 250°"), ("s340", "sin 340°"), ("zero", "0 (centre line)")],
            ["s250", "s340", "zero", "s130"],
        ),
        "ladder": {
            "focus": "Which of the three angles are more than 180°?",
            "examples": [{"text": "Take sin 200° and sin 280°, both in the lower half of the circle. 200° is 20° from the nearest end of the centre line; 280° is 80° from it. The point at 280° is nearer the bottom of the circle, so it is lower: sin 280° goes below sin 200°.", "show": [[200], [280]]}],
            "solution_steps": [
                {"text": "250° and 340° are more than 180°: lower half, below the centre line. 130° is less than 180°: upper half, above it.", "show": [[250], [340], [130]]},
                {"text": "Below the line, 70° from an end is further down than 20° from an end, so the point at 250° is lowest and the point at 340° is next.", "show": [[250], [340]]},
                {"text": "Then the centre line, 0, and above it the point at 130°. From the bottom up: sin 250°, sin 340°, 0, sin 130°.", "show": [[250], [340], [130]]},
            ],
        },
    },
    # ---------------------------------------------------------------- same height, full turn, the wave
    # Three graded predictions with three different outcomes: repeating the answer of the
    # discovery pair, or any one answer, does not pass them.
    {
        "id": "predict-160",
        "skill": "same-height",
        "interaction": "predict",
        "open": ["geometry"],
        "title": "From 70° to 160°",
        "prompt": "The point is at 70°. It will move on to 160°. Will it end up higher, lower, or at the same height?",
        "observe": [160],
        "hint": "Compare the two positions with the ends of the centre line: how many degrees is each from its nearest end, and on which side of the line is it?",
        "scene": circle(70),
        "answer": {"kind": "choice", "options": options(("higher", "Higher"), ("lower", "Lower"), ("same", "The same height")), "correct": "lower"},
        "misconceptions": [{
            "tag": "largest-angle-highest",
            "repair": "Test that idea on the model: follow the height from 70° past the top to 160°.",
            "answers": ["higher"],
        }],
        "ladder": {
            "focus": "How many degrees is 160° from 180°? How many is 70° from 0°?",
            "examples": [{"text": "Take 80° and 170°. 170° is only 10° before 180°, so its point is close to the left end of the centre line and low. 80° is 80° from the right end, almost at the top. The larger angle has the point nearer the centre line.", "show": [[80], [170]]}],
            "solution_steps": [
                {"text": "Both points are in the upper half of the circle. 70° is 70° from the right end of the centre line.", "show": [[70]]},
                {"text": "160° is 20° before 180°: only 20° from the left end.", "show": [[160]]},
                {"text": "Above the line, fewer degrees from an end means nearer the line. The point at 160° is lower: sin 160° = sin 20°, less than sin 70°.", "show": [[160], [70]]},
            ],
        },
    },
    {
        "id": "predict-145",
        "skill": "same-height",
        "interaction": "predict",
        "open": ["geometry"],
        "title": "From 35° to 145°",
        "prompt": "The point is at 35°. It will move on to 145°. Will it end up higher, lower, or at the same height?",
        "observe": [145],
        "hint": "Compare the two positions with the ends of the centre line: how many degrees is each from its nearest end, and on which side of the line is it?",
        "scene": circle(35),
        "answer": {"kind": "choice", "options": options(("higher", "Higher"), ("lower", "Lower"), ("same", "The same height")), "correct": "same"},
        "ladder": {
            "focus": "How many degrees is 145° from 180°?",
            "examples": [{"text": "Take 80° and 100°. 100° is 80° before 180°, so the two points are mirror images left to right, both just beside the top. Mirroring left to right does not move a point up or down, so they are equally high.", "show": [[80], [100]]}],
            "solution_steps": [
                {"text": "145° is 35° before 180°, and both points are in the upper half of the circle.", "show": [[145], [35]]},
                {"text": "So the point at 145° is the mirror image, left to right, of the point at 35°: sin 145° = sin 35°.", "show": [[145], [35]]},
            ],
        },
    },
    {
        "id": "predict-340",
        "skill": "same-height",
        "interaction": "predict",
        "open": ["geometry"],
        "title": "From 250° to 340°",
        "prompt": "The point is at 250°. It will move on to 340°. Will it end up higher, lower, or at the same height?",
        "observe": [340],
        "hint": "Compare the two positions with the ends of the centre line: how many degrees is each from its nearest end, and on which side of the line is it?",
        "scene": circle(250),
        "answer": {"kind": "choice", "options": options(("higher", "Higher"), ("lower", "Lower"), ("same", "The same height")), "correct": "higher"},
        "ladder": {
            "focus": "Both angles are more than 180°. Which of the two points is nearer the bottom of the circle?",
            "examples": [{"text": "Take 260° and 350°. 260° is 80° past 180°, almost at the bottom of the circle. 350° is 10° before 360°, just under the right end of the centre line. Below the line, the point nearer the line is the one further up: here the point at 350°.", "show": [[260], [350]]}],
            "solution_steps": [
                {"text": "Both points are in the lower half of the circle, below the centre line. 250° is 70° past 180°.", "show": [[250]]},
                {"text": "340° is 20° before 360°: only 20° from the right end of the line.", "show": [[340]]},
                {"text": "Below the line, fewer degrees from an end means less far down. The point at 340° is higher: sin 340° = − sin 20°, which is more than − sin 70°.", "show": [[340], [250]]},
            ],
        },
    },
    {
        "id": "full-turn-400",
        "skill": "full-turn",
        "title": "More than a full turn",
        "prompt": "The point keeps turning beyond 360°: it simply goes round again. Which of these equals sin 400°? Here − sin 40° means the height at 40° with the opposite sign.",
        "hint": "After a full turn of 360° the point is back where it started, and everything repeats.",
        "answer": {
            "kind": "choice",
            "options": options(("p40", "sin 40°"), ("m40", "− sin 40°"), ("p50", "sin 50°"), ("zero", "0")),
            "correct": "p40",
        },
        "ladder": {
            "focus": "How many degrees beyond one full turn is 400°?",
            "examples": [{"text": "Take sin 450°. 450° is a full turn, 360°, and 90° more. The point is back at 90°, at the top: sin 450° = sin 90° = 1."}],
            "solution_steps": [
                "400° is 360° and 40° more.",
                "After the full turn the point is back at the start and then goes on by 40°, so it has the height of the point at 40°: sin 400° = sin 40°.",
            ],
        },
    },
    {
        "id": "same-height-30",
        "skill": "same-height",
        "title": "Angles with the same height",
        "prompt": "Select every angle whose point is at the same height as the point at 30°.",
        "hint": "Two things must agree: the side of the centre line, and how many degrees the angle is from the nearest end of it. A mirror image left to right keeps both; a full turn brings the point back.",
        "answer": {
            "kind": "multi_select",
            "options": options(("a150", "150°"), ("a210", "210°"), ("a330", "330°"), ("a390", "390°")),
            "correct": ["a150", "a390"],
        },
        "misconceptions": [{
            "tag": "reflect-across-horizontal-axis",
            "repair": "Look at 330° again. Is its point above the centre line or below it?",
            "answers": [["a330"], ["a150", "a330"]],
        }],
        "ladder": {
            "focus": "For each angle find where its point is: which half of the circle, and how many degrees from the nearest end of the centre line.",
            "examples": [{"text": "Take the point at 70°. The point at 110° is its mirror image left to right (180 − 70), so it is equally high. The point at 290° is 70° from an end of the centre line too, but in the lower half: as far below the line as the first is above it, so not the same height."}],
            "solution_steps": [
                "150° is 30° before 180° and in the upper half: the same height.",
                "210° and 330° are also 30° from an end of the centre line, but in the lower half: their height is −0.5, not 0.5.",
                "390° is a full turn and 30° more: the point is back at 30°. So the answer is 150° and 390°: the mirror image and the full turn.",
            ],
        },
    },
    {
        "id": "wave-trace",
        "skill": "read-height",
        "objective": "measure",
        "evidence": "formative",
        "open": ALL_OPEN,
        "title": "From the circle to the wave",
        "intro": [
            {"text": "Watch the picture on the right while the point turns. It records the height of the point at every angle it has passed.", "show": [[90]]},
            {"text": "The record is a wave. It makes a hill while the point is in the upper half of the circle, where the heights are positive.", "show": [[180]]},
            {"text": "Then it makes a valley while the point is in the lower half, where they are negative. One full turn draws one full wave.", "show": [[360]]},
        ],
        "prompt": "The point at 30° has height 0.5. At which other angle between 0° and 360° is the wave at height 0.5? Turn the point to find it.",
        "hint": "The hill of the wave is symmetrical: it rises from 0° to 90° exactly as it falls from 90° to 180°.",
        "scene": {
            "kind": "unit_circle",
            "params": [0],
            "table": {
                "caption": "Height of the point against its angle",
                "columns": ["angle (degrees)", "height (sine)"],
                "rows": [[0, 0], [30, 0.5], [90, 1], [180, 0], [210, -0.5], [270, -1], [330, -0.5], [360, 0]],
            },
        },
        "answer": {"kind": "integer", "value": 150},
        "ladder": {
            "focus": "Find height 0.5 on the rising side of the hill, then look across the hill at the same level.",
            "solution_steps": [
                {"text": "On the way up the wave is at 0.5 when the angle is 30°, which is 30° after the start of the hill.", "show": [[30]]},
                {"text": "The hill is symmetrical, so on the way down it is at 0.5 again 30° before the end of the hill, which is at 180°.", "show": [[150], [30]]},
                {"text": "180 − 30 = 150, so the angle is 150°. On the circle, 30° and 150° are the two mirror-image points with the same height.", "show": [[150], [30]]},
            ],
        },
    },
    {
        "id": "wave-below",
        "skill": "signed-height",
        "role": "practice",
        "requires": ["wave-trace"],
        "title": "The valley of the wave",
        "prompt": "Think of one full turn, from 0° to 360°. For which angles is the wave below its centre line?",
        "hint": "Match the wave to the circle: in which half of the circle is the point while the wave is in its valley?",
        "answer": {
            "kind": "choice",
            "options": options(
                ("a", "Between 0° and 180°"),
                ("b", "Between 90° and 270°"),
                ("c", "Between 180° and 360°"),
                ("d", "Between 270° and 360° only"),
            ),
            "correct": "c",
        },
        "misconceptions": [{
            "tag": "left-means-negative",
            "repair": "Check one angle from your answer: at 120°, is the point above the centre line or below it?",
            "answers": ["b"],
        }],
        "ladder": {
            "focus": "Pick one angle from each offered range and decide whether its point is above or below the centre line.",
            "examples": [{"text": "A different question: where is the wave highest? The point on the circle is highest at the top, a quarter turn from the start, so the wave has its peak at 90°. In the same way each feature of the wave comes from a position on the circle."}],
            "solution_steps": [
                "The wave is in its valley while the point is in the lower half of the circle.",
                "The point enters the lower half after half a turn and leaves it at the full turn, so the valley is the second half of the turn.",
            ],
        },
    },
]

# The checks of what the lesson builds on are offered on demand: they are on no path.
for task in LESSON:
    if task["id"].startswith("probe-"):
        task["optional"] = True

# The rest of the lesson is one path: each task requires the one before it.
PATH = [t for t in LESSON if not t.get("optional")]
for before, task in zip(PATH, PATH[1:]):
    task.setdefault("requires", [before["id"]])

STORIES = [
    # ---------------------------------------------------------------- application stories
    {
        "id": "apply-wheel",
        "skill": "signed-height",
        "role": "application",
        "title": "A marker on a wheel",
        "prompt": "A wheel turns about a fixed axle and is seen from the side. A marker is painted on its rim. The marker's angle is counted counterclockwise from the position where it is level with the axle, to the right of it. Four snapshots show the marker at 40°, 115°, 165° and 275°. Arrange the marker's heights in the four snapshots, together with the height of the axle, by height, the lowest at the bottom and the highest at the top.",
        "hint": "The marker goes round a fixed centre at a fixed distance. Which picture from the lesson does that match, and what plays the part of the centre line?",
        "answer": sequence(
            [("w40", "Marker at 40°"), ("w115", "Marker at 115°"), ("w165", "Marker at 165°"), ("w275", "Marker at 275°"), ("axle", "The axle")],
            ["w275", "axle", "w165", "w40", "w115"],
        ),
        "ladder": {
            "focus": "What stays fixed while the marker moves, and what does the marker's height get compared with?",
            "examples": [{"text": "A valve on a bicycle wheel is at 200°, counted the same way. That is 20° beyond half a turn, so the valve is a little lower than the hub. At 100° it would be high above the hub, close to the top of the wheel."}],
            "solution_steps": [
                "The rim is a circle around the axle, so the marker's height relative to the axle behaves like the height of the point on the circle. The level of the axle is the centre line.",
                "Lower than the axle (more than 180°): only the marker at 275°.",
                "Higher than the axle: 165° is 15° from the nearest level position, 40° is 40° from it, 115° is 65° from it. The further from the level position, the higher.",
                "From the bottom up: marker at 275°, the axle, marker at 165°, marker at 40°, marker at 115°.",
            ],
        },
    },
    {
        "id": "apply-push",
        "skill": "signed-height",
        "role": "application",
        "title": "Four gusts on a drone",
        "prompt": "A drone hovers in place and is seen from the side. In four trials a gust pushes it with the same strength, each time in another direction. The direction is an angle counted counterclockwise from pointing straight to the right. The directions are 15°, 110°, 215° and 310°. Each gust moves the drone up or down by some amount. Arrange the four gusts, together with a gust that moves it neither up nor down, by how far they move it up: the gust that moves it down the most at the bottom, the one that moves it up the most at the top.",
        "hint": "Draw each gust as an arrow of the same length from one point. Only the up-or-down part of each arrow matters here.",
        "answer": sequence(
            [("g15", "Gust at 15°"), ("g110", "Gust at 110°"), ("g215", "Gust at 215°"), ("g310", "Gust at 310°"), ("none", "Neither up nor down")],
            ["g310", "g215", "none", "g15", "g110"],
        ),
        "ladder": {
            "focus": "Where do the tips of arrows of equal length from one point lie?",
            "examples": [{"text": "A gust at 90° points straight up: all of it moves the drone up. A gust at 180° points straight to the left: it moves the drone neither up nor down. A gust at 260° points almost straight down, so it moves the drone down strongly."}],
            "solution_steps": [
                "The tips of the four arrows lie on a circle around their common start; how far a gust moves the drone up or down is the height of its tip.",
                "Downwards (more than 180°): 215° is 35° from the nearest level direction, 310° is 50° from it, so the gust at 310° pushes down the most, then the gust at 215°.",
                "Upwards: 15° is 15° from the level direction, 110° is 70° from it, so the gust at 110° pushes up the most.",
                "From the bottom up: gust at 310°, gust at 215°, neither, gust at 15°, gust at 110°.",
            ],
        },
    },
    # ---------------------------------------------------------------- development test reserve
    {
        "id": "dev-reserve-high-bar",
        "skill": "signed-height",
        "role": "reserve",
        "context": "dev-high-bar",
        "title": "A new situation",
        "prompt": "A gymnast swings around a high bar with her body straight, gripping the bar with her hands. She is seen from the side. Take the straight line from the bar to her feet: its angle is counted counterclockwise from the position where her feet are level with the bar, to the right of it. Four photographs show that angle at 50°, 165°, 215° and 290°. Arrange the heights of her feet in the four photographs, together with the height of the bar, by height, the lowest at the bottom and the highest at the top.",
        "hint": "No hint is available during a check.",
        "answer": sequence(
            [("g50", "Feet at 50°"), ("g165", "Feet at 165°"), ("g215", "Feet at 215°"), ("g290", "Feet at 290°"), ("bar", "The bar")],
            ["g290", "g215", "bar", "g165", "g50"],
        ),
    },
]

TASKS = LESSON + STORIES

PACK = {
    "schema": 3,
    "id": "atlas.sine.v3-draft",
    "rev": 1,
    "locale": "en",
    "title": "Sine: the signed height of a point on a circle",
    "goals": ["wave-trace"],
    "skills": [
        {"id": "locate-angle", "title": "Find the point for an angle"},
        {"id": "height-grows", "title": "Compare heights by distance from the centre line", "requires": ["locate-angle"]},
        {"id": "read-height", "title": "Read the height of the point as the sine", "requires": ["locate-angle"]},
        {"id": "exact-values", "title": "Know sin 30°, sin 45° and sin 60°", "requires": ["read-height"]},
        {"id": "signed-height", "title": "Decide the signed height from the angle", "requires": ["locate-angle", "height-grows", "read-height"]},
        {"id": "same-height", "title": "Find angles with the same height", "requires": ["read-height"]},
        {"id": "full-turn", "title": "A full turn brings the point back", "requires": ["read-height"]},
    ],
    "hypotheses": [
        {
            "tag": "left-means-negative",
            "skill": "signed-height",
            "contrast_prompt": "Take two points equally far above the centre line, one on the left of the circle and one on the right. Do their heights agree?",
            "rule": {"name": "measure", "of": "sine_left_negative"},
        },
        {
            "tag": "distance-unsigned",
            "skill": "signed-height",
            "contrast_prompt": "Take a point and the point exactly opposite it, straight through the centre. What is the same about their heights, and what is different?",
            "rule": {"name": "abs"},
        },
        {
            "tag": "height-from-bottom",
            "skill": "signed-height",
            "contrast_prompt": "Where on this circle is the height zero?",
            "rule": {"name": "offset", "by": 1},
        },
    ],
    "families": [
        {
            "id": "signed-height.order",
            "skill": "signed-height",
            "primary": True,
            "title": "Order four heights and the centre line",
            "model": "unit_circle",
            "params": {"angles": {"values": [list(s) for s in ORDER_SETS]}},
            "variant_key": {"name": "quadrant_rank", "args": ["angles"]},
            "prompt": "Arrange the four heights and the centre line by height, the lowest at the bottom and the highest at the top: {angles|sin {}°}, and 0 (the centre line).",
            "hint": "The centre line splits the circle into an upper half, where heights are positive, and a lower half, where they are negative and so lower than 0. Decide which half each angle lands in. Then compare, separately above and below, how many degrees each angle is from the nearest end of the centre line: more degrees means nearer the top or the bottom.",
            "answer": {
                "kind": "sequence",
                "oracle": {"name": "order_by", "of": "sine_height", "args": ["angles"]},
                "item": "sin {}°",
                "separator": {"key": "zero", "text": "0 (centre line)", "value": 0},
            },
            "open": [],
            "ladder": LADDER_ORDER,
        },
        {
            "id": "signed-height.reduce",
            "skill": "signed-height",
            "role": "practice",
            "title": "Rewrite with an angle below 90°",
            "params": {
                "ref": {"values": list(range(10, 85, 5))},
                "quadrant": {"values": [2, 3, 4]},
            },
            "derive": {"angle": {"name": "quadrant_angle", "args": ["ref", "quadrant"]}},
            "variant_key": ["ref", "quadrant"],
            "prompt": "Write sin {angle}° using an angle between 0° and 90°: choose the sign and type the angle.",
            "hint": "A point is as far from the centre line as the point whose angle is its distance, in degrees, from the nearest end of the line. \"+ sin\" means the same height as that point; \"− sin\" means as far below the centre line as that point is above it.",
            "answer": {
                "kind": "composite",
                "parts": [
                    {
                        "name": "sign",
                        "label": "Sign",
                        "answer": {
                            "kind": "choice",
                            "oracle": {"name": "sign_of", "of": "sine_height", "args": ["angle"]},
                            "options": options(("plus", PLUS), ("minus", MINUS)),
                            "signs": {"negative": "minus", "positive": "plus"},
                        },
                    },
                    {
                        "name": "reference",
                        "label": "Angle in degrees",
                        "given": True,
                        "answer": {"kind": "integer", "param": "ref"},
                    },
                ],
            },
            "open": [],
            "ladder": LADDER_REDUCE,
        },
        {
            "id": "signed-height.sign",
            "skill": "signed-height",
            "role": "practice",
            "title": "Positive, negative or zero",
            "params": {"angle": {"values": SIGN_ANGLES}},
            "variant_key": ["angle"],
            "prompt": "Is sin {angle}° positive, negative or zero?",
            "hint": "Angles from 0° to 180° sweep the upper half of the circle, angles from 180° to 360° the lower half. Above the centre line a height is positive, below it negative, on the line zero.",
            "answer": {
                "kind": "choice",
                "oracle": {"name": "sign_of", "of": "sine_height", "args": ["angle"]},
                "options": options(("pos", "Positive"), ("neg", "Negative"), ("zero", "Zero")),
                "signs": {"negative": "neg", "zero": "zero", "positive": "pos"},
            },
            "open": [],
            "legacy_ids": ["sign-210"],
            "ladder": LADDER_SIGN,
        },
    ],
    "tasks": TASKS,
}

if __name__ == "__main__":
    text = json.dumps(PACK, ensure_ascii=False, indent=2) + "\n"
    assert "—" not in text
    with open(OUT, "w", encoding="utf-8") as f:
        f.write(text)
    keys = {key(s) for s in ORDER_SETS}
    print(f"{OUT}: {len(ORDER_SETS)} order sets, {len(keys)} structure keys", file=sys.stderr)
    print(json.dumps(ORDER_STATS), file=sys.stderr)

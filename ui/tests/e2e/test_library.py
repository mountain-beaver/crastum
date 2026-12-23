"""Library (D4): built-in sources, imported text with a preview before attach, notes."""

from __future__ import annotations

import pytest

from support import BROWSERS, VIEWPORTS, active, horizontal_overflow, open_app, run_axe, shot, wait_settled

FILE = "[data-testid=library-file]"
SAMPLE = "# Cone volume\n\nV = (1/3) π r² h\n\n<b>not markup</b> and <script>window.__ran = true</script>\n"


def params(*browsers):
    return [pytest.param(b, id=b, marks=pytest.mark.xdist_group(b)) for b in browsers]


def lib(launch, origin, browser_name, route="library/sources", viewport=(1440, 900), **kw):
    touch = kw.pop("touch", viewport[0] < 800)
    return open_app(launch(browser_name), origin, viewport=viewport, route=route, touch=touch, **kw)


def choose(page, name, data: bytes, mime="text/plain"):
    page.set_input_files(FILE, files=[{"name": name, "mimeType": mime, "buffer": data}])


def status(page) -> str:
    return page.locator("[data-testid=library-status]").inner_text().strip()


def attach(page, name="cone.md", text=SAMPLE):
    choose(page, name, text.encode(), "text/markdown")
    sheet = page.get_by_role("dialog", name=f"Attach {name}?")
    sheet.wait_for(state="visible")
    wait_settled(page)
    sheet.get_by_role("button", name="Attach to library").click()
    sheet.wait_for(state="hidden")


# ---------------------------------------------------------------- sources


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_sources_grouped_by_subject_and_open_lessons(launch, origin, shots, browser_name):
    ctx, page, guard = lib(launch, origin, browser_name)
    try:
        heads = page.locator("section.group h2").all_inner_texts()
        assert heads == ["Mathematics", "Physics", "Computer science"], heads
        rows = page.locator("#main").get_by_role("button", name="Shifting a parabola")
        assert rows.count() == 1
        rows.first.click()
        page.locator("[data-testid=shell][data-route=lesson]").wait_for()
        assert page.get_attribute("[data-testid=shell]", "data-thread") == "t-parabola"
        guard.check()
    finally:
        ctx.close()


# ---------------------------------------------------------------- notes


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_notes_by_topic_and_empty_state(launch, origin, shots, browser_name):
    ctx, page, guard = lib(launch, origin, browser_name, route="library/notes")
    try:
        rows = page.locator("[data-testid=notes-list] .row")
        assert rows.count() == 3
        # Stage 02: real notes, newest first (the seed wrote sine, parabola, then ohm).
        assert [r.inner_text().split("\n")[0] for r in rows.all()] == ["Ohm’s law", "Shifting a parabola", "Sine and the unit circle"]
        assert "sin θ is the height" in rows.last.inner_text()
        page.locator("#main").get_by_role("button", name="Ohm’s law").click()
        page.locator("[data-testid=shell][data-route=lesson]").wait_for()
        assert page.get_attribute("[data-testid=shell]", "data-thread") == "t-ohm"
        guard.check()
    finally:
        ctx.close()
    # No saved notes: the shared empty row (D-55) with an action that says what it starts.
    ctx, page, guard = lib(launch, origin, browser_name, route="library/notes", seeded=False)
    try:
        empty = page.locator("[data-testid=empty]")
        assert empty.count() == 1 and "No notes yet" in empty.inner_text()
        shot(page, shots / f"library/{browser_name}-notes-empty.png", guard)
        empty.get_by_role("button", name="Write a note in the lesson").click()
        page.locator("[data-testid=shell][data-route=lesson]").wait_for()
        guard.check()
    finally:
        ctx.close()


# ---------------------------------------------------------------- imported text


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
@pytest.mark.parametrize("viewport", [(1440, 900), (393, 873)], ids=["desktop", "phone"])
def test_import_preview_then_attach_then_remove(launch, origin, shots, browser_name, viewport):
    ctx, page, guard = lib(launch, origin, browser_name, route="library/imported", viewport=viewport)
    try:
        empty = page.locator("[data-testid=empty]")
        assert "Nothing imported yet" in empty.inner_text()
        assert empty.get_by_role("button", name="Choose a file").is_visible()
        shot(page, shots / f"library/{browser_name}-{viewport[0]}-imported-empty.png", guard)

        # Preview first: nothing is saved until Attach.
        choose(page, "cone.md", SAMPLE.encode(), "text/markdown")
        sheet = page.get_by_role("dialog", name="Attach cone.md?")
        sheet.wait_for(state="visible")
        wait_settled(page)
        text = page.locator("[data-testid=preview-text]")
        assert "V = (1/3) π r² h" in text.inner_text()
        assert "<b>not markup</b>" in text.inner_text(), "imported text must render as plain text"
        assert text.locator("b, script").count() == 0
        assert page.evaluate("window.__ran === undefined")
        assert "characters" in page.locator("[data-testid=preview-stats]").inner_text()
        assert active(page)["text"] == "Cancel", "initial focus is the least destructive button"
        shot(page, shots / f"library/{browser_name}-{viewport[0]}-preview.png", guard)
        sheet.get_by_role("button", name="Cancel").click()
        sheet.wait_for(state="hidden")
        assert page.locator("[data-testid=imported-list]").count() == 0
        assert page.evaluate("localStorage.getItem('atlas.demo.library.imported')") is None

        attach(page)
        assert "cone.md attached" in status(page)
        rows = page.locator("[data-testid=imported-list] .row")
        assert rows.count() == 1 and "cone.md" in rows.first.inner_text()
        assert active(page)["text"] == "Import text", f"focus after attach: {active(page)}"
        shot(page, shots / f"library/{browser_name}-{viewport[0]}-imported.png", guard)

        # Survives a reload (saved on this device).
        page.reload(wait_until="load")
        page.wait_for_selector("[data-testid=shell][data-ready=true]")
        page.goto(origin + "/?route=library/imported")
        page.wait_for_selector("[data-testid=imported-list] .row")

        # Open, then remove.
        page.get_by_role("button", name="cone.md").click()
        view = page.get_by_role("dialog", name="cone.md")
        view.wait_for(state="visible")
        wait_settled(page)
        assert active(page)["text"] == "Close"
        view.get_by_role("button", name="Remove from library").click()
        view.wait_for(state="hidden")
        assert "cone.md removed" in status(page)
        assert "Nothing imported yet" in page.locator("[data-testid=empty]").inner_text()
        assert active(page)["text"] == "Import text", f"focus after remove: {active(page)}"
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_import_rejections(launch, origin, shots, browser_name):
    ctx, page, guard = lib(launch, origin, browser_name, route="library/imported")
    try:
        choose(page, "slides.pdf", b"%PDF-1.4", "application/pdf")
        page.locator("[data-testid=library-status] .notice").wait_for()
        assert "slides.pdf is not a TXT or MD file" in status(page)

        choose(page, "big.txt", b"a" * (256 * 1024 + 1))
        page.locator("[data-testid=library-status]", has_text="big.txt").wait_for()
        assert "larger than 256 KiB" in status(page)

        choose(page, "binary.txt", b"\xff\xfe\x00\x80\x81")
        page.locator("[data-testid=library-status]", has_text="binary.txt").wait_for()
        assert "Could not read binary.txt" in status(page)

        choose(page, "empty.md", b"  \n\n")
        page.locator("[data-testid=library-status]", has_text="empty.md").wait_for()
        assert "Could not read empty.md" in status(page)
        shot(page, shots / f"library/{browser_name}-error.png", guard)
        assert page.locator("[data-testid=empty]").count() == 1, "a rejected file must not be attached"

        attach(page, "one.txt", "same text")
        choose(page, "copy.txt", b"same text")
        page.locator("[data-testid=library-status]", has_text="already in your library").wait_for()
        assert page.locator("[data-testid=imported-list] .row").count() == 1
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params("chromium", "webkit"))
def test_status_region_is_mounted_before_the_message(launch, origin, browser_name):
    ctx, page, guard = lib(launch, origin, browser_name, route="library/imported")
    try:
        region = page.locator("[data-testid=library-status]")
        assert region.get_attribute("role") == "status"
        assert region.inner_text().strip() == ""
        choose(page, "x.pdf", b"x")
        page.locator("[data-testid=library-status] .notice").wait_for()
        assert page.locator("[data-testid=library-status]").evaluate("e => e.isConnected")
        guard.check()
    finally:
        ctx.close()


# ---------------------------------------------------------------- screenshots, axe, layout


@pytest.mark.parametrize("theme", ["dark", "light"])
@pytest.mark.parametrize("viewport", [(1440, 900), (393, 873)], ids=["desktop", "phone"])
def test_library_screenshots(launch, origin, shots, theme, viewport):
    ctx, page, guard = lib(launch, origin, "chromium", viewport=viewport, theme=theme, reduced_motion="reduce")
    try:
        from support import goto

        for route in ("library/sources", "library/notes"):
            goto(page, origin, route)
            wait_settled(page, 200)
            assert not horizontal_overflow(page)
            shot(page, shots / f"library/{theme}-{viewport[0]}-{route.split('/')[1]}.png", guard)
        goto(page, origin, "library/imported")
        attach(page)
        wait_settled(page, 200)
        shot(page, shots / f"library/{theme}-{viewport[0]}-imported-list.png", guard)
        guard.check()
    finally:
        ctx.close()


@pytest.mark.xdist_group("chromium")
@pytest.mark.parametrize("theme", ["dark", "light"])
@pytest.mark.parametrize("viewport", [(360, 800), (1440, 900)], ids=["360", "1440"])
def test_library_axe_with_open_sheet(launch, origin, theme, viewport):
    ctx, page, guard = lib(launch, origin, "chromium", route="library/imported", viewport=viewport, theme=theme, bypass_csp=True)
    try:
        choose(page, "cone.md", SAMPLE.encode(), "text/markdown")
        page.get_by_role("dialog", name="Attach cone.md?").wait_for(state="visible")
        wait_settled(page)
        assert run_axe(page) == []
        page.get_by_role("button", name="Attach to library").click()
        page.get_by_role("dialog").wait_for(state="hidden")
        page.get_by_role("button", name="cone.md").click()
        page.get_by_role("dialog", name="cone.md").wait_for(state="visible")
        wait_settled(page)
        assert run_axe(page) == []
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
@pytest.mark.parametrize("viewport", VIEWPORTS, ids=[f"{w}x{h}" for w, h in VIEWPORTS])
def test_library_routes_fit_every_viewport(launch, origin, browser_name, viewport):
    from support import goto

    ctx, page, guard = lib(launch, origin, browser_name, viewport=viewport)
    try:
        for route in ("library/sources", "library/notes", "library/imported"):
            goto(page, origin, route)
            assert not horizontal_overflow(page), f"{route}: {horizontal_overflow(page)}"
            btn = page.get_by_role("button", name="Import text")
            assert btn.is_visible()
            if viewport[0] < 800 and browser_name != "firefox":
                box = btn.bounding_box()
                assert box["height"] >= 43.5, f"Import text hit area {box}"
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_long_names_are_shortened_and_survive_reload(launch, origin, browser_name):
    ctx, page, guard = lib(launch, origin, browser_name, route="library/imported")
    try:
        choose(page, "n" * 250 + ".md", b"long name text", "text/markdown")
        sheet = page.get_by_role("dialog")
        sheet.wait_for(state="visible")
        wait_settled(page)
        page.get_by_role("button", name="Attach to library").click()
        sheet.wait_for(state="hidden")
        page.goto(origin + "/?route=library/imported")
        page.wait_for_selector("[data-testid=imported-list] .row")
        title = page.locator("[data-testid=imported-list] .row .title").inner_text()
        assert len(title) <= 200 and title.endswith(".md") and "\u2026" in title, title
        guard.check()
    finally:
        ctx.close()


BAD_STORED = (
    "try{localStorage.setItem('atlas.demo.library.imported', JSON.stringify(["
    "{id:'a',name:'bad-date.txt',text:'x',added:1e20},"
    "{id:'b',name:'kept.txt',text:'kept text',added:Date.now()},"
    "{id:'b',name:'same-id.txt',text:'other',added:Date.now()}"
    "]))}catch(e){}"
)


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_damaged_stored_entries_are_dropped_one_by_one(launch, origin, browser_name):
    ctx, page, guard = lib(launch, origin, browser_name, route="library/imported", init_script=BAD_STORED)
    try:
        rows = page.locator("[data-testid=imported-list] .row")
        rows.first.wait_for()
        assert rows.count() == 1 and "kept.txt" in rows.first.inner_text()
        guard.check()
    finally:
        ctx.close()

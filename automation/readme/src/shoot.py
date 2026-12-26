"""One command from a built app to the finished README d: new screens, pictures, text, preview.
   ./sh python shoot.py --suites DIR                 en and ru, DIR holds dist, dist-app, dist-desktop and fixture_host
   ./sh python shoot.py --suites DIR --lang en,ru    another build, chosen languages
   ./sh python shoot.py --lang en --no-screens       only pictures, text and preview from the screens already taken
   ./sh python shoot.py --check                      only measures every string of text/*.json"""
import argparse, os, shutil, subprocess, sys
from pathlib import Path
SRC = Path(__file__).resolve().parent; R = SRC.parent
SCREENS = {"zh-CN": "en"}                                # the app has no such interface: English pictures
a = argparse.ArgumentParser(); a.add_argument("--suites"); a.add_argument("--lang", default="en,ru")
a.add_argument("--no-screens", action="store_true"); a.add_argument("--check", action="store_true"); a = a.parse_args(); langs = a.lang.split(",")
def run(*cmd, **env): subprocess.run([str(c) for c in cmd], cwd=SRC, check=True, env={**os.environ, **{k: str(v) for k, v in env.items()}})
if a.check:
    for f in sorted((SRC / "text").glob("*.json")): run(sys.executable, "art_d.py", "--check", README_LANG=f.stem, SHOTS_LANG="en")
    sys.exit()
if not a.no_screens:
    assert a.suites, "name the build: --suites DIR"
    # A copy: the tests may rebuild their folder while the pictures are taken.
    here = R / "raw" / f"build-{os.getpid()}"; here.mkdir(parents=True)
    for d in ("dist", "dist-app", "dist-desktop"): shutil.copytree(Path(a.suites) / d, here / d)
    shutil.copy2(Path(a.suites) / "fixture_host", here / "fixture_host"); print("build", here, flush=True)
    for l in sorted({SCREENS.get(l, l) for l in langs}):
        (R / "raw" / f"d-{l}").mkdir(parents=True, exist_ok=True)
        run(sys.executable, "d_scenes.py", README_LANG=l, README_DIST=here / "dist"); run(SRC / "chat/run.sh", README_LANG=l, README_SUITES=here)
for l in langs: run(sys.executable, "art_d.py", README_LANG=l, SHOTS_LANG=SCREENS.get(l, l))
run(sys.executable, "build_d.py", *langs); run(sys.executable, "preview_d.py", *langs)

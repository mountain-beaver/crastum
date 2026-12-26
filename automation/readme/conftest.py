"""The fixtures of the `mvp2` suite, for record.py."""
import importlib.util
import sys
from pathlib import Path
ROOT = Path(__file__).resolve().parents[2]
M = ROOT / "ui/tests/mvp2"
sys.path.insert(0, str(M))
spec = importlib.util.spec_from_file_location("mvp2_conftest", M / "conftest.py")
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)
for n in ("pytest_addoption runs_root run_dir playwright_instance launch open_model host_factory host").split():
    globals()[n] = getattr(c, n)

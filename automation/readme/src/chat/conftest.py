"""The fixtures of the mvp2 suite (real host, disposable profile, loopback model), reused as they are."""
import importlib.util, sys
from pathlib import Path
P = f"{Path(__file__).resolve().parents[4]}/ui/tests/mvp2/"
spec = importlib.util.spec_from_file_location("mvp2_conftest", P + "conftest.py")
m = importlib.util.module_from_spec(spec); sys.modules["mvp2_conftest"] = m; spec.loader.exec_module(m)
for n in ("pytest_addoption","runs_root","run_dir","playwright_instance","launch","open_model","host_factory","host"): globals()[n] = getattr(m, n)

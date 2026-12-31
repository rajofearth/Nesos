"""Summarize a single fixed-view --smoke --profile run after warmup."""
from pathlib import Path
import re
import statistics
import sys

path = Path(sys.argv[1]) if len(sys.argv)>1 else max(Path("logs").glob("*.log"),key=lambda p:p.stat().st_mtime)
lines = [line for line in path.read_text(encoding="utf8").splitlines() if line.startswith("t=")]
if len(lines)<53:
    raise SystemExit("Expected 53 samples. Pass a completed --profile log path.")
for label,start,end in [("Full scene",11,16),("Single fog step",20,23),("No shadows",27,30),("No grass",34,37),("No pine crowns",41,44),("No water surface",48,51)]:
    samples = lines[start-1:end]
    ms = [float(re.search(r"([0-9.]+) ms",s)[1]) for s in samples]
    print(f"{label:20} {statistics.median(ms):6.1f} ms")

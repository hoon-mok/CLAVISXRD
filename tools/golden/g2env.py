# SPDX-License-Identifier: Apache-2.0
"""Import GSAS-II for golden-data generation, isolated from any personal config.

Runs only inside the `gsas2-golden` conda environment (see env.md).
"""
from GSASII import GSASIIpath

GSASIIpath.configDict = {"debug": False, "Multiprocessing_cores": 1}
GSASIIpath.LoadConfig = lambda *a, **k: None

from GSASII import GSASIIscriptable as G2sc  # noqa: E402
from GSASII import GSASIIpwd as G2pwd  # noqa: E402

if not hasattr(G2pwd, "pyd"):
    raise SystemExit("GSAS-II pypowder extension is not loaded; profile calculations unavailable")

G2sc.SetPrintLevel("none")

__all__ = ["G2sc", "G2pwd", "GSASIIpath"]

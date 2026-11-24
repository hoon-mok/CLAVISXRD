# MD structure fixtures

GROMACS `.gro` frames used to test the MD (P1 supercell) path. Copied unchanged from the
ClavisCage repository (same authors), `web-app/wasm-engine/tests/fixtures/`, at ClavisCage
commit `3c29062`.

| File | Source | Content | sha256 |
|------|--------|---------|--------|
| `sI_222.gro` | `benchmark/sI_222.gro` | GenIce2 2.2.13.1 `CS1 --rep 2 2 2 --seed 1000 --water tip3p`, 368 waters, cubic | `189df1ac…6df4` |
| `sII_222.gro` | `benchmark/sII_222.gro` | GenIce2 `CS2`, same options, 1088 waters, cubic | `cd73a7a0…bb18` |
| `sH_222.gro` | `benchmark/sH_222.gro` | GenIce2 `sH`, same options, 544 waters, hexagonal (9-value box line) | `9b52c501…a03d` |
| `Ih_332.gro` | `benchmark/Ih_332.gro` | GenIce2 `1h --rep 3 3 2`, 288 waters, orthorhombic | `713d5952…92cb` |
| `222_S1_inputH2O.gro` | `crystals/222_S1_inputH2O.gro` | sI 2×2×2 MD frame, TIP4P-type water with `MW4` virtual sites (368), velocities included | `fa8bf20e…d6e5` |

Generated here (2026-11-19), with GenIce2 2.2.13.1 installed by `uv pip install genice2==2.2.13.1`
in a temporary virtual environment that was deleted after use:

| File | Command | Content | sha256 |
|------|---------|---------|--------|
| `sI_CH4_222.gro` | `genice2 CS1 --rep 2 2 2 --seed 1000 --format gromacs --water tip3p -g 12=ch4 -g 14=ch4` | 368 waters and 64 all-atom CH₄ (one per cage), 1424 atoms | `a7848acc…412e` |

With guests, GenIce2 2.2.13.1 does not repeat byte for byte under the same seed (water positions
differ slightly between runs), so this file is the fixed input; regenerating it means regenerating
the MD golden files too.

GenIce2 (https://github.com/vitroid/GenIce, MIT licence) writes ideal crystals: oxygens on the
lattice, one hydrogen arrangement obeying the ice rules, fixed by the seed. The structures are
generated data, not GenIce source code.

Trajectories (added 2026-11-25):

| File | Source | Content | sha256 |
|------|--------|---------|--------|
| `native_pair.trr`, `.xtc`, `.tpr` | ClavisCage `web-app/frontend/tests/fixtures/gromacs/` (same authors), unchanged | one water, the same frames in both formats, and its run input (GROMACS 2026.2) | `e407af23…`, `239786df…`, `0c6a56f9…` |
| `sH_222.xtc` | written here by `gmx trjconv` (GROMACS 2026.2) | `sH_222.gro` moved by a fixed formula, 3 frames of 1632 atoms, hexagonal box, precision 1000 | `ca0f1a01…` |
| `wide.xtc` | written here by `gmx trjconv` | 20 atoms over a wide range, precision 10⁶ | `e71ebb8f…` |

The formulas of the two written files are in the tests of `src/traj/xtc.rs`.

Full hashes: `shasum -a 256 fixtures/md/*`.

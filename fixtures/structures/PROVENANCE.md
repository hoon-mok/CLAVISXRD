# Reference structure provenance

| File | Structure | Source | Licence | Bytes | sha256 |
| --- | --- | --- | --- | --- | --- |
| `sI-CH4.cif`, `sII-THF.cif`, `sH-Xe-NH.cif`, `Ih.cif` | Hydrate and ice phases | Exported by `tools/golden/make_golden.py` from the lab-refined Rietveld_Automation projects | Apache-2.0 (this repository) | — | `fixtures/golden/manifest.json` |
| `TBAB-P-4.cif` | Tetrabutylammonium bromide ionic clathrate hydrate, tetragonal P-4, 150 K | COD 1512260, <https://www.crystallography.net/cod/1512260.cif>; Rodionova et al., *J. Phys. Chem. B* 117 (2013) 10677, doi:10.1021/jp406082z | Public domain (COD) | 31482 | `f9a630346758b631c7b3824e225a0ee21fb26d1f104a71aee76ed4bd8cd642b3` |
| `CO2-I.cif` | Carbon dioxide I (dry ice), cubic Pa-3, 293 K at 1.0 GPa | COD 2007414, <https://www.crystallography.net/cod/2007414.cif>; Downs and Somayazulu, *Acta Cryst. C* 54 (1998) 897, doi:10.1107/S0108270198001140 | Public domain (COD) | 5752 | `19faa14d06f38a57e44c514e5edb25d16d1389f2c97ef619d77f7a7b1082cdc7` |
| `TBPB-Pmma.cif` | Tetrabutylphosphonium bromide semiclathrate hydrate (TBPB·38H2O), orthorhombic Pmma, 100 K | CSD deposition CCDC 960764, doi:10.5517/cc117rdf; publication doi:10.1039/C3CE41942H (2014). Copied unchanged from the project's `Semi-clathrate_Pmma_data.zip` | Redistributed with the owner's approval (2026-11-24); CCDC access policies apply, <http://www.ccdc.cam.ac.uk/access/V1> | 21911 | `8a01b9baac66e04686f58c451818d873bea9b524a0730ba4f11e41472bd066e5` |
| `LaB6.cif` | Lanthanum hexaboride, cubic Pm-3m, the line-profile standard | Written for this repository: cell from the NIST SRM 660c certificate (a = 0.4156826 nm at 22.5 °C); boron z and the displacement parameters as the lab uses them for its LaB6 reference fits | Apache-2.0 (this repository) | — | `fixtures/golden/irf/manifest.json` hashes its goldens |
| `wyckoff.json` | Wyckoff letters, multiplicities and representative points of P m -3 n, F d -3 m (origin choice 2), P 6/m m m, P -4 and P m m a | Typed by hand from the International Tables for Crystallography, Volume A; every entry is checked against the group's operators and against GSAS-II (`fixtures/golden/sites/points.json`) by the tests of `src/refine/sites.rs` | Apache-2.0 (this repository) | — | — |

The three third-party CIFs are kept byte-for-byte as downloaded. Their GSAS-II goldens are in
`fixtures/golden/refs/` (`tools/golden/make_golden_refs.py`).

COD holds no ambient-pressure CO2 entry with refined displacement parameters. The 1920s Pa-3 entries
(COD 1010060, 1010492, 1010498) have no ADPs, so the 1.0 GPa structure stands in for dry ice:
same phase I, a = 5.494 Å instead of about 5.62 Å at ambient pressure.

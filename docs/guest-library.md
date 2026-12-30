# Built-in guest molecules: what was added and on what evidence

This is the record of the guest molecules added to the built-in list in `fixtures/structures/guests.json`.

The built-in list is a convenience. A guest that is not in it comes in as a SMILES string or as a `.pdb`, `.mol`,
`.sdf` or `.xyz` file through the molecule builder, so the list does not limit what the engine can refine.

## Rule for the list

A molecule is in the list only on one of two kinds of evidence, both from sources that were read in full:

- **determined**: a primary paper determines the hydrate structure itself, by X-ray or neutron diffraction or by
  NMR of the double hydrate with xenon.
- **compiled**: Sloan & Koh, *Clathrate Hydrates of Natural Gases*, 3rd ed. (2007), list the molecule with a stated
  structure in their tables of guests (Tables 2.4 to 2.7). Entries the book marks "assumed", leaves blank or
  mentions only in running text are left out.

A structure inferred only from phase equilibria, composition, enthalpy or molecular size does not count by itself.
The column "evidence" says what each source reports and where.

How it was checked: three readers went through the book and 20 papers and recorded structure, cage, help gas,
basis and location per molecule; a fourth, which had not seen the catalogue being written, compared every entry
with those records and went back to the paper text or page image for 22 entries that carry numbers. Every formula
was compared with its structure by program.

## What is in the list

The first eight molecules (CH4, CO2, N2, THF, R22, EtOH, Xe, NH = neohexane) are as before, byte for byte.
78 molecules follow them (50 determined, 28 compiled): 30 gases, 22 liquid or
solid formers of sI and sII, and 26 large-molecule guests of structure H. The source is
`tools/golden/guest_catalogue.json`, and `tools/golden/make_guest_library.py` builds `guests.json` from it.

"Structure" and "cage" say where the literature reports the molecule; "not stated" means no source read says
which cage. The engine does not use these fields: any molecule can be placed in any cage of sI, sII or sH. The
lattice constants are those the sources give and can serve as start values.

### Gases

| name | molecule | formula | structure | cage | help gas | tier | evidence | lattice |
|---|---|---|---|---|---|---|---|---|
| `H2` | hydrogen | H2 | sII | SC, LC (several molecules per cage) | no | determined | sII cell from diffraction at 220 MPa and 234 K, a = 17.047 A; occupancies inferred, not refined (Mao 2002). With THF, sII with H2 in the small cages only (Florusse 2004); Sloan & Koh: p.71 (pdf idx 97) text; p.72 (pdf idx 98) text; p.76 (pdf idx 102) Table 2.4; p.78 (pdf idx 104) Table 2.5a; p.21 (pdf idx 47) text; p.355 (pdf idx 381) Table 6.8 | a = 17.047 A (234 K, 220 MPa) |
| `Ar` | argon | Ar | sII | SC, LC | no | determined | X-ray powder diffraction, sII, a = 17.07 A at 100 K (Davidson 1984); Sloan & Koh: p.76 (pdf idx 102) Table 2.4; p.78 (pdf idx 104) Table 2.5a; p.57 (pdf idx 83) text; p.86 (pdf idx 112) text; p.70 (pdf idx 96) text; p.71 (pdf idx 97) text | a = 17.07 A (100 K) |
| `Kr` | krypton | Kr | sII | SC, LC | no | determined | X-ray and neutron powder diffraction, sII, a = 17.01 A at 5.7 K in D2O (Davidson 1984); Sloan & Koh: p.76 (pdf idx 102) Table 2.4; p.78 (pdf idx 104) Table 2.5a; p.57 (pdf idx 83) text; p.71 (pdf idx 97) text; p.86 (pdf idx 112) text | a = 17.01 A (5.7 K, D2O) |
| `O2` | oxygen | O2 | sII | SC, LC | no | determined | neutron powder Rietveld refinement, sII, a = 17.070 A, small-cage occupancy 0.80 with the large cage held at 1 (Tse 1986); Sloan & Koh: p.76 (pdf idx 102) Table 2.4; p.78 (pdf idx 104) Table 2.5a; p.57 (pdf idx 83) text; p.71 (pdf idx 97) text; p.86 (pdf idx 112) text; p.355 (pdf idx 381) Table 6.8 | a = 17.070 A (5.7 K, D2O) |
| `CO` | carbon monoxide | CO | sI (sII after weeks) | SC, LC | no | determined | sI by diffraction, a = 11.877 A at 90 K (Davidson 1987); sI first and sII after five weeks or more, a = 17.034 A, with the large cage doubly occupied (Zhu 2014) | sI a = 11.877 A (90 K); sII a = 17.034 A (25 K) |
| `N2O` | nitrous oxide | N2O | sI | not stated | no | determined | X-ray powder diffraction, sI (von Stackelberg & Mueller 1954); Sloan & Koh: p.78 (pdf idx 104) Table 2.5a; p.4 (pdf idx 30) Table 1.2 |  |
| `H2S` | hydrogen sulfide | H2S | sI | SC, LC | no | compiled | Sloan & Koh: p.76 (pdf idx 102) Table 2.4; p.78 (pdf idx 104) Table 2.5a; p.75 (pdf idx 101) text; p.81 (pdf idx 107) Example 2.2 |  |
| `SO2` | sulfur dioxide | SO2 | sI | SC, LC | no | determined | X-ray powder diffraction, sI, a = 11.94 A, about 96 % of all cages filled; a single crystal gave a Pm3n cell near 12 A (von Stackelberg & Mueller 1954); Sloan & Koh: p.78 (pdf idx 104) Table 2.5a; p.355 (pdf idx 381) Table 6.8; p.88 (pdf idx 114) text; p.85 (pdf idx 111) text | a = 11.94 A (powder, about 0 C) |
| `Cl2` | chlorine | Cl2 | sI | LC; SC disputed | no | determined | X-ray, sI, a = 11.82 A with the large cages only (Pauling & Marsh 1952); sI, a = 12.03 A with about 96 % of all cages (von Stackelberg & Mueller 1954); Sloan & Koh: p.78 (pdf idx 104) Table 2.5a; p.87 (pdf idx 113) text; p.4 (pdf idx 30) Table 1.2 | a = 11.82 A (Pauling & Marsh, 4 C); 12.03 A (1954) |
| `CF4` | tetrafluoromethane | CF4 | sI | not stated | no | compiled | Sloan & Koh: p.78 (pdf idx 104) Table 2.5a; p.81 (pdf idx 107) text |  |
| `C2H6` | ethane | C2H6 | sI | LC (SC marginal) | no | compiled | Sloan & Koh: p.76 (pdf idx 102) Table 2.4; p.78 (pdf idx 104) Table 2.5a; p.75 (pdf idx 101) text; p.77 (pdf idx 103) text; p.89 (pdf idx 115) text |  |
| `C2H4` | ethylene | C2H4 | sI | LC and SC | no | compiled | both cages occupied by Raman, structure cited as sI (Sugahara 2000); Sloan & Koh: p.78 (pdf idx 104) Table 2.5a; p.89 (pdf idx 115) text; p.91 (pdf idx 117) text; p.90 (pdf idx 116) Fig. 2.15 |  |
| `C3H8` | propane | C3H8 | sII | LC | no | compiled | Sloan & Koh: p.76 (pdf idx 102) Table 2.4; p.78 (pdf idx 104) Table 2.5a; p.74 (pdf idx 100) text; p.80 (pdf idx 106) Example 2.1 |  |
| `C3H6` | propylene | C3H6 | sII | not stated | no | compiled | Sloan & Koh: p.78 (pdf idx 104) Table 2.5a |  |
| `cC3H6` | cyclopropane | C3H6 | sI and sII | LC | no | compiled | Sloan & Koh: p.78 (pdf idx 104) Table 2.5a; p.58 (pdf idx 84) text; p.87 (pdf idx 113) text; p.88 (pdf idx 114) text + Fig. 2.14; p.89 (pdf idx 115) text; p.76 (pdf idx 102) Table 2.4 |  |
| `iC4H10` | isobutane | C4H10 | sII | LC | no | determined | X-ray powder diffraction, sII, a = 17.53 A (von Stackelberg & Mueller 1954); Sloan & Koh: p.76 (pdf idx 102) Table 2.4; p.78 (pdf idx 104) Table 2.5a; p.75 (pdf idx 101) text; p.85 (pdf idx 111) text | a = 17.53 A |
| `nC4H10` | n-butane (gauche) | C4H10 | sII | LC | yes | determined | 129Xe NMR of the double hydrate with Xe (Ripmeester & Ratcliffe 1990, Table I): sII, gauche conformer; sII double hydrate with H2S, gauche from dielectric data (Davidson 1977); Sloan & Koh: p.75 (pdf idx 101) text; p.76 (pdf idx 102) text; p.82 (pdf idx 108) Table 2.6; p.84 (pdf idx 110) text |  |
| `neoC5H12` | neopentane | C5H12 | sII | LC | yes | determined | 129Xe NMR of the double hydrate with Xe (Ripmeester & Ratcliffe 1990, Table I): sII; Sloan & Koh: p.82 (pdf idx 108) Table 2.6; p.90 (pdf idx 116) Fig. 2.15; p.423 (pdf idx 449) sH data table, Sec. 6.3.1.2.2; p.434 (pdf idx 460) N2 + neopentane table |  |
| `iC4H8` | isobutylene | C4H8 | sII | LC | yes | determined | 129Xe NMR of the double hydrate with Xe (Ripmeester & Ratcliffe 1990, Table I): sII; Sloan & Koh: p.82 (pdf idx 108) Table 2.6 |  |
| `c2C4H8` | cis-2-butene | C4H8 | sII | LC | yes | determined | 129Xe NMR of the double hydrate with Xe (Ripmeester & Ratcliffe 1990, Table I): sII; trans-2-butene gave no hydrate in the same test; Sloan & Koh: p.82 (pdf idx 108) Table 2.6 |  |
| `Allene` | allene (propadiene) | C3H4 | sII | LC | yes | determined | 129Xe NMR of the double hydrate with Xe (Ripmeester & Ratcliffe 1990, Table I): sII; Sloan & Koh: p.82 (pdf idx 108) Table 2.6 |  |
| `EO` | ethylene oxide | C2H4O | sI | LC (SC partly) | no | compiled | Sloan & Koh: p.63 (pdf idx 89) text; p.72 (pdf idx 98) text; p.79 (pdf idx 105) Table 2.5b |  |
| `R32` | difluoromethane (R32) | CH2F2 | sI | not stated | no | compiled | sI cited, supported by the dissociation enthalpy only (Akiya 1999); Sloan & Koh: p.78 (pdf idx 104) Table 2.5a |  |
| `R152a` | 1,1-difluoroethane (R152a) | C2H4F2 | sI | LC (inferred from the hydrate number) | no | compiled | sI with the large cages only, from the hydrate number 7.6, no diffraction (Kubota 1984); Sloan & Koh: p.78 (pdf idx 104) Table 2.5a; p.89 (pdf idx 115) text |  |
| `R23` | trifluoromethane (R23) | CHF3 | sI | LC (inferred from the hydrate number) | no | compiled | sI with the large cages only, from composition (Kubota 1984); Sloan & Koh: p.78 (pdf idx 104) Table 2.5a |  |
| `R125` | pentafluoroethane (R125) | C2HF5 | sII | not stated | no | determined | X-ray powder diffraction at 80 to 100 K, sII (Brouwer 1997) |  |
| `R143a` | 1,1,1-trifluoroethane (R143a) | C2H3F3 | sII | not stated | no | determined | X-ray powder diffraction at 80 to 100 K, sII (Brouwer 1997) |  |
| `R116` | hexafluoroethane (R116) | C2F6 | sII | not stated | no | determined | X-ray powder diffraction at 80 to 100 K, sII (Brouwer 1997) |  |
| `R12` | dichlorodifluoromethane (R12) | CCl2F2 | sII | not stated | no | compiled | Sloan & Koh: p.79 (pdf idx 105) Table 2.5b |  |
| `R142b` | 1-chloro-1,1-difluoroethane (R142b) | C2H3ClF2 | sII | not stated | no | compiled | Sloan & Koh: p.79 (pdf idx 105) Table 2.5b |  |

### Liquid and solid formers of sI and sII

| name | molecule | formula | structure | cage | help gas | tier | evidence | lattice |
|---|---|---|---|---|---|---|---|---|
| `TMO` | trimethylene oxide (oxetane) | C3H6O | sI and sII | LC | no | compiled | Sloan & Koh: p.76 (pdf idx 102) Table 2.4; p.79 (pdf idx 105) Table 2.5b; p.58 (pdf idx 84) text; p.87 (pdf idx 113) text; p.88 (pdf idx 114) text |  |
| `PO` | propylene oxide | C3H6O | sII | not stated | no | compiled | Sloan & Koh: p.79 (pdf idx 105) Table 2.5b |  |
| `Acetone` | acetone | C3H6O | sII | not stated | no | compiled | Sloan & Koh: p.79 (pdf idx 105) Table 2.5b; p.73 (pdf idx 99) text |  |
| `Dioxolane` | 1,3-dioxolane | C3H6O2 | sII | not stated | no | compiled | sII inferred from dielectric behaviour and a composition near 17 H2O per molecule, no diffraction (Venkateswaran 1967); Sloan & Koh: p.79 (pdf idx 105) Table 2.5b |  |
| `Furan` | furan | C4H4O | sII | not stated | no | compiled | Sloan & Koh: p.79 (pdf idx 105) Table 2.5b |  |
| `DHF` | 2,5-dihydrofuran | C4H6O | sII | not stated | no | compiled | Sloan & Koh: p.79 (pdf idx 105) Table 2.5b |  |
| `CB` | cyclobutanone | C4H6O | sII | not stated | no | compiled | Sloan & Koh: p.79 (pdf idx 105) Table 2.5b; p.73 (pdf idx 99) text |  |
| `THP` | tetrahydropyran | C5H10O | sII | not stated | no | compiled | Sloan & Koh: p.73 (pdf idx 99) text; p.79 (pdf idx 105) Table 2.5b; p.81 (pdf idx 107) text; cited as a simple sII former by Seol (2020) | a = 17.316 A (-100 C; Sloan & Koh Table 2.5b) |
| `CP` | cyclopentane | C5H10 | sII | LC | no | compiled | Sloan & Koh: p.78 (pdf idx 104) Table 2.5a; p.90 (pdf idx 116) Fig. 2.15; p.428 (pdf idx 454) sH data table footnote; p.434 (pdf idx 460) table footnote |  |
| `cC5H8` | cyclopentene | C5H8 | sII | not stated | no | compiled | Sloan & Koh: p.78 (pdf idx 104) Table 2.5a |  |
| `CH` | cyclohexane | C6H12 | sII | LC | yes | determined | 129Xe NMR of the double hydrate with Xe (Ripmeester & Ratcliffe 1990, Table I): sII; sII with CH4, a = 17.480 A at 150 K, stated in the text of Seol (2020); the pattern is in its supplement, which was not read; Sloan & Koh: p.81 (pdf idx 107) text; p.82 (pdf idx 108) Table 2.6; p.90 (pdf idx 116) Fig. 2.15; p.432 (pdf idx 458) propane + cyclohexane; p.435 (pdf idx 461) CO2 + cyclohexane; p.439 (pdf idx 465) Fig. 6.39; p.447 (pdf idx 473) CH4 + N2 + cyclohexane | a = 17.480 A (150 K, with CH4) |
| `Bz` | benzene | C6H6 | sII | LC | yes | determined | 129Xe NMR of the double hydrate with Xe (Ripmeester & Ratcliffe 1990, Table I): sII; X-ray, sII double hydrate with H2S, a = 17.48 A (von Stackelberg & Mueller 1954); Sloan & Koh: p.73 (pdf idx 99) text; p.81 (pdf idx 107) text; p.82 (pdf idx 108) Table 2.6; p.90 (pdf idx 116) Fig. 2.15 | a = 17.48 A (with H2S) |
| `CHO` | cyclohexene oxide | C6H10O | sII | LC | yes | determined | 129Xe NMR of the double hydrate with Xe (Ripmeester & Ratcliffe 1990, Table I): sII; powder diffraction with CH4, sII, a = 17.382 A (Seol 2020, as 1,2-epoxycyclohexane); Sloan & Koh: p.82 (pdf idx 108) Table 2.6 | a = 17.382 A (150 K, with CH4) |
| `ECH14` | 1,4-epoxycyclohexane (7-oxabicyclo[2.2.1]heptane) | C6H10O | sII | LC | no | determined | powder diffraction, sII with CH4 and as a simple hydrate, a = 17.333 A (Seol 2020) | a = 17.333 A (simple hydrate), 17.330 A (with CH4), 150 K |
| `Norbornane` | norbornane | C7H12 | sII | LC | yes | determined | 129Xe NMR of the double hydrate with Xe (Ripmeester & Ratcliffe 1990, Table I): sII; Sloan & Koh: p.82 (pdf idx 108) Table 2.6 |  |
| `MeCN` | acetonitrile | C2H3N | sII | LC | yes | determined | 129Xe NMR of the double hydrate with Xe (Ripmeester & Ratcliffe 1990, Table I): sII; Sloan & Koh: p.82 (pdf idx 108) Table 2.6 |  |
| `MeFormate` | methyl formate | C2H4O2 | sII | LC | yes | determined | 129Xe NMR of the double hydrate with Xe (Ripmeester & Ratcliffe 1990, Table I): sII; Sloan & Koh: p.82 (pdf idx 108) Table 2.6 |  |
| `CH2Cl2` | dichloromethane | CH2Cl2 | sII | not stated | no | determined | X-ray powder diffraction, sII simple hydrate, a = 17.31 A (von Stackelberg & Mueller 1954); Sloan & Koh: p.79 (pdf idx 105) Table 2.5b | a = 17.31 A |
| `CHCl3` | chloroform | CHCl3 | sII | not stated | no | determined | X-ray powder diffraction, sII simple hydrate, a = 17.30 A (von Stackelberg & Mueller 1954); Sloan & Koh: p.79 (pdf idx 105) Table 2.5b; p.73 (pdf idx 99) text | a = 17.30 A |
| `CCl4` | carbon tetrachloride | CCl4 | sII | LC | yes | determined | X-ray powder diffraction, sII double hydrate with H2S (a = 17.46 A) and with H2Se (17.60 A) (von Stackelberg & Mueller 1954) | a = 17.46 A (with H2S) |
| `R141b` | 1,1-dichloro-1-fluoroethane (R141b) | C2H3Cl2F | sII | not stated | no | determined | X-ray powder diffraction at 80 to 100 K, sII, a = 17.234 A (Brouwer 1997) | a = 17.234 A (80-100 K) |
| `R11` | trichlorofluoromethane (R11) | CCl3F | sII | not stated | no | compiled | Sloan & Koh: p.79 (pdf idx 105) Table 2.5b |  |

### Large-molecule guests of structure H (with a help gas such as CH4 or Xe)

| name | molecule | formula | structure | cage | help gas | tier | evidence | lattice |
|---|---|---|---|---|---|---|---|---|
| `iC5H12` | isopentane (2-methylbutane) | C5H12 | sH | LC | yes | determined | 129Xe NMR of the double hydrate with Xe (Ripmeester & Ratcliffe 1990, Table I): sH; powder diffraction with CH4, sH (Takeya 2006); Sloan & Koh: p.83 (pdf idx 109) Table 2.7; p.45 (pdf idx 71) text; p.65 (pdf idx 91) text; p.247 (pdf idx 273) Table 4.9; p.423 (pdf idx 449) sH data table |  |
| `DMB23` | 2,3-dimethylbutane | C6H14 | sH | LC | yes | determined | 129Xe NMR of the double hydrate with Xe (Ripmeester & Ratcliffe 1990, Table I): sH; sH line with CH4 (Mehta & Sloan 1994); Sloan & Koh: p.83 (pdf idx 109) Table 2.7; p.247 (pdf idx 273) Table 4.9; p.424 (pdf idx 450) sH data table |  |
| `TMB223` | 2,2,3-trimethylbutane | C7H16 | sH | LC | yes | determined | 129Xe NMR of the double hydrate with Xe (Ripmeester & Ratcliffe 1990, Table I): sH; sH line with CH4 (Mehta & Sloan 1994); Sloan & Koh: p.83 (pdf idx 109) Table 2.7; p.247 (pdf idx 273) Table 4.9; p.424 (pdf idx 450) sH data table |  |
| `DMP22` | 2,2-dimethylpentane | C7H16 | sH | LC | yes | determined | 129Xe NMR of the double hydrate with Xe (Ripmeester & Ratcliffe 1990, Table I): sH; sH line with CH4 (Mehta & Sloan 1994); Sloan & Koh: p.83 (pdf idx 109) Table 2.7; p.247 (pdf idx 273) Table 4.9; p.424 (pdf idx 450) sH data table |  |
| `DMP33` | 3,3-dimethylpentane | C7H16 | sH | LC | yes | determined | 129Xe NMR of the double hydrate with Xe (Ripmeester & Ratcliffe 1990, Table I): sH; sH line with CH4 (Mehta & Sloan 1994); Sloan & Koh: p.83 (pdf idx 109) Table 2.7 |  |
| `HME` | hexamethylethane (2,2,3,3-tetramethylbutane) | C8H18 | sH | LC | yes | determined | 129Xe NMR of the double hydrate with Xe (Ripmeester & Ratcliffe 1990, Table I): sH; Sloan & Koh: p.83 (pdf idx 109) Table 2.7 |  |
| `MCP` | methylcyclopentane | C6H12 | sH | LC | yes | determined | 129Xe NMR of the double hydrate with Xe (Ripmeester & Ratcliffe 1990, Table I): sH; sH line with CH4 (Mehta & Sloan 1994); Sloan & Koh: p.83 (pdf idx 109) Table 2.7; p.247 (pdf idx 273) Table 4.9; p.347 (pdf idx 373) text; p.424 (pdf idx 450) sH data tables 424-425; p.434 (pdf idx 460) N2 + MCP |  |
| `MCH` | methylcyclohexane | C7H14 | sH | LC | yes | determined | 129Xe NMR of the double hydrate with Xe (Ripmeester & Ratcliffe 1990, Table I): sH; Sloan & Koh: p.83 (pdf idx 109) Table 2.7; p.73 (pdf idx 99) text; p.247 (pdf idx 273) Table 4.9; p.425 (pdf idx 451) sH data tables 425-427 |  |
| `ECP` | ethylcyclopentane | C7H14 | sH | LC | yes | compiled | Sloan & Koh: p.83 (pdf idx 109) Table 2.7 |  |
| `ECH` | ethylcyclohexane | C8H16 | sH | LC | yes | compiled | Sloan & Koh: p.83 (pdf idx 109) Table 2.7 |  |
| `DMCH11` | 1,1-dimethylcyclohexane | C8H16 | sH | LC | yes | compiled | Sloan & Koh: p.83 (pdf idx 109) Table 2.7; p.247 (pdf idx 273) Table 4.9; p.429 (pdf idx 455) sH data table; p.437 (pdf idx 463) Fig. 6.34 |  |
| `cDMCH12` | cis-1,2-dimethylcyclohexane | C8H16 | sH | LC | yes | determined | 129Xe NMR of the double hydrate with Xe (Ripmeester & Ratcliffe 1990, Table I): sH, and the trans isomer gave no hydrate; sH line with CH4 (Mehta & Sloan 1994); Sloan & Koh: p.83 (pdf idx 109) Table 2.7; p.247 (pdf idx 273) Table 4.9; p.427 (pdf idx 453) sH data table |  |
| `cC7H14` | cycloheptane | C7H14 | sH | LC | yes | compiled | Sloan & Koh: p.83 (pdf idx 109) Table 2.7; p.247 (pdf idx 273) Table 4.9; p.430 (pdf idx 456) sH data table; p.439 (pdf idx 465) Fig. 6.38 |  |
| `cC7H12` | cycloheptene | C7H12 | sH | LC | yes | determined | 129Xe NMR of the double hydrate with Xe (Ripmeester & Ratcliffe 1990, Table I): sH; sH line with CH4 (Mehta & Sloan 1994); Sloan & Koh: p.83 (pdf idx 109) Table 2.7 |  |
| `cC8H16` | cyclooctane | C8H16 | sH | LC | yes | determined | 129Xe NMR of the double hydrate with Xe (Ripmeester & Ratcliffe 1990, Table I): sH; Sloan & Koh: p.83 (pdf idx 109) Table 2.7; p.247 (pdf idx 273) Table 4.9; p.430 (pdf idx 456) sH data tables 430-431 |  |
| `cC8H14` | cis-cyclooctene | C8H14 | sH | LC | yes | determined | 129Xe NMR of the double hydrate with Xe (Ripmeester & Ratcliffe 1990, Table I): sH; sH line with CH4 (Mehta & Sloan 1994); Sloan & Koh: p.83 (pdf idx 109) Table 2.7 |  |
| `Adamantane` | adamantane | C10H16 | sH | LC | yes | determined | 129Xe NMR of the double hydrate with Xe (Ripmeester & Ratcliffe 1990, Table I): sH; Sloan & Koh: p.83 (pdf idx 109) Table 2.7; p.12 (pdf idx 38) text; p.247 (pdf idx 273) Table 4.9; p.428 (pdf idx 454) sH data tables 428-429; p.207 (pdf idx 233) text |  |
| `Adamantanone` | 2-adamantanone | C10H14O | sH | LC | yes | determined | 129Xe NMR of the double hydrate with Xe (Ripmeester & Ratcliffe 1990, Table I): sH; Sloan & Koh: p.83 (pdf idx 109) Table 2.7 |  |
| `TMS` | tetramethylsilane | C4H12Si | sH | LC | yes | determined | 129Xe NMR of the double hydrate with Xe (Ripmeester & Ratcliffe 1990, Table I): sH; Sloan & Koh: p.83 (pdf idx 109) Table 2.7 |  |
| `TBME` | tert-butyl methyl ether | C5H12O | sH | LC | yes | determined | 129Xe NMR of the double hydrate with Xe (Ripmeester & Ratcliffe 1990, Table I): sH; Sloan & Koh: p.83 (pdf idx 109) Table 2.7; p.431 (pdf idx 457) sH data table; p.436 (pdf idx 462) Fig. 6.33 |  |
| `Pinacolone` | pinacolone (3,3-dimethyl-2-butanone) | C6H12O | sH | LC | yes | determined | powder diffraction with CH4, sH, P6/mmm (Takeya 2006) |  |
| `PinacolylOH` | pinacolyl alcohol (3,3-dimethyl-2-butanol) | C6H14O | sH | LC | yes | determined | powder diffraction with CH4, sH, P6/mmm (Takeya 2006) |  |
| `MeTHF2` | 2-methyltetrahydrofuran | C5H10O | sH | LC | yes | determined | powder diffraction with CH4, sH, P6/mmm (Takeya 2006) |  |
| `MeTHP3` | 3-methyltetrahydropyran | C6H12O | sH | LC | yes | determined | powder diffraction with CH4, sH, P6/mmm (Takeya 2006) |  |
| `MCHone2` | 2-methylcyclohexanone | C7H12O | sH | LC | yes | determined | powder diffraction with CH4, sH, P6/mmm (Takeya 2006) |  |
| `MCHone4` | 4-methylcyclohexanone | C7H12O | sH | LC | yes | determined | powder diffraction with CH4, sH, P6/mmm (Takeya 2006) |  |

### Notes on single entries

- `H2`: Pure H2 hydrate exists only near 200 MPa, with 2 molecules per small and up to 4 per large cage. The engine places one molecule per cage, so use it for the small cage of a binary hydrate (for example with THF).
- `CO`: Forms sI first and sII on long ageing. The large-cage occupancy refined above one molecule; the engine holds one molecule per cage.
- `Cl2`: The two structure papers disagree on the small cage; leave its occupancy free.
- `CF4`: Listed as sI in the compilation; a 1984 simulation paper states that no structural data existed then (doi:10.1063/1.447569). A diffraction paper is wanted.
- `cC3H6`: sII only between 257.1 and 274.6 K, otherwise sI; choose the structure per phase.
- `neoC5H12`: Sloan & Koh list it as sII in Table 2.6 but tabulate its CH4 and N2 data in their structure H section (pp. 423, 434).
- `TMO`: sI or sII depending on composition; choose the structure per phase.
- `PO`: One enantiomer of the racemate.
- `CH`: Sloan & Koh list it as sII in Table 2.6, but their Fig. 6.39 labels CH4 + N2 + cyclohexane as sH.
- `CCl4`: The structure is determined only for the double hydrate. Ripmeester & Ratcliffe (1990, p. 8776) call CCl4 the largest former of a single hydrate, and Sloan & Koh (Table 2.6) list it with help gases and leave the structure blank, so whether it needs a help gas is not settled.
- `cC7H14`: The primary source is a 1994 conference paper (Thomas & Behar) that was not read.
- `PinacolylOH`: One enantiomer of the racemate.
- `MeTHF2`: One enantiomer of the racemate.
- `MeTHP3`: One enantiomer of the racemate.
- `MCHone2`: One enantiomer of the racemate.
- `EtOH` (one of the first eight): Sloan & Koh (p. 53) name ethanol as a clathrate former whose structure is not
  sI, sII or sH. It stays in the list as before; its use as a cage guest rests on the lab's own example.

## Left out, and what would settle each

| molecule | why it is out | what is needed |
|---|---|---|
| 1,4-dioxane | Sloan & Koh Table 2.6 give the structure only as "assumed sII", with CH4 as help gas | a diffraction paper on the 1,4-dioxane hydrate |
| 1,3-dioxane | "assumed sII" in Sloan & Koh; named without a reference in Seol (2020) | Li et al. (2020), the paper Seol cites for 1,3-dioxane + CH4 |
| sulfur hexafluoride | in no guest table of Sloan & Koh (text only, pp. 138, 248); Sortland & Robinson (1964) assign sII from composition | a diffraction paper on the SF6 hydrate |
| R134a | not in Sloan & Koh; Akiya (1999) expect sII from size and enthalpy only | a diffraction paper on the R134a hydrate |
| bromocyclohexane, bromocyclopentane | the only source is an abstract (Jin, Kida & Nagao 2013) | the full text, doi:10.1021/jp403430z |
| hexamethyleneimine | no source read states its structure | a primary paper; none identified |
| pyrrolidine | Seol (2020) mention pyrrolidine + CH4 without a structure | Shin et al. (2012), as cited there |
| dimethyl ether | sII by X-ray in the 1954 paper and in Sloan & Koh Table 2.5b, but a trigonal structure in the book's text (pp. 53, 68) | the structure paper for the trigonal form |
| bromine | sI in the 1954 paper, tetragonal in Sloan & Koh (pp. 67, 68) | not a cage guest of sI, sII or sH as now understood; stays out |
| n-pentane, n-hexane | only co-guests in sH (Sloan & Koh p. 85) | stay out |

Eligible under the rule but not added, because they are rarely used: bicyclo[2.2.2]oct-2-ene, the dimethylbutenes,
3,3-dimethyl-1-butyne, hexachloroethane, isoamyl alcohol and norbornadiene (Ripmeester & Ratcliffe 1990); R21, R143,
R124, 2-fluoropropane, 1,3-difluoropropane, CF3CF2CH3, tert-butyl fluoride, fluorocyclopentane and three
fluoroethenes (Brouwer 1997); H2Se, CH3Cl, BrCl, CH3Br, CH3SH, COS, C2H5Cl and the double hydrates with H2S of the
1954 paper; 3,6-dioxabicyclo[3.1.0]hexane (Seol 2020); cyclohexanone and the remaining formers of Sloan & Koh
Table 2.5. Tested and found not to form a hydrate with xenon (Ripmeester & Ratcliffe 1990): n-pentane, n-hexane,
toluene, isoprene, trans-2-butene, trans-1,2-dimethylcyclohexane, diethyl ether, 2,4-dimethylpentane, isooctane,
methyl acetate.

## Geometry

- Atoms, diatomics and small inorganic molecules (H2, O2, CO, N2O, H2S, SO2, Cl2, CF4) are built from gas-phase
  bond lengths and angles written in the catalogue under `build`. These numbers were entered from memory of the
  standard tables and were **not checked against a source**; check them against NIST CCCBDB before publication.
- Every other new molecule is the MMFF94 conformer of lowest energy out of 30 ETKDGv3 embeddings (seed 7), made with
  RDKit 2026.09.3: a model, not a measurement. `nC4H10` is the gauche conformer, as the sources report for the cage.
- A molecule is one rigid conformer. A chiral guest is one enantiomer of the racemate.
- "State" (gas, liquid, solid at room conditions) was entered from general knowledge, not from the sources.
- Without RDKit the script keeps the molecules already in `guests.json`.

## What this does not do yet

- The page does not show the structure, lattice and reference of a molecule and does not group the list. The data
  are in `guests.json`; the engine's `Molecule` reads only name, title, elements and coordinates.
- No fit was run with the new molecules. They are tested as rigid bodies (mass centre, bonded atoms, size) and by
  the existing placement test, which puts every built-in molecule into both cages of sI.
- The engine places one molecule per cage, so the multiple occupancy of H2 and of CO in the large cage of sII is
  not modelled.
- A project that has its own molecule under one of the new names no longer opens, because a project molecule may
  not carry the name of a built-in one (`check_molecules`).

## Sources

- Akiya et al., Int. J. Thermophys. (1999), doi:10.1023/a:1022614114505
- Brouwer et al., Supramol. Chem. (1997), doi:10.1080/10610279708034955
- Davidson et al., Can. J. Chem. (1977), doi:10.1139/v77-512
- Davidson et al., Nature (1984), doi:10.1038/311142a0
- Davidson et al., Nature (1987), doi:10.1038/328418a0
- Florusse et al., Science (2004), doi:10.1126/science.1102076
- Kubota et al., J. Chem. Eng. Jpn. (1984), doi:10.1252/jcej.17.423
- Mao et al., Science (2002), doi:10.1126/science.1075394
- Mehta & Sloan, J. Chem. Eng. Data (1994), doi:10.1021/je00016a056
- Pauling & Marsh, PNAS (1952), doi:10.1073/pnas.38.2.112
- Ripmeester & Ratcliffe, J. Phys. Chem. (1990), doi:10.1021/j100388a006
- Seol, Shin & Park, Front. Chem. (2020), doi:10.3389/fchem.2020.00614
- Sloan & Koh, Clathrate Hydrates of Natural Gases, 3rd ed. (2007), doi:10.1201/9781420008494
- Sugahara, Morita & Ohgaki, Chem. Eng. Sci. (2000), doi:10.1016/s0009-2509(00)00226-8
- Takeya et al., J. Phys. Chem. B (2006), doi:10.1021/jp060198v
- Tse et al., J. Incl. Phenom. (1986), doi:10.1007/bf00657996
- Venkateswaran, Easterfield & Davidson, Can. J. Chem. (1967), doi:10.1139/v67-147
- Zhu et al., Nat. Commun. (2014), doi:10.1038/ncomms5128
- von Stackelberg & Mueller, Z. Elektrochem. (1954), doi:10.1002/bbpc.19540580105

Not read, though cited by the sources above: Thomas & Behar (1994, conference paper; cycloheptane,
1,1-dimethylcyclohexane, ethylcyclopentane, ethylcyclohexane), Udachin et al. (2002) and Takeya et al. (2018) for
tetrahydropyran, and the supplement of Seol et al. (2020).

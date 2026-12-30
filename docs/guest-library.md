# Built-in guest molecules: literature draft

This is the record of the guest molecules added to the built-in list in `fixtures/structures/guests.json`.
It is a **draft for review**: the list was compiled from the standard hydrate compilations and from the papers a
literature search returned, and not every entry has been checked against its primary paper yet (see "Evidence").

The built-in list is a convenience. A guest that is not in it comes in as a SMILES string or as a `.pdb`, `.mol`,
`.sdf` or `.xyz` file through the molecule builder, so the list does not limit what the engine can refine.

## What is in the list

The first eight molecules (CH4, CO2, N2, THF, R22, EtOH, Xe, NH = neohexane) are as before, byte for byte.
55 molecules follow them: 23 gases, 16 liquid sI/sII formers and 16 large-molecule guests of structure H.
The source of the list is `tools/golden/guest_catalogue.json`; `tools/golden/make_guest_library.py` builds
`guests.json` from it, and each molecule there carries its formula, state, reported structure, cage, whether it
needs a help gas, its reference with DOI and its evidence level.

"Reported structure" and "cage" say where the literature reports the molecule. The engine does not use them: any
molecule can be placed in any cage of sI, sII or sH, and a placement that puts atoms on the host is refused or
warned of by the contact check.

### Gases

| name | molecule | formula | state | reported structure | cage | help gas | evidence | reference |
|---|---|---|---|---|---|---|---|---|
| `H2` | hydrogen | H2 | gas | sII | SC, LC (multiple) | no | textbook | Mao et al., Science (2002) (doi:10.1126/science.1075394); Florusse et al., Science (2004) (doi:10.1126/science.1102076) |
| `Ar` | argon | Ar | gas | sII | SC, LC | no | textbook | Davidson et al., Nature (1984) (doi:10.1038/311142a0) |
| `Kr` | krypton | Kr | gas | sII | SC, LC | no | textbook | Davidson et al., Nature (1984) (doi:10.1038/311142a0) |
| `O2` | oxygen | O2 | gas | sII | SC, LC | no | textbook | Tse et al., J. Incl. Phenom. (1986) (doi:10.1007/bf00657996) |
| `CO` | carbon monoxide | CO | gas | sI (sII reported) | SC, LC | no | textbook | Davidson et al., Nature (1987) (doi:10.1038/328418a0); Zhu et al., Nat. Commun. (2014) (doi:10.1038/ncomms5128) |
| `N2O` | nitrous oxide | N2O | gas | sI | SC, LC | no | textbook | Sloan & Koh, Clathrate Hydrates of Natural Gases, 3rd ed., CRC Press (2007) (doi:10.1201/9781420008494) |
| `H2S` | hydrogen sulfide | H2S | gas | sI | SC, LC | no | search | Carroll, Natural Gas Hydrates, ch. 2 'Hydrate types and formers', Elsevier (2009) (doi:10.1016/b978-0-7506-8490-3.00002-1); Sloan & Koh, Clathrate Hydrates of Natural Gases, 3rd ed., CRC Press (2007) (doi:10.1201/9781420008494) |
| `SO2` | sulfur dioxide | SO2 | gas | sI | SC, LC | no | textbook | von Stackelberg & Mueller, Z. Elektrochem. (1954) (doi:10.1002/bbpc.19540580105); Sloan & Koh, Clathrate Hydrates of Natural Gases, 3rd ed., CRC Press (2007) (doi:10.1201/9781420008494) |
| `Cl2` | chlorine | Cl2 | gas | sI | LC (SC partly) | no | textbook | Pauling & Marsh, PNAS (1952) (doi:10.1073/pnas.38.2.112) |
| `SF6` | sulfur hexafluoride | SF6 | gas | sII | LC | no | textbook | Sortland & Robinson, Can. J. Chem. Eng. (1964) (doi:10.1002/cjce.5450420107); Sloan & Koh, Clathrate Hydrates of Natural Gases, 3rd ed., CRC Press (2007) (doi:10.1201/9781420008494) |
| `CF4` | tetrafluoromethane | CF4 | gas | sI | SC, LC | no | search | Tse, Klein & McDonald, J. Chem. Phys. (1984) (doi:10.1063/1.447569) |
| `C2H6` | ethane | C2H6 | gas | sI | LC | no | search | Udachin, Ratcliffe & Ripmeester, J. Supramol. Chem. (2002) (doi:10.1016/s1472-7862(03)00049-2); Carroll, Natural Gas Hydrates, ch. 2 'Hydrate types and formers', Elsevier (2009) (doi:10.1016/b978-0-7506-8490-3.00002-1) |
| `C2H4` | ethylene | C2H4 | gas | sI | LC (SC partly) | no | textbook | Sugahara, Morita & Ohgaki, Chem. Eng. Sci. (2000) (doi:10.1016/s0009-2509(00)00226-8) |
| `C3H8` | propane | C3H8 | gas | sII | LC | no | search | Udachin, Ratcliffe & Ripmeester, J. Supramol. Chem. (2002) (doi:10.1016/s1472-7862(03)00049-2); Sloan & Koh, Clathrate Hydrates of Natural Gases, 3rd ed., CRC Press (2007) (doi:10.1201/9781420008494) |
| `C3H6` | propylene | C3H6 | gas | sII | LC | no | textbook | Sloan & Koh, Clathrate Hydrates of Natural Gases, 3rd ed., CRC Press (2007) (doi:10.1201/9781420008494) |
| `cC3H6` | cyclopropane | C3H6 | gas | sI and sII | LC | no | search | Hafemann & Miller, J. Phys. Chem. (1969) (doi:10.1021/j100725a037); Tse, Klein & McDonald, J. Chem. Phys. (1984) (doi:10.1063/1.447569) |
| `iC4H10` | isobutane | C4H10 | gas | sII | LC | no | textbook | Sloan & Koh, Clathrate Hydrates of Natural Gases, 3rd ed., CRC Press (2007) (doi:10.1201/9781420008494) |
| `nC4H10` | n-butane (gauche) | C4H10 | gas | sII | LC | yes | textbook | Davidson et al., Can. J. Chem. (1977) (doi:10.1139/v77-512); Sloan & Koh, Clathrate Hydrates of Natural Gases, 3rd ed., CRC Press (2007) (doi:10.1201/9781420008494) |
| `neoC5H12` | neopentane | C5H12 | gas | sII | LC | yes | search | Energies (2022), Raman table (doi:10.3390/en15020485); Sloan & Koh, Clathrate Hydrates of Natural Gases, 3rd ed., CRC Press (2007) (doi:10.1201/9781420008494) |
| `EO` | ethylene oxide | C2H4O | gas | sI | LC (SC partly) | no | search | McMullan & Jeffrey, J. Chem. Phys. (1965) (doi:10.1063/1.1703228); Seol, ACS Omega (2023) (doi:10.1021/acsomega.3c05901) |
| `R32` | difluoromethane (R32) | CH2F2 | gas | sI | SC, LC | no | textbook | Akiya et al., Int. J. Thermophys. (1999) (doi:10.1023/a:1022614114505) |
| `R134a` | 1,1,1,2-tetrafluoroethane (R134a) | C2H2F4 | gas | sII | LC | no | textbook | Akiya et al., Int. J. Thermophys. (1999) (doi:10.1023/a:1022614114505) |
| `R152a` | 1,1-difluoroethane (R152a) | C2H4F2 | gas | sI | LC | no | textbook | Kubota et al., J. Chem. Eng. Jpn. (1984) (doi:10.1252/jcej.17.423) |

### Liquid (and volatile-liquid) formers of sI and sII

| name | molecule | formula | state | reported structure | cage | help gas | evidence | reference |
|---|---|---|---|---|---|---|---|---|
| `TMO` | trimethylene oxide (oxetane) | C3H6O | liquid | sI and sII | LC | no | search | Rondinone et al., J. Phys. Chem. B (2003) (doi:10.1021/jp027127q) |
| `R141b` | 1,1-dichloro-1-fluoroethane (R141b) | C2H3Cl2F | liquid | sII | LC | no | textbook | Brouwer et al., Supramol. Chem. (1997) (doi:10.1080/10610279708034955) |
| `CP` | cyclopentane | C5H10 | liquid | sII | LC | no | search | Sun et al., J. Chem. Eng. Data (2002) (doi:10.1021/je0102199); Illbeigi, Fazlali & Mohammadi, Ind. Eng. Chem. Res. (2011) (doi:10.1021/ie200442h) |
| `CH` | cyclohexane | C6H12 | liquid | sII | LC | yes | search | Sun et al., J. Chem. Eng. Data (2002) (doi:10.1021/je0102199); Illbeigi, Fazlali & Mohammadi, Ind. Eng. Chem. Res. (2011) (doi:10.1021/ie200442h); Ripmeester & Ratcliffe, J. Phys. Chem. (1990) (doi:10.1021/j100388a006) |
| `Bz` | benzene | C6H6 | liquid | sII | LC | yes | textbook | Ripmeester & Ratcliffe, J. Phys. Chem. (1990) (doi:10.1021/j100388a006) |
| `Acetone` | acetone | C3H6O | liquid | sII | LC | no | search | Quist & Frank, J. Phys. Chem. (1961) (doi:10.1021/j100821a501); Illbeigi, Fazlali & Mohammadi, Ind. Eng. Chem. Res. (2011) (doi:10.1021/ie200442h) |
| `Dioxane14` | 1,4-dioxane | C4H8O2 | liquid | sII | LC | no | search | Illbeigi, Fazlali & Mohammadi, Ind. Eng. Chem. Res. (2011) (doi:10.1021/ie200442h) |
| `Dioxane13` | 1,3-dioxane | C4H8O2 | liquid | sII | LC | yes | search | Seol, Shin & Park, Front. Chem. (2020) (doi:10.3389/fchem.2020.00614) |
| `Dioxolane` | 1,3-dioxolane | C3H6O2 | liquid | sII | LC | no | textbook | Venkateswaran, Easterfield & Davidson, Can. J. Chem. (1967) (doi:10.1139/v67-147) |
| `PO` | propylene oxide | C3H6O | liquid | sII | LC | no | search | Seol, ACS Omega (2023) (doi:10.1021/acsomega.3c05901) |
| `THP` | tetrahydropyran | C5H10O | liquid | sII | LC | yes | search | Takeya et al., J. Phys. Chem. Lett. (2023) (doi:10.1021/acs.jpclett.2c03392) |
| `Furan` | furan | C4H4O | liquid | sII | LC | no | textbook | Sloan & Koh, Clathrate Hydrates of Natural Gases, 3rd ed., CRC Press (2007) (doi:10.1201/9781420008494) |
| `DHF` | 2,5-dihydrofuran | C4H6O | liquid | sII | LC | no | textbook | Sloan & Koh, Clathrate Hydrates of Natural Gases, 3rd ed., CRC Press (2007) (doi:10.1201/9781420008494) |
| `CB` | cyclobutanone | C4H6O | liquid | sII | LC | no | textbook | Sloan & Koh, Clathrate Hydrates of Natural Gases, 3rd ed., CRC Press (2007) (doi:10.1201/9781420008494) |
| `CCl4` | carbon tetrachloride | CCl4 | liquid | sII | LC | yes | textbook | von Stackelberg & Mueller, Z. Elektrochem. (1954) (doi:10.1002/bbpc.19540580105); Ripmeester & Ratcliffe, J. Phys. Chem. (1990) (doi:10.1021/j100388a006) |
| `CHCl3` | chloroform | CHCl3 | liquid | sII | LC | no | textbook | von Stackelberg & Mueller, Z. Elektrochem. (1954) (doi:10.1002/bbpc.19540580105) |

### Large-molecule guests of structure H (with a help gas such as CH4 or Xe)

| name | molecule | formula | state | reported structure | cage | help gas | evidence | reference |
|---|---|---|---|---|---|---|---|---|
| `MCH` | methylcyclohexane | C7H14 | liquid | sH | LC | yes | search | Ripmeester & Ratcliffe, J. Phys. Chem. (1990) (doi:10.1021/j100388a006); Udachin, Ratcliffe & Ripmeester, J. Supramol. Chem. (2002) (doi:10.1016/s1472-7862(03)00049-2); Susilo et al., J. Phys. Chem. C (2008) (doi:10.1021/jp8006848) |
| `MCP` | methylcyclopentane | C6H12 | liquid | sH | LC | yes | search | Mehta & Sloan, SPE J. (1999) (doi:10.2118/53450-pa); Jin, Kida & Nagao, J. Phys. Chem. C (2013) (doi:10.1021/jp403430z) |
| `TBME` | tert-butyl methyl ether | C5H12O | liquid | sH | LC | yes | search | Susilo et al., J. Phys. Chem. C (2008) (doi:10.1021/jp8006848); Jin, Kida & Nagao, J. Phys. Chem. C (2013) (doi:10.1021/jp403430z) |
| `iC5H12` | isopentane (2-methylbutane) | C5H12 | liquid | sH | LC | yes | search | Mehta & Sloan, AIChE J. (1994) (doi:10.1002/aic.690400210); Ripmeester & Ratcliffe, J. Phys. Chem. (1990) (doi:10.1021/j100388a006) |
| `DMB23` | 2,3-dimethylbutane | C6H14 | liquid | sH | LC | yes | textbook | Mehta & Sloan, J. Chem. Eng. Data (1994) (doi:10.1021/je00016a056); Takeya et al., J. Phys. Chem. B (2006) (doi:10.1021/jp060198v) |
| `TMB223` | 2,2,3-trimethylbutane | C7H16 | liquid | sH | LC | yes | textbook | Mehta & Sloan, J. Chem. Eng. Data (1994) (doi:10.1021/je00016a056) |
| `DMP22` | 2,2-dimethylpentane | C7H16 | liquid | sH | LC | yes | search | Illbeigi, Fazlali & Mohammadi, Ind. Eng. Chem. Res. (2011) (doi:10.1021/ie200442h); Mehta & Sloan, J. Chem. Eng. Data (1994) (doi:10.1021/je00016a056) |
| `DMCH11` | 1,1-dimethylcyclohexane | C8H16 | liquid | sH | LC | yes | search | Illbeigi, Fazlali & Mohammadi, Ind. Eng. Chem. Res. (2011) (doi:10.1021/ie200442h) |
| `cDMCH12` | cis-1,2-dimethylcyclohexane | C8H16 | liquid | sH | LC | yes | search | Illbeigi, Fazlali & Mohammadi, Ind. Eng. Chem. Res. (2011) (doi:10.1021/ie200442h) |
| `cC7H14` | cycloheptane | C7H14 | liquid | sH | LC | yes | textbook | Mehta & Sloan, J. Chem. Eng. Data (1994) (doi:10.1021/je00016a056) |
| `cC8H16` | cyclooctane | C8H16 | liquid | sH | LC | yes | textbook | Mehta & Sloan, J. Chem. Eng. Data (1994) (doi:10.1021/je00016a056) |
| `Adamantane` | adamantane | C10H16 | solid | sH | LC | yes | search | Mehta & Sloan, AIChE J. (1994) (doi:10.1002/aic.690400210); Mehta & Sloan, SPE J. (1999) (doi:10.2118/53450-pa); Ripmeester et al., Nature (1987) (doi:10.1038/325135a0) |
| `Pinacolone` | pinacolone (3,3-dimethyl-2-butanone) | C6H12O | liquid | sH | LC | yes | search | Ohmura et al., J. Chem. Eng. Data (2003) (doi:10.1021/je034086y) |
| `HMI` | hexamethyleneimine (azepane) | C6H13N | liquid | sH | LC | yes | textbook | named as a water-soluble sH former in a thesis introduction found by search; primary source not identified |
| `BrCH` | bromocyclohexane | C6H11Br | liquid | sH | LC | yes | search | Jin, Kida & Nagao, J. Phys. Chem. C (2013) (doi:10.1021/jp403430z) |
| `BrCP` | bromocyclopentane | C5H9Br | liquid | sH | LC | yes | search | Jin, Kida & Nagao, J. Phys. Chem. C (2013) (doi:10.1021/jp403430z) |

Notes on single entries:

- `H2`: Several H2 can share the large cage at high pressure; the engine places one molecule per cage.
- `cC3H6`: Forms sI or sII depending on temperature.
- `nC4H10`: The gauche conformer is the one reported in the sII large cage; it is not the gas-phase minimum.
- `TMO`: sI near 1:6.5 and sII near 1:17 composition.

## Evidence

- **search**: a source found during drafting states that the molecule forms that structure (the page was read in
  the search result, not the full paper).
- **textbook**: the entry rests on the standard compilations (Sloan & Koh; Davidson; Ripmeester & Ratcliffe) and on
  the drafter's recollection. It needs a check against the primary paper before it is cited.
- Every DOI was resolved against OpenAlex. That shows the paper exists with that title and year; it does not show
  that the paper supports the entry. Volume and page numbers are left out because they were not verified.
- `HMI` has no primary reference yet.
- Left out on purpose: pyrrolidine (no source found that could be verified), n-pentane and n-hexane (reported only
  as co-guests in sH with 2,2-dimethylbutane; doi:10.1002/anie.200504366), tert-butylamine and the amines that form
  other frameworks, and the semiclathrate cations (TBAB and TBPB are whole reference structures, not cage guests).

## Geometry

- `analytic`: atoms, diatomics and small inorganic molecules (H2, O2, CO, N2O, H2S, SO2, Cl2, SF6, CF4) are built
  from experimental gas-phase bond lengths and angles, written in the catalogue under `build`. These numbers were
  entered from memory of the standard tables and should be checked against NIST CCCBDB before publication.
- `rdkit`: every other molecule is the MMFF94 conformer of lowest energy out of 30 ETKDGv3 embeddings (seed 7),
  made with RDKit 2026.09.3. A force-field geometry differs from an experimental one by about 0.01 to 0.02 Å in
  bond lengths, which is small beside the resolution of a laboratory powder pattern but is a model, not a
  measurement. `nC4H10` is the gauche conformer, as reported for the sII large cage.
- A molecule is one rigid conformer. Rings are in their lowest chair or envelope; a flexible guest in another
  conformation has to be supplied as a file.
- The result depends on the RDKit version only through the embedding; the script keeps the molecules already in
  `guests.json` when RDKit is not installed.

## What this does not do yet

- The page does not show the structure, cage and reference of a molecule, and does not group the list. The data
  are in `guests.json`; the engine's `Molecule` reads only name, title, elements and coordinates.
- No fit was run with the new molecules. They are tested as rigid bodies (mass centre, bonded atoms, size) and by
  the existing placement test, which puts every built-in molecule into both cages of sI.
- A project that has its own molecule under one of the new names no longer opens, because a project molecule may
  not carry the name of a built-in one (`check_molecules`). The new names are listed above.

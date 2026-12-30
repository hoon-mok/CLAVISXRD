# Built-in guest molecules: what was added and on what evidence

This is the record of the guest molecules added to the built-in list in `fixtures/structures/guests.json`.

The built-in list is a convenience. A guest that is not in it comes in as a SMILES string or as a `.pdb`, `.mol`,
`.sdf` or `.xyz` file through the molecule builder, so the list does not limit what the engine can refine.

## Rule for the list

A molecule is in the list only when a source that was read says which hydrate structure it forms. "Read" here
means the title or the abstract as a literature search returned it: **the full text of these papers was not read.**
The column "what the source says" gives the statement each entry rests on. Every DOI was resolved against OpenAlex.
Molecules that are textbook hydrate formers but had no such statement at hand are not in the list; they are in
"Left out until the full text is read" with the papers that would settle them.

## What is in the list

The first eight molecules (CH4, CO2, N2, THF, R22, EtOH, Xe, NH = neohexane) are as before, byte for byte.
24 molecules follow them: 6 gases, 7 liquid formers of sI and sII and
11 large-molecule guests of structure H. The source is `tools/golden/guest_catalogue.json`, and
`tools/golden/make_guest_library.py` builds `guests.json` from it.

"Reported structure" says where the literature reports the molecule. The engine does not use it: any molecule can
be placed in any cage of sI, sII or sH, and a placement that puts atoms on the host is refused or warned of.

### Gases

| name | molecule | formula | state | reported structure | help gas | what the source says | DOI |
|---|---|---|---|---|---|---|---|
| `H2S` | hydrogen sulfide | H2S | gas | sI | no | Carroll (2009), chapter abstract: common Type I formers include methane, ethane, carbon dioxide and hydrogen sulfide | 10.1016/b978-0-7506-8490-3.00002-1, 10.1201/9781420008494 |
| `C2H6` | ethane | C2H6 | gas | sI | no | Carroll (2009), chapter abstract: ethane among the common Type I formers; Udachin et al. (2002): single-crystal structure of the C2H6 hydrate | 10.1016/s1472-7862(03)00049-2, 10.1016/b978-0-7506-8490-3.00002-1 |
| `C3H8` | propane | C3H8 | gas | sII | no | Udachin et al. (2002), abstract: single-crystal structures in sI, sII and sH for CO2, C2H6, C3H8 and methylcyclohexane + CH4 | 10.1016/s1472-7862(03)00049-2, 10.1201/9781420008494 |
| `cC3H6` | cyclopropane | C3H6 | gas | sI and sII | no | Handa, NBSIR 83-1682, abstract: cyclopropane (I and II); Hafemann & Miller (1969), 'Clathrate hydrates of cyclopropane' | 10.1021/j100725a037, 10.1063/1.447569 |
| `neoC5H12` | neopentane | C5H12 | gas | sII | yes | Energies 15, 485 (2022), Raman table: neo-C5H12, structure II, large cage | 10.3390/en15020485, 10.1201/9781420008494 |
| `EO` | ethylene oxide | C2H4O | gas | sI | no | McMullan & Jeffrey (1965), title: structure of ethylene oxide hydrate; Handa, NBSIR 83-1682: ethylene oxide (I); Seol (2023): ethylene oxide a simple sI former | 10.1063/1.1703228, 10.1021/acsomega.3c05901 |

### Liquid formers of sI and sII

| name | molecule | formula | state | reported structure | help gas | what the source says | DOI |
|---|---|---|---|---|---|---|---|
| `TMO` | trimethylene oxide (oxetane) | C3H6O | liquid | sI and sII | no | Rondinone et al. (2003), title: structure I and structure II trimethylene oxide clathrate deuterate | 10.1021/jp027127q |
| `CP` | cyclopentane | C5H10 | liquid | sII | no | Illbeigi et al. (2011), abstract: cyclopentane + methane forms structure II; Sun et al. (2002), title: hydrate equilibrium data of cyclohexane and cyclopentane | 10.1021/je0102199, 10.1021/ie200442h |
| `CH` | cyclohexane | C6H12 | liquid | sII | yes | Illbeigi et al. (2011), abstract: cyclohexane + methane forms structure II | 10.1021/je0102199, 10.1021/ie200442h, 10.1021/j100388a006 |
| `Acetone` | acetone | C3H6O | liquid | sII | no | Illbeigi et al. (2011), abstract: acetone + methane forms structure II | 10.1021/j100821a501, 10.1021/ie200442h |
| `Dioxane14` | 1,4-dioxane | C4H8O2 | liquid | sII | no | Illbeigi et al. (2011), abstract: 1,4-dioxane + methane forms structure II | 10.1021/ie200442h |
| `PO` | propylene oxide | C3H6O | liquid | sII | no | Seol (2023): propylene oxide identified as a simple sII former | 10.1021/acsomega.3c05901 |
| `THP` | tetrahydropyran | C5H10O | liquid | sII | yes | Takeya et al. (2023), title: cubic structure II hydrate, tetrahydropyran-CO2 binary hydrate | 10.1021/acs.jpclett.2c03392 |

### Large-molecule guests of structure H (with a help gas such as CH4 or Xe)

| name | molecule | formula | state | reported structure | help gas | what the source says | DOI |
|---|---|---|---|---|---|---|---|
| `MCH` | methylcyclohexane | C7H14 | liquid | sH | yes | Illbeigi et al. (2011), abstract: methylcyclohexane + methane forms structure H; Mehta & Sloan (1999), abstract; Udachin et al. (2002), abstract | 10.1021/j100388a006, 10.1016/s1472-7862(03)00049-2, 10.1021/jp8006848 |
| `MCP` | methylcyclopentane | C6H12 | liquid | sH | yes | Mehta & Sloan (1999), abstract: sH formers such as methylcyclopentane, methylcyclohexane, neohexane and adamantane | 10.2118/53450-pa, 10.1021/jp403430z |
| `TBME` | tert-butyl methyl ether | C5H12O | liquid | sH | yes | Susilo et al. (2008), abstract: sH hydrates with the large guests TBME, neohexane and methylcyclohexane; Jin et al. (2013), abstract | 10.1021/jp8006848, 10.1021/jp403430z |
| `iC5H12` | isopentane (2-methylbutane) | C5H12 | liquid | sH | yes | Mehta & Sloan (1994, AIChE J.), abstract: structure-H-forming systems methane + adamantane, + neohexane, + isopentane, + methylcyclohexane | 10.1002/aic.690400210, 10.1021/j100388a006 |
| `DMP22` | 2,2-dimethylpentane | C7H16 | liquid | sH | yes | Illbeigi et al. (2011), abstract: 2,2-dimethylpentane + methane forms structure H | 10.1021/ie200442h, 10.1021/je00016a056 |
| `DMCH11` | 1,1-dimethylcyclohexane | C8H16 | liquid | sH | yes | Illbeigi et al. (2011), abstract: 1,1-dimethylcyclohexane + methane forms structure H | 10.1021/ie200442h |
| `cDMCH12` | cis-1,2-dimethylcyclohexane | C8H16 | liquid | sH | yes | Illbeigi et al. (2011), abstract: cis-1,2-dimethylcyclohexane + methane forms structure H | 10.1021/ie200442h |
| `Adamantane` | adamantane | C10H16 | solid | sH | yes | Mehta & Sloan (1999), abstract; Mehta & Sloan (1994, AIChE J.), abstract: methane + adamantane forms structure H | 10.1002/aic.690400210, 10.2118/53450-pa, 10.1038/325135a0 |
| `Pinacolone` | pinacolone (3,3-dimethyl-2-butanone) | C6H12O | liquid | sH | yes | Ohmura et al. (2003), title: structure-H hydrates formed with methane and either pinacolone or pinacolyl alcohol | 10.1021/je034086y |
| `BrCH` | bromocyclohexane | C6H11Br | liquid | sH | yes | Jin et al. (2013), abstract: new sH hydrates with the large guests bromocyclopentane and bromocyclohexane (PXRD, Raman) | 10.1021/jp403430z |
| `BrCP` | bromocyclopentane | C5H9Br | liquid | sH | yes | Jin et al. (2013), abstract: new sH hydrates with the large guests bromocyclopentane and bromocyclohexane (PXRD, Raman) | 10.1021/jp403430z |

Notes: cyclopropane and trimethylene oxide form sI or sII depending on conditions. Cyclohexane, tetrahydropyran
and all structure-H guests need a help gas.

## Left out until the full text is read

These 31 molecules are widely listed as hydrate formers, and geometries for them were drafted, but no
statement of their structure was read in a source. They are not in `guests.json`.

| molecule | formula | structure | paper(s) whose full text would settle it |
|---|---|---|---|
| hydrogen | H2 | sII (expected) | Mao et al., Science (2002), doi:10.1126/science.1075394; Florusse et al., Science (2004), doi:10.1126/science.1102076 |
| argon | Ar | sII (expected) | Davidson et al., Nature (1984), doi:10.1038/311142a0 |
| krypton | Kr | sII (expected) | Davidson et al., Nature (1984), doi:10.1038/311142a0 |
| oxygen | O2 | sII (expected) | Tse et al., J. Incl. Phenom. (1986), doi:10.1007/bf00657996 |
| carbon monoxide | CO | sI (sII reported) (expected) | Davidson et al., Nature (1987), doi:10.1038/328418a0; Zhu et al., Nat. Commun. (2014), doi:10.1038/ncomms5128 |
| nitrous oxide | N2O | sI (expected) | Sloan & Koh (2007), guest table, doi:10.1201/9781420008494 |
| sulfur dioxide | SO2 | sI (expected) | von Stackelberg & Mueller, Z. Elektrochem. (1954), doi:10.1002/bbpc.19540580105 |
| chlorine | Cl2 | sI (expected) | Pauling & Marsh, PNAS (1952), doi:10.1073/pnas.38.2.112 |
| sulfur hexafluoride | SF6 | sII (expected) | Sortland & Robinson, Can. J. Chem. Eng. (1964), doi:10.1002/cjce.5450420107 |
| tetrafluoromethane | CF4 | sI (expected) | Tse, Klein & McDonald, J. Chem. Phys. (1984), doi:10.1063/1.447569 (a simulation; an experimental structure paper is wanted) |
| ethylene | C2H4 | sI (expected) | Sugahara, Morita & Ohgaki, Chem. Eng. Sci. (2000), doi:10.1016/s0009-2509(00)00226-8 |
| propylene | C3H6 | sII (expected) | Sloan & Koh (2007), guest table; a primary paper on propylene hydrate is wanted |
| isobutane | C4H10 | sII (expected) | Sloan & Koh (2007), guest table; a primary structure paper is wanted |
| n-butane (gauche) | C4H10 | sII (expected) | Davidson et al., Can. J. Chem. (1977), doi:10.1139/v77-512 |
| difluoromethane (R32) | CH2F2 | sI (expected) | Akiya et al., Int. J. Thermophys. (1999), doi:10.1023/a:1022614114505 |
| 1,1,1,2-tetrafluoroethane (R134a) | C2H2F4 | sII (expected) | Akiya et al., Int. J. Thermophys. (1999), doi:10.1023/a:1022614114505 |
| 1,1-difluoroethane (R152a) | C2H4F2 | sI (expected) | Kubota et al., J. Chem. Eng. Jpn. (1984), doi:10.1252/jcej.17.423 |
| 1,1-dichloro-1-fluoroethane (R141b) | C2H3Cl2F | sII (expected) | Brouwer et al., Supramol. Chem. (1997), doi:10.1080/10610279708034955 |
| benzene | C6H6 | sII (expected) | Ripmeester & Ratcliffe, J. Phys. Chem. (1990), doi:10.1021/j100388a006 |
| 1,3-dioxane | C4H8O2 | sII (expected) | Seol, Shin & Park, Front. Chem. (2020), doi:10.3389/fchem.2020.00614, and the Li et al. (2020) paper it cites |
| 1,3-dioxolane | C3H6O2 | sII (expected) | Venkateswaran, Easterfield & Davidson, Can. J. Chem. (1967), doi:10.1139/v67-147 |
| furan | C4H4O | sII (expected) | Sloan & Koh (2007), guest table; a primary paper is wanted |
| 2,5-dihydrofuran | C4H6O | sII (expected) | Sloan & Koh (2007), guest table; a primary paper is wanted |
| cyclobutanone | C4H6O | sII (expected) | Sloan & Koh (2007), guest table; a primary paper is wanted |
| carbon tetrachloride | CCl4 | sII (expected) | Ripmeester & Ratcliffe, J. Phys. Chem. (1990), doi:10.1021/j100388a006; von Stackelberg & Mueller (1954) |
| chloroform | CHCl3 | sII (expected) | von Stackelberg & Mueller, Z. Elektrochem. (1954), doi:10.1002/bbpc.19540580105 |
| 2,3-dimethylbutane | C6H14 | sH (expected) | Mehta & Sloan, J. Chem. Eng. Data (1994), doi:10.1021/je00016a056; Takeya et al., J. Phys. Chem. B (2006), doi:10.1021/jp060198v |
| 2,2,3-trimethylbutane | C7H16 | sH (expected) | Mehta & Sloan, J. Chem. Eng. Data (1994), doi:10.1021/je00016a056 |
| cycloheptane | C7H14 | sH (expected) | Mehta & Sloan, J. Chem. Eng. Data (1994), doi:10.1021/je00016a056 |
| cyclooctane | C8H16 | sH (expected) | Mehta & Sloan, J. Chem. Eng. Data (1994), doi:10.1021/je00016a056 |
| hexamethyleneimine (azepane) | C6H13N | sH (expected) | no primary paper identified yet |

Also left out: pyrrolidine (no source found), n-pentane and n-hexane (reported only as co-guests in sH with
2,2-dimethylbutane; doi:10.1002/anie.200504366), and the semiclathrate cations (TBAB and TBPB are whole reference
structures, not cage guests).

### Full texts requested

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
- Seol, Shin & Park, Front. Chem. (2020), doi:10.3389/fchem.2020.00614, and the Li et al. (2020) paper it cites
- Sloan & Koh (2007), guest table, doi:10.1201/9781420008494
- Sortland & Robinson, Can. J. Chem. Eng. (1964), doi:10.1002/cjce.5450420107
- Sugahara, Morita & Ohgaki, Chem. Eng. Sci. (2000), doi:10.1016/s0009-2509(00)00226-8
- Takeya et al., J. Phys. Chem. B (2006), doi:10.1021/jp060198v
- Tse et al., J. Incl. Phenom. (1986), doi:10.1007/bf00657996
- Tse, Klein & McDonald, J. Chem. Phys. (1984), doi:10.1063/1.447569 (a simulation
- Venkateswaran, Easterfield & Davidson, Can. J. Chem. (1967), doi:10.1139/v67-147
- Zhu et al., Nat. Commun. (2014), doi:10.1038/ncomms5128
- von Stackelberg & Mueller, Z. Elektrochem. (1954), doi:10.1002/bbpc.19540580105
- Sloan & Koh, Clathrate Hydrates of Natural Gases, 3rd ed. (2007), the tables of guests by structure,
  doi:10.1201/9781420008494

For the 24 molecules that are in the list, the full text of the cited papers would also let the statements
above be confirmed beyond title and abstract.

## Geometry

- `H2S` is built from an S-H length of 1.336 Å and an angle of 92.1°, entered from memory of the standard gas-phase
  values; check against NIST CCCBDB before publication.
- Every other new molecule is the MMFF94 conformer of lowest energy out of 30 ETKDGv3 embeddings (seed 7), made with
  RDKit 2026.09.3. A force-field geometry differs from an experimental one by about 0.01 to 0.02 Å in bond lengths:
  a model, not a measurement.
- A molecule is one rigid conformer. Rings are in their lowest chair or envelope; a flexible guest in another
  conformation has to be supplied as a file.
- Without RDKit the script keeps the molecules already in `guests.json`.

## What this does not do yet

- The page does not show the structure and reference of a molecule and does not group the list. The data are in
  `guests.json`; the engine's `Molecule` reads only name, title, elements and coordinates.
- No fit was run with the new molecules. They are tested as rigid bodies (mass centre, bonded atoms, size) and by
  the existing placement test, which puts every built-in molecule into both cages of sI.
- A project that has its own molecule under one of the new names no longer opens, because a project molecule may
  not carry the name of a built-in one (`check_molecules`).

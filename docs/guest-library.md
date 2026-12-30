# Built-in guest molecules: the list, its evidence and what is still open

This is the record of the guest molecules in `fixtures/structures/guests.json`. The source of the list is
`tools/golden/guest_catalogue.json`; `tools/golden/make_guest_library.py` builds `guests.json` from it.

The built-in list is a convenience. A guest that is not in it comes in as a SMILES string or as a `.pdb`, `.mol`,
`.sdf` or `.xyz` file through the molecule builder, so the list does not limit what the engine can refine.

## Rule for the list

A molecule is listed only when **a research paper reports an experiment that determines its hydrate structure**:
X-ray or neutron diffraction (powder or single crystal), or NMR that assigns the structure. Raman alone, phase
equilibria, composition, enthalpy, molecular size, simulation, reviews and textbook tables do not count; the
textbook (Sloan & Koh 2007) was used only to find the papers. No molecule is left out for being rarely used.

"Paper read" says how far the paper was read:

- **full text** (113 of the 144 new molecules): the structure determination was read in the paper itself.
- **abstract** (31): only the abstract could be read, and it names the method and the structure. Publisher sites
  refused most requests, so these are listed and their DOIs are in "Full texts requested" for confirmation.

Molecules that do not meet the rule are in "Not listed" with the reason and the papers that would settle them.

## How it was compiled

Three literature surveys (gases and refrigerants; liquid formers of sI and sII; large guests of sH) searched the
scholarly indexes, followed citations both ways and recorded per paper the method, what it shows, where, and how far
it was read; every DOI was resolved with a tool, and no number was taken from memory. They built on 20 papers and
the textbook read earlier and on five papers supplied by the principal investigator. A separate check sourced the
gas-phase geometries and physical states from NIST. Limits of the survey: some "full text" readings are of
repository copies read through a summarising fetch tool, and the earlier 20 papers were not re-read.

## The first eight molecules

Their coordinates are unchanged; they now carry the same record as the others.

| name | molecule | formula | structure | cage | help gas | paper read | lattice reported | paper(s) | DOI |
|---|---|---|---|---|---|---|---|---|---|
| `CH4` | methane | CH4 | sI | SC, LC | no | full text | a = 11.77(1) A at 5.2 K, CH4/D2O (Davidson 1984); natural CH4-rich hydrate 11.85 A at 113 K (Takeya 2006) | Davidson, Handa, Ratcliffe, Tse & Powell, Nature 311, 142 (1984); Gutt et al., J. Chem. Phys. (2000); Kirchner, Boese, Billups & Norman, J. Am. Chem. Soc. (2004) | 10.1038/311142a0, 10.1063/1.1288789, 10.1021/ja049247c |
| `CO2` | carbon dioxide | CO2 | sI | LC about 98-99 %; SC 59-78 % depending on formation conditions | alone and with one | full text | a = 11.848-11.861 A (recovered samples, about 135 K; Hartmann 2015); 12.04 A (1954) | Hartmann, Hemes, Falenty & Kuhs, arXiv:1511.03921 (2015); Ikeda, Mae, Yamamuro, Matsuo, Ikeda & Ibberson, J. Phys. Chem. A (2000); Takeya, Udachin, Moudrakovski, Susilo & Ripmeester, J. Am. Chem. Soc. (2010; online 2009) | arXiv:1511.03921 (no journal DOI found), 10.1021/jp001313j, 10.1021/ja905426e |
| `N2` | nitrogen | N2 | sII | SC, LC; LC partly doubly occupied at pressure | no | full text | about 17 A (sII); numerical values only in full texts of Chazallon 2002 / Hansen 2016 | Petuya et al., Crystals 8, 145 (2018); Davidson, Handa, Ratcliffe, Ripmeester, Tse et al., Mol. Cryst. Liq. Cryst. (1986) "Crystallographic studies of clathrate hydrates. Part I"; Chazallon & Kuhs, J. Chem. Phys. (2002) | 10.3390/cryst8040145, 10.1080/00268948608080205, 10.1063/1.1480861 |
| `Xe` | xenon | Xe | sI | SC, LC | alone and with one | full text | a = 11.84 +/- 0.02 A at 110 K (Bertie & Jacobs 1982); 11.97 A near 0 C (1954) | von Stackelberg & Mueller, Z. Elektrochem. 58, 25 (1954); Bertie & Jacobs, J. Chem. Phys. (1982); Ikeda, Mae, Yamamuro, Matsuo, Ikeda & Ibberson, J. Phys. Chem. A (2000) | 10.1002/bbpc.19540580105, 10.1063/1.444198, 10.1021/jp001313j |
| `R22` | chlorodifluoromethane (R22) | CHClF2 | sI | LC in sI (not in abstract); LC in sII | alone and with one | abstract |  | Mok, Lim, Choi, Yun, Lee, Ko et al., Phys. Chem. Chem. Phys. 23, 15693 (2021); Lim, Mok & Seo, Energy (2024); Lee, Moon, Cho, Jung & Kang, J. Ind. Eng. Chem. (2022) | 10.1039/d1cp02327f, 10.1016/j.energy.2024.132474, 10.1016/j.jiec.2022.03.051 |
| `THF` | tetrahydrofuran | C4H8O | sII | 5^12 6^4 | alone and with one | full text | a = 17.160(3) A (with CO2; Shin 2009, temperature not stated). Textbook quotes: 17.194 A (Udachin 2002), 17.170 A (-138 C) | Shin, Lee, Im, Han, Lee et al., Chem. Eng. Sci. 64, 5125 (2009); Mak & McMullan, J. Chem. Phys. (1965); Jones, Marshall, Chakoumakos, Rawn & Ishii, J. Phys. Chem. B (2003) | 10.1016/j.ces.2009.08.019, 10.1063/1.1703229, 10.1021/jp020513n |
| `EtOH` | ethanol | C2H6O | sII | 5^12 6^4 of sII (with CH4); about a tenth of the 5^12 6^2 cages of sI (with CO2, inferred) | yes | abstract | sI with CO2: a = 11.8577(5) A at 113 K against 11.8434(8) A for plain CO2 hydrate (Makiya 2010, via SciSpace); sII with CH4: value not in abstract | Yasuda, Takeya, Sakashita, Yamawaki & Ohmura, J. Phys. Chem. C (2009); Kirchner, Boese, Billups & Norman, J. Am. Chem. Soc. (2004); Facq, Danede & Chazallon, J. Phys. Chem. A (2010) | 10.1021/jp901685t, 10.1021/ja049247c, 10.1021/jp101440y |
| `NH` | neohexane (2,2-dimethylbutane) | C6H14 | sH | 5^12 6^8 (large cage) | yes | full text | CH4: a = 12.2389(4), c = 10.0547(5) A (163 K; Takeya 2010); a = 12.165, c = 10.002 A (93 K) to a = 12.213, c = 10.028 A (168 K) (Murayama 2014); a = 12.150(9), c = 10.009(3) A (113 K; Takeya 2006); a = 12.19, c = 10.01… | Ripmeester & Ratcliffe, J. Phys. Chem. 94, 8773 (1990); Takeya, Udachin, Moudrakovski, Susilo & Ripmeester, J. Am. Chem. Soc. 132, 524 (2010); Murayama, Takeya, Alavi & Ohmura, J. Phys. Chem. C 118, 21323 (2014) | 10.1021/j100388a006, 10.1021/ja905426e, 10.1021/jp5058786 |

- Ethanol: a PXRD paper places ethanol in the large cage of sII with CH4 (doi:10.1021/jp901685t, abstract). With CO2
  the hydrate stays sI and ethanol in the cages is inferred (doi:10.1039/c002187c). No paper read assigns a structure
  to a gas-free ethanol hydrate.
- The geometry check found that three of these coordinates differ from experiment: N2 (bond 1.120 Å against re
  1.0977), CH4 (C-H 1.110 against 1.087) and R22 (an idealised tetrahedron; C-F and C-Cl about 0.03 Å long). They
  are the lab script's and the reference structures' values, and GSAS-II comparisons rest on them, so they were
  not changed here: this is a decision for the maintainers.

## The 144 molecules added

"Structure" is what the molecule itself forms; conditions and help gases are in the notes below. The engine does
not use these fields: any molecule can be placed in any cage of sI, sII or sH. Lattice constants are those the
papers give and can serve as start values.

### Structure I

| name | molecule | formula | structure | cage | help gas | paper read | lattice reported | paper(s) | DOI |
|---|---|---|---|---|---|---|---|---|---|
| `H2S` | hydrogen sulfide | H2S | sI | SC, LC (cages not refined in the papers read) | no | full text | a = 12.00 A (near 0 C, simple hydrate; von Stackelberg & Mueller 1954) | von Stackelberg & Mueller, Z. Elektrochem. 58, 25 (1954); Mak & McMullan, J. Chem. Phys. (1965) | 10.1002/bbpc.19540580105, 10.1063/1.1703229 |
| `N2O` | nitrous oxide | N2O | sI | SC and LC | alone and with one | full text | a = 12.03 A (von Stackelberg & Mueller 1954) | von Stackelberg & Mueller, Z. Elektrochem. 58, 25 (1954); Takeya et al., Cryst. Growth Des. (2022); Yang et al., Energy Fuels (2016) | 10.1002/bbpc.19540580105, 10.1021/acs.cgd.1c01286, 10.1021/acs.energyfuels.6b01972 |
| `SO2` | sulfur dioxide | SO2 | sI | SC, LC (from composition) | no | full text | a = 11.94 A near 0 C (von Stackelberg & Mueller 1954) | von Stackelberg & Mueller, Z. Elektrochem. 58, 25 (1954) | 10.1002/bbpc.19540580105 |
| `Cl2` | chlorine | Cl2 | sI | LC full; SC 32.5 % (single crystal 2013) | no | full text | a = 11.82(1) A at 4 C (Pauling & Marsh 1952); 12.03 A (von Stackelberg & Mueller 1954) | Pauling & Marsh, PNAS 38, 112 (1952); von Stackelberg & Mueller, Z. Elektrochem. 58, 25 (1954); Udachin et al., J. Phys. Chem. C (2013) | 10.1073/pnas.38.2.112, 10.1002/bbpc.19540580105, 10.1021/jp402399r |
| `NF3` | nitrogen trifluoride | NF3 | sI | LC full, SC partly | no | abstract | a = 11.91 A at 110 K (Davidson 1984); 11.87 A (Kim 2018) | Davidson, Garg, Ratcliffe, Tse & Gough, Can. J. Chem. (1984); Kim, Choi & Seo, Fluid Phase Equilib. 471, 55 (2018) | 10.1139/v84-204, 10.1016/j.fluid.2018.04.013 |
| `C2H2` | acetylene (ethyne) | C2H2 | sI | LC full, SC 60 % | no | abstract |  | Kirchner, Boese, Billups & Norman, J. Am. Chem. Soc. (2004) | 10.1021/ja049247c |
| `CH3F` | fluoromethane (methyl fluoride, HFC-41) | CH3F | sI | SC and LC in sI | alone and with one | full text | sII with 2-propanol: a = 17.2259(5) A; tetragonal at 93 K a = 12.304(1), c = 16.925(2) A (Kamiya 2025) | Trueba, Kroon, Peters, Moudrakovski, Ratcliffe et al., J. Chem. Phys. (2014); Kamiya, Takeya & Ohmura, J. Mol. Struct. (2025) | 10.1063/1.4874636, 10.1016/j.molstruc.2025.144892 |
| `CH3Cl` | chloromethane (methyl chloride) | CH3Cl | sI | not stated | no | full text | a = 12.00 A (von Stackelberg & Mueller 1954) | von Stackelberg & Mueller, Z. Elektrochem. 58, 25 (1954) | 10.1002/bbpc.19540580105 |
| `CH3Br` | bromomethane (methyl bromide) | CH3Br | sI | not stated | no | full text | a = 12.09 A (von Stackelberg & Mueller 1954) | von Stackelberg & Mueller, Z. Elektrochem. 58, 25 (1954) | 10.1002/bbpc.19540580105 |
| `CH3SH` | methanethiol (methyl mercaptan) | CH4S | sI | not stated | no | full text | a = 12.12 A (von Stackelberg & Mueller 1954) | von Stackelberg & Mueller, Z. Elektrochem. 58, 25 (1954) | 10.1002/bbpc.19540580105 |
| `BrCl` | bromine chloride | BrCl | sI | not stated | no | full text | a = 12.02 A (von Stackelberg & Mueller 1954) | von Stackelberg & Mueller, Z. Elektrochem. 58, 25 (1954) | 10.1002/bbpc.19540580105 |
| `COS` | carbonyl sulfide | COS | sI | not stated | no | full text |  | von Stackelberg & Mueller, Z. Elektrochem. 58, 25 (1954) | 10.1002/bbpc.19540580105 |
| `C2H6` | ethane | C2H6 | sI | LC; SC about 5 % occupied | no | abstract |  | Udachin, Ratcliffe & Ripmeester, J. Supramol. Chem. (2002); Takeya, Udachin, Moudrakovski, Susilo & Ripmeester, J. Am. Chem. Soc. (2010; online 2009); Hirai et al., J. Chem. Phys. (2008) | 10.1016/s1472-7862(03)00049-2, 10.1021/ja905426e, 10.1063/1.3036006 |
| `C2H4` | ethylene | C2H4 | sI | LC (taken as full) and SC 38 % | no | abstract |  | Takeya & Hachikubo, J. Phys. Chem. C 125, 28150 (2021) | 10.1021/acs.jpcc.1c09464 |
| `EO` | ethylene oxide | C2H4O | sI | LC (SC partly; not in abstracts read) | no | abstract | a = 11.89 +/- 0.02 A at 110 +/- 20 K (Bertie 1975) | Hollander & Jeffrey, J. Chem. Phys. (1977); Bertie, Bates & Hendricksen, Can. J. Chem. (1975); Udachin, Ratcliffe & Ripmeester, J. Phys. Chem. B 111, 11366 (2007) | 10.1063/1.433682, 10.1139/v75-009, 10.1021/jp071342v |
| `R152a` | 1,1-difluoroethane (R152a, HFC-152a) | C2H4F2 | sI | LC only (Raman, to 370 MPa); hydration number 7.74 from Rietveld | no | abstract |  | Mok, Choi & Seo, Water Res. 193, 116882 (2021); Sugahara, Endo, Miyauchi et al., J. Chem. Eng. Data 56, 4592 (2011) | 10.1016/j.watres.2021.116882, 10.1021/je200543d |
| `R23` | trifluoromethane (R23, HFC-23) | CHF3 | sI | LC and SC (Raman, computation); LC preferred with N2 | no | abstract |  | Kim, Shin, Ko, Kim, Han et al., Chem. Eng. J. 306, 298 (2016); Kim, Ko & Seo, ACS Sustainable Chem. Eng. 5, 5485 (2017); Ko et al., Korean J. Chem. Eng. (2023) | 10.1016/j.cej.2016.07.067, 10.1021/acssuschemeng.7b00821, 10.1007/s11814-023-1385-3 |
| `VinylF` | vinyl fluoride | C2H3F | sI | not stated | no | full text | a = 11.914(2) A at 80-100 K (Brouwer 1997) | Brouwer, Brouwer, Maclaurin et al., Supramol. Chem. 8, 361 (1997) | 10.1080/10610279708034955 |
| `VDF` | vinylidene fluoride (1,1-difluoroethene) | C2H2F2 | sI | not stated | no | full text | a = 11.937(2) A at 80-100 K (Brouwer 1997) | Brouwer, Brouwer, Maclaurin et al., Supramol. Chem. 8, 361 (1997) | 10.1080/10610279708034955 |
| `cDFE12` | cis-1,2-difluoroethene | C2H2F2 | sI | not stated | no | full text | a = 11.906(3) A at 80-100 K (Brouwer 1997) | Brouwer, Brouwer, Maclaurin et al., Supramol. Chem. 8, 361 (1997) | 10.1080/10610279708034955 |
| `CO` | carbon monoxide | CO | sI and sII | SC, LC; LC doubly occupied in sII | no | full text | sI a = 11.877(4) A at 90 K; sII a = 17.0344(1) A at 25 K | Davidson et al., Nature 328, 418 (1987); Zhu et al., Nat. Commun. 5, 4128 (2014); Jeong et al., Chem. Eng. J. (2021/2022) | 10.1038/328418a0, 10.1038/ncomms5128, 10.1016/j.cej.2021.132076 |
| `cC3H6` | cyclopropane | C3H6 | sI and sII | LC | no | abstract | sI: a = 11.98 +/- 0.02 A at 110 +/- 20 K (Bertie 1975) | Bertie, Bates & Hendricksen, Can. J. Chem. (1975) | 10.1139/v75-009 |
| `TMO` | trimethylene oxide (oxetane) | C3H6O | sI and sII | large cage (5^12 6^2 in sI; 5^12 6^4 in sII) | no | abstract | not given in the abstracts read. Sloan & Koh Table 2.5b quote sII a = 17.095 A (-138 C) and sI a = 12.11 A (-52 C, Rawn et al. 2002); primary sources not read | Rondinone, Chakoumakos, Rawn & Ishii, J. Phys. Chem. B 107, 6046 (2003); Udachin, Ratcliffe & Ripmeester, J. Phys. Chem. B (2007) | 10.1021/jp027127q, 10.1021/jp071342v |

### Structure II

| name | molecule | formula | structure | cage | help gas | paper read | lattice reported | paper(s) | DOI |
|---|---|---|---|---|---|---|---|---|---|
| `H2` | hydrogen | H2 | sII | SC single, LC 2-4 molecules | alone and with one | full text | a = 17.047(10) A at 220 MPa, 234 K (Mao 2002) | Mao et al., Science 297, 2247 (2002); Lokshin et al., Phys. Rev. Lett. 93, 125503 (2004); Brant Carvalho et al., Crystals (2021/2022) | 10.1126/science.1075394, 10.1103/physrevlett.93.125503, 10.3390/cryst12010009 |
| `Ar` | argon | Ar | sII | SC, LC; LC occupancy rises with pressure | no | full text | a = 17.07(4) A at 100 K (Davidson 1984) | Davidson, Handa, Ratcliffe, Tse & Powell, Nature 311, 142 (1984); Takeya et al., ChemPhysChem (2019); Manakov et al., J. Incl. Phenom. (2004) | 10.1038/311142a0, 10.1002/cphc.201900591, 10.1023/b:jiph.0000016594.91267.7a |
| `Kr` | krypton | Kr | sII | SC, LC | no | full text | a = 17.01(1) A at 5.7 K, D2O (Davidson 1984) | Davidson, Handa, Ratcliffe, Tse & Powell, Nature 311, 142 (1984); Takeya et al., ChemPhysChem (2019) | 10.1038/311142a0, 10.1002/cphc.201900591 |
| `O2` | oxygen | O2 | sII | SC, LC (LC partly doubly occupied at pressure) | no | full text | a = 17.070(1) A at 5.7 K, D2O (Tse 1986) | Tse, Handa, Ratcliffe & Powell, J. Incl. Phenom. 4, 235 (1986); Chazallon & Kuhs, J. Chem. Phys. (2002); Davidson, Handa, Ratcliffe, Ripmeester, Tse et al., Mol. Cryst. Liq. Cryst. (1986) "Crystallographic studies of clathrate hydrates. Part I" | 10.1007/bf00657996, 10.1063/1.1480861, 10.1080/00268948608080205 |
| `SF6` | sulfur hexafluoride | SF6 | sII | LC only (assumed full in the Rietveld model); N2 in SC and a little in LC for SF6+N2 | no | full text | a = 17.09 A at 133 K (pure SF6 hydrate, Ko & Seo 2020); 17.10 A (SF6 + N2, Ko 2021) | Ko & Seo, Chem. Eng. J. 400, 125973 (2020); Ko et al., Chem. Eng. J. 405, 126956 (2021); Cha, Lee, Lee, Lee & Seo, Environ. Sci. Technol. 44, 6117 (2010) | 10.1016/j.cej.2020.125973, 10.1016/j.cej.2020.126956, 10.1021/es1004818 |
| `NO` | nitric oxide | NO | sII | not stated | no | abstract |  | Hallbrucker, Angew. Chem. Int. Ed. Engl. (1994) | 10.1002/anie.199406911 |
| `CH3I` | iodomethane | CH3I | sII | 5^12 6^4 (M.2H2S.17H2O) | yes | full text | a = 17.37 A (with H2S; temperature not stated) | von Stackelberg & Mueller, Z. Elektrochem. 58, 25 (1954) | 10.1002/bbpc.19540580105 |
| `CS2` | carbon disulfide | CS2 | sII | 5^12 6^4 (M.2H2S.17H2O) | yes | full text | a = 17.30 A (with H2S; temperature not stated) | von Stackelberg & Mueller, Z. Elektrochem. 58, 25 (1954) | 10.1002/bbpc.19540580105 |
| `C3H8` | propane | C3H8 | sII | LC | no | abstract | a = 17.40 A for the propane + H2S double hydrate (von Stackelberg & Mueller 1954); simple-hydrate value not in the abstracts read | von Stackelberg & Mueller, Z. Elektrochem. 58, 25 (1954); Rawn, Rondinone, Chakoumakos et al., Can. J. Phys. 81, 431 (2003); Kirchner, Boese, Billups & Norman, J. Am. Chem. Soc. (2004) | 10.1002/bbpc.19540580105, 10.1139/p03-022, 10.1021/ja049247c |
| `iC4H10` | isobutane | C4H10 | sII | LC | no | full text | a = 17.53 A (von Stackelberg & Mueller 1954) | von Stackelberg & Mueller, Z. Elektrochem. 58, 25 (1954); Takeya et al., Chem. Eur. J. (2014); Kida et al., Chem. Eng. Sci. (2015) | 10.1002/bbpc.19540580105, 10.1002/chem.201403575, 10.1016/j.ces.2015.08.047 |
| `nC4H10` | n-butane | C4H10 | sII | LC, gauche conformer | yes | full text |  | Ripmeester & Ratcliffe, J. Phys. Chem. 94, 8773 (1990); Takeya et al., Chem. Eur. J. (2014); Kida et al., Chem. Eng. Sci. (2015) | 10.1021/j100388a006, 10.1002/chem.201403575, 10.1016/j.ces.2015.08.047 |
| `neoC5H12` | neopentane | C5H12 | sII | LC | yes | full text |  | Ripmeester & Ratcliffe, J. Phys. Chem. 94, 8773 (1990) | 10.1021/j100388a006 |
| `iC4H8` | isobutylene | C4H8 | sII | LC | yes | full text |  | Ripmeester & Ratcliffe, J. Phys. Chem. 94, 8773 (1990) | 10.1021/j100388a006 |
| `c2C4H8` | cis-2-butene | C4H8 | sII | LC | yes | full text |  | Ripmeester & Ratcliffe, J. Phys. Chem. 94, 8773 (1990) | 10.1021/j100388a006 |
| `Allene` | allene (propadiene) | C3H4 | sII | LC | yes | full text |  | Ripmeester & Ratcliffe, J. Phys. Chem. 94, 8773 (1990) | 10.1021/j100388a006 |
| `R125` | pentafluoroethane (R125, HFC-125; called HFC-125a by some authors) | C2HF5 | sII | LC | no | full text | a = 17.105(2) A at 80-100 K (Brouwer 1997) | Brouwer, Brouwer, Maclaurin et al., Supramol. Chem. 8, 361 (1997); Choi, Lee, Mok, Lee, Lee & Seo, Chem. Eng. J. 358, 598 (2019) | 10.1080/10610279708034955, 10.1016/j.cej.2018.10.032 |
| `R143a` | 1,1,1-trifluoroethane (R143a) | C2H3F3 | sII | not stated | no | full text | a = 17.111(2) A at 80-100 K (Brouwer 1997) | Brouwer, Brouwer, Maclaurin et al., Supramol. Chem. 8, 361 (1997) | 10.1080/10610279708034955 |
| `R116` | hexafluoroethane (R116) | C2F6 | sII | LC only | no | full text | a = 17.174(3) A at 80-100 K (Brouwer 1997) | Brouwer, Brouwer, Maclaurin et al., Supramol. Chem. 8, 361 (1997); Kim, Shin, Ko, Kim, Han et al., Chem. Eng. J. 306, 298 (2016); Kim, Ko & Seo, J. Chem. Thermodyn. (2017) | 10.1080/10610279708034955, 10.1016/j.cej.2016.07.067, 10.1016/j.jct.2017.06.016 |
| `R141b` | 1,1-dichloro-1-fluoroethane (R141b) | C2H3Cl2F | sII | not stated | no | full text | a = 17.234(3) A at 80-100 K (Brouwer 1997) | Brouwer, Brouwer, Maclaurin et al., Supramol. Chem. 8, 361 (1997) | 10.1080/10610279708034955 |
| `R134a` | 1,1,1,2-tetrafluoroethane (R134a, HFC-134a) | C2H2F4 | sII | LC only (assumed from size; hydration number 17) | no | full text | a = 17.18 A at 133.15 K (Lee 2016) | Lee, Lee, Lee & Seo, Korean J. Chem. Eng. 33 (2016), article pages incl. 1429; Seo, Tajima, Yamasaki, Takeya, Ebinuma & Kiyono, Environ. Sci. Technol. 38, 4635 (2004); Go et al., Energy Fuels (2024) | 10.1007/s11814-015-0268-7, 10.1021/es0497072, 10.1021/acs.energyfuels.4c03766 |
| `C2H5Cl` | chloroethane (ethyl chloride) | C2H5Cl | sII | not stated | no | full text | a = 17.30 A (von Stackelberg & Mueller 1954) | von Stackelberg & Mueller, Z. Elektrochem. 58, 25 (1954) | 10.1002/bbpc.19540580105 |
| `R21` | dichlorofluoromethane (R21) | CHCl2F | sII | not stated | no | full text | a = 17.145(1) A at 80-100 K (Brouwer 1997) | Brouwer, Brouwer, Maclaurin et al., Supramol. Chem. 8, 361 (1997) | 10.1080/10610279708034955 |
| `R143` | 1,1,2-trifluoroethane (R143) | C2H3F3 | sII | not stated | no | full text | a = 17.103(4) A at 80-100 K (Brouwer 1997) | Brouwer, Brouwer, Maclaurin et al., Supramol. Chem. 8, 361 (1997) | 10.1080/10610279708034955 |
| `R124` | 2-chloro-1,1,1,2-tetrafluoroethane (R124) | C2HClF4 | sII | not stated | no | full text | a = 17.208(2) A at 80-100 K (Brouwer 1997) | Brouwer, Brouwer, Maclaurin et al., Supramol. Chem. 8, 361 (1997) | 10.1080/10610279708034955 |
| `iC3H7F` | 2-fluoropropane | C3H7F | sII | not stated | no | full text | a = 17.129(6) A at 80-100 K (Brouwer 1997) | Brouwer, Brouwer, Maclaurin et al., Supramol. Chem. 8, 361 (1997) | 10.1080/10610279708034955 |
| `R245cb` | 1,1,1,2,2-pentafluoropropane (R245cb) | C3H3F5 | sII | not stated | no | full text | a = 17.187(9) A at 80-100 K (Brouwer 1997) | Brouwer, Brouwer, Maclaurin et al., Supramol. Chem. 8, 361 (1997) | 10.1080/10610279708034955 |
| `tBuF` | tert-butyl fluoride | C4H9F | sII | not stated | no | full text | a = 17.194(6) A at 80-100 K (Brouwer 1997) | Brouwer, Brouwer, Maclaurin et al., Supramol. Chem. 8, 361 (1997) | 10.1080/10610279708034955 |
| `R1234zeE` | trans-1,3,3,3-tetrafluoropropene (HFO-1234ze(E)) | C3H2F4 | sII | LC (with CH4 in SC) | yes | abstract |  | Nemoto, Ikeda, Mori, Alavi, Takeya et al., New J. Chem. (2019) | 10.1039/c9nj02605c |
| `R245fa` | 1,1,1,3,3-pentafluoropropane (HFC-245fa) | C3H3F5 | sII | LC (with CH4 in SC) | yes | abstract |  | Kodera, Matsueda, Belosludov et al., J. Phys. Chem. C (2020) | 10.1021/acs.jpcc.0c05565 |
| `PO` | propylene oxide | C3H6O | sII | 5^12 6^4 | no | abstract | a = 17.086 to 17.282 A (5 to 250 K, deuterate; Jones & Nevers abstract) | Jones & Nevers, J. Phys. Chem. C (2010) | 10.1021/jp904479r |
| `Acetone` | acetone | C3H6O | sII | large cage (Xe excluded from it; 129Xe NMR) | alone and with one | abstract | not in any text read. Sloan & Koh Table 2.5b quote 17.16 A at -38 C (1961) and 17.181 A | Storhaug, Liebig & Bowers, J. Phys. Chem. B (2002); Sugahara, Haag, Warntjes, Prasad, Sloan, Koh & Sum, J. Phys. Chem. C (2010); Pakhomova et al., J. Phys. Chem. Lett. (2022) | 10.1021/jp0155260, 10.1021/jp105379x, 10.1021/acs.jpclett.1c03911 |
| `Furan` | furan | C4H4O | sII | 5^12 6^4 (small cages empty) | alone and with one | abstract | not in any text read (plotted in Fig. 2 of Takeya 2018). Sloan & Koh quote 17.3 A at -10 C | Takeya, Alavi, Hashimoto, Yasuda, Yamauchi & Ohmura, J. Phys. Chem. C 122, 18134 (2018); Tsuda, Ogata, Hashimoto, Sugahara, Moritoki & Ohgaki, Chem. Eng. Sci. (2009) | 10.1021/acs.jpcc.8b05314, 10.1016/j.ces.2009.06.018 |
| `DHF` | 2,5-dihydrofuran | C4H6O | sII | 5^12 6^4 (near centre without CH4, off-centre with CH4) | alone and with one | full text | a = 17.13486(36) A (100 K, simple hydrate); 17.06365(59) A (100 K, with CH4) | Kim, Park & Cha, Korean J. Chem. Eng. (2024); read as Research Square preprint rs-3287491 v1 | 10.1007/s11814-024-00116-2 |
| `THP` | tetrahydropyran | C5H10O | sII | 5^12 6^4 | alone and with one | abstract | a = 17.289 A (153 K, simple hydrate; Takeya 2018 as quoted in Seol 2020); 17.316 A (-100 C; Udachin 2002 as quoted by Sloan & Koh) | Udachin, Ratcliffe & Ripmeester, J. Supramol. Chem. 2, 405 (2002); Takeya, Alavi, Hashimoto, Yasuda, Yamauchi & Ohmura, J. Phys. Chem. C 122, 18134 (2018); Narayanan, Imasato, Takeya, Alavi & Ohmura, J. Phys. Chem. C (2015) | 10.1016/s1472-7862(03)00049-2, 10.1021/acs.jpcc.8b05314, 10.1021/acs.jpcc.5b08220 |
| `CP` | cyclopentane | C5H10 | sII | 5^12 6^4 | alone and with one | abstract | not in any text read (Takeya 2018 Fig. 2) | Takeya, Alavi, Hashimoto, Yasuda, Yamauchi & Ohmura, J. Phys. Chem. C 122, 18134 (2018) | 10.1021/acs.jpcc.8b05314 |
| `CH` | cyclohexane | C6H12 | sII | 5^12 6^4 | yes | full text | a = 17.480 A (150 K, with CH4) | Ripmeester & Ratcliffe, J. Phys. Chem. 94, 8773 (1990); Seol, Shin & Park, Front. Chem. 8, 614 (2020) | 10.1021/j100388a006, 10.3389/fchem.2020.00614 |
| `Bz` | benzene | C6H6 | sII | 5^12 6^4 | yes | full text | a = 17.48 A (with H2S; temperature not stated) | Ripmeester & Ratcliffe, J. Phys. Chem. 94, 8773 (1990); von Stackelberg & Mueller, Z. Elektrochem. 58, 25 (1954); Udachin, Ratcliffe & Ripmeester, J. Supramol. Chem. 2, 405 (2002) | 10.1021/j100388a006, 10.1002/bbpc.19540580105, 10.1016/s1472-7862(03)00049-2 |
| `CHO` | cyclohexene oxide (7-oxabicyclo[4.1.0]heptane) | C6H10O | sII | 5^12 6^4 | yes | full text | a = 17.382 A (150 K, with CH4) | Ripmeester & Ratcliffe, J. Phys. Chem. 94, 8773 (1990); Seol, Shin & Park, Front. Chem. 8, 614 (2020) | 10.1021/j100388a006, 10.3389/fchem.2020.00614 |
| `ECH14` | 1,4-epoxycyclohexane (7-oxabicyclo[2.2.1]heptane) | C6H10O | sII | 5^12 6^4 | alone and with one | full text | a = 17.333 A (150 K, simple); 17.330 A (150 K, with CH4) | Seol, Shin & Park, Front. Chem. 8, 614 (2020) | 10.3389/fchem.2020.00614 |
| `Norbornane` | norbornane | C7H12 | sII | large cage by size (Xe seen only in small cages) | yes | full text |  | Ripmeester & Ratcliffe, J. Phys. Chem. 94, 8773 (1990) | 10.1021/j100388a006 |
| `MeCN` | acetonitrile | C2H3N | sII | large cage by size (Xe seen only in small cages) | yes | full text |  | Ripmeester & Ratcliffe, J. Phys. Chem. 94, 8773 (1990) | 10.1021/j100388a006 |
| `MeFormate` | methyl formate | C2H4O2 | sII | large cage by size (Xe seen only in small cages) | yes | full text |  | Ripmeester & Ratcliffe, J. Phys. Chem. 94, 8773 (1990) | 10.1021/j100388a006 |
| `CH2Cl2` | dichloromethane | CH2Cl2 | sII | 5^12 6^4 | alone and with one | full text | a = 17.31 A (simple; near 0 C); 17.28 A (with H2S) | von Stackelberg & Mueller, Z. Elektrochem. 58, 25 (1954) | 10.1002/bbpc.19540580105 |
| `CHCl3` | chloroform | CHCl3 | sII | 5^12 6^4 | alone and with one | full text | a = 17.30 A (simple); 17.236 A (Udachin 2002 as quoted by Sloan & Koh) | von Stackelberg & Mueller, Z. Elektrochem. 58, 25 (1954) | 10.1002/bbpc.19540580105 |
| `CCl4` | carbon tetrachloride | CCl4 | sII | 5^12 6^4 | yes | full text | a = 17.46 A (with H2S); 17.60 A (with H2Se) | von Stackelberg & Mueller, Z. Elektrochem. 58, 25 (1954) | 10.1002/bbpc.19540580105 |
| `Dioxane14` | 1,4-dioxane | C4H8O2 | sII | 5^12 6^4 | alone and with one | full text | a = 17.190(10) A (pure hydrate); 17.180(10) A (with H2); 17.231(7) A (with CO2); measurement temperatures not stated | Yoon, Han, Park, Choi, Yeon & Lee, J. Phys. Chem. Solids 69, 1432 (2008); Shin, Lee, Im, Han, Lee et al., Chem. Eng. Sci. 64, 5125 (2009); Gough, Ripmeester & Davidson, Can. J. Chem. (1975) | 10.1016/j.jpcs.2007.10.044, 10.1016/j.ces.2009.08.019, 10.1139/v75-311 |
| `Pyrrolidine` | pyrrolidine | C4H9N | sII | 5^12 6^4 | yes | abstract | not in the abstracts read | Shin, Park, Ro, Koh, Seol & Lee, J. Chem. Thermodyn. (2011/2012); Muromachi, Sharifi, Alavi, Ripmeester & Englezos, Cryst. Growth Des. 21, 2828 (2021); Dobrzycki, Taraszewska, Boese & Cyranski, Cryst. Growth Des. (2015) | 10.1016/j.jct.2011.08.018, 10.1021/acs.cgd.0c01745, 10.1021/acs.cgd.5b00527 |
| `Piperidine` | piperidine | C5H11N | sII | 5^12 6^4 | yes | abstract | not in the abstract | Shin, Park, Ro, Koh, Seol & Lee, J. Chem. Thermodyn. (2011/2012) | 10.1016/j.jct.2011.08.018 |
| `CHone` | cyclohexanone | C6H10O | sII | 5^12 6^4 | yes | full text | a = 17.443(1) A (153 K, with CO2) | Kamiya, Kasai, Takeya & Ohmura, Fluid Phase Equilib. (2024) 114175; Ripmeester & Ratcliffe, J. Phys. Chem. 94, 8773 (1990); Strobel, Hester, Sloan & Koh, J. Am. Chem. Soc. (2007) | 10.1016/j.fluid.2024.114175, 10.1021/j100388a006, 10.1021/ja072074h |
| `ETHF` | 3,6-dioxabicyclo[3.1.0]hexane (3,4-epoxytetrahydrofuran) | C4H6O2 | sII | 5^12 6^4 | yes | full text | a = 17.195 A (150 K, with CH4) | Seol, Shin & Park, Front. Chem. 8, 614 (2020) | 10.3389/fchem.2020.00614 |
| `Norbornadien` | norbornadiene (bicyclo[2.2.1]hepta-2,5-diene) | C7H8 | sII | large cage by size | yes | full text |  | Ripmeester & Ratcliffe, J. Phys. Chem. 94, 8773 (1990) | 10.1021/j100388a006 |
| `DHF23` | 2,3-dihydrofuran | C4H6O | sII | 5^12 6^4 | alone and with one | full text | a = 17.12526(51) A (100 K, simple); 17.04578(66) A (100 K, with CH4) | Kim, Park & Cha, Korean J. Chem. Eng. (2024); read as Research Square preprint rs-3287491 v1 | 10.1007/s11814-024-00116-2 |
| `cEB23` | cis-2,3-epoxybutane | C4H8O | sII | 5^12 6^4 | yes | full text | a = 17.274 A (150 K, with CH4) | Seol, ACS Omega (2023), PMC10666149 | 10.1021/acsomega.3c05901 |
| `EB12` | 1,2-epoxybutane | C4H8O | sII | 5^12 6^4 (gauche conformer) | yes | full text | a = 17.249 A (150 K, with CH4) | Seol, ACS Omega (2023), PMC10666149 | 10.1021/acsomega.3c05901 |
| `ClCP` | chlorocyclopentane | C5H9Cl | sII | 5^12 6^4 | yes | full text | a = 17.34(3) A (143 K, with CH4) | Matsumoto, Matsukawa, Kamo, Jeon, Katsuta, Bando, Makino, Sugahara & Ohgaki, J. Chem. Eng. Data 59, 2294 (2014) | 10.1021/je500349v |
| `Pyrrole` | pyrrole | C4H5N | sII | 5^12 6^4 | yes | abstract | not in abstract (pyrrole cell smaller than pyridine cell) | Cha, Lee & Lee, J. Phys. Chem. C (2013) | 10.1021/jp4076564 |
| `Pyridine` | pyridine | C5H5N | sII | 5^12 6^4 | yes | abstract | not in abstract (pyrrole cell smaller than pyridine cell) | Cha, Lee & Lee, J. Phys. Chem. C (2013) | 10.1021/jp4076564 |
| `tBuOH` | tert-butyl alcohol | C4H10O | sII | 5^12 6^4 | yes | abstract | not in abstract | Park, Cha, Shin, Cha, Lee et al., Proc. 6th Int. Conf. Gas Hydrates (2008); Park, Cha, Shin, Lee & Ripmeester, J. Phys. Chem. B (2008) | 10.14288/1.0041017, 10.1021/jp804447r |
| `iPrOH` | 2-propanol | C3H8O | sII | 5^12 6^4 | yes | abstract | not in abstract | Ohmura, Takeya, Uchida & Ebinuma, Ind. Eng. Chem. Res. (2004); Takeya, Fujihisa, Yamawaki, Gotoh, Ohmura et al., Angew. Chem. Int. Ed. (2016) | 10.1021/ie0498089, 10.1002/anie.201602733 |
| `nPrOH` | 1-propanol | C3H8O | sII | 5^12 6^4 (O about 2.75 A from cage water) | yes | abstract | not in abstract | Yasuda, Takeya, Sakashita, Yamawaki & Ohmura, Ind. Eng. Chem. Res. (2009); Udachin, Alavi & Ripmeester, J. Chem. Phys. (2011) | 10.1021/ie900954w, 10.1063/1.3574393 |
| `CPamine` | cyclopentylamine | C5H11N | sII | 5^12 6^4 | alone and with one | abstract | not in abstract | Lee, Ok, Lee, Seo, Moon & Park, J. Environ. Chem. Eng. (2022) | 10.1016/j.jece.2022.108402 |
| `cPrCHO` | cyclopropanecarboxaldehyde | C4H6O | sII | 5^12 6^4 | yes | abstract | not in abstract | Park, Kim, Yoon & Cha, Chem. Eng. J. (2023) | 10.1016/j.cej.2023.147015 |
| `C2H5Br` | bromoethane | C2H5Br | sII | 5^12 6^4 (M.2H2S.17H2O) | yes | full text | a = 17.26 A (with H2S; temperature not stated) | von Stackelberg & Mueller, Z. Elektrochem. 58, 25 (1954) | 10.1002/bbpc.19540580105 |
| `DCE12` | 1,2-dichloroethane | C2H4Cl2 | sII | 5^12 6^4 (M.2H2S.17H2O) | yes | full text | a = 17.51 A (with H2S; temperature not stated) | von Stackelberg & Mueller, Z. Elektrochem. 58, 25 (1954) | 10.1002/bbpc.19540580105 |
| `DMS` | dimethyl sulfide | C2H6S | sII | 5^12 6^4 (M.2H2S.17H2O) | yes | full text | a = 17.39 A (with H2S; temperature not stated) | von Stackelberg & Mueller, Z. Elektrochem. 58, 25 (1954) | 10.1002/bbpc.19540580105 |
| `nC3H7Br` | 1-bromopropane | C3H7Br | sII | 5^12 6^4 (M.2H2S.17H2O) | yes | full text | a = 17.42 A (with H2S; temperature not stated) | von Stackelberg & Mueller, Z. Elektrochem. 58, 25 (1954) | 10.1002/bbpc.19540580105 |
| `CCl3Br` | bromotrichloromethane | CBrCl3 | sII | 5^12 6^4 (M.2H2S.17H2O) | yes | full text | a = 17.57 A (with H2S; temperature not stated) | von Stackelberg & Mueller, Z. Elektrochem. 58, 25 (1954) | 10.1002/bbpc.19540580105 |
| `Chloropicrin` | chloropicrin | CCl3NO2 | sII | 5^12 6^4 (M.2H2S.17H2O) | yes | full text | a = 17.60 A (with H2S; temperature not stated) | von Stackelberg & Mueller, Z. Elektrochem. 58, 25 (1954) | 10.1002/bbpc.19540580105 |

### Structure H (with a help gas)

| name | molecule | formula | structure | cage | help gas | paper read | lattice reported | paper(s) | DOI |
|---|---|---|---|---|---|---|---|---|---|
| `cC4F8` | octafluorocyclobutane (c-C4F8, RC318) | C4F8 | sH | large 5(12)6(8) cage | yes | abstract |  | Kim et al., Chem. Eng. J. (2018/2019) "A novel discovery of a gaseous sH clathrate hydrate former" | 10.1016/j.cej.2018.11.170 |
| `DMEB33` | 3,3-dimethyl-1,2-epoxybutane | C6H12O | sH | 5^12 6^8 | yes | full text | a = 12.210 A, c = 10.032 A (150 K, with CH4) | Seol, ACS Omega (2023), PMC10666149 | 10.1021/acsomega.3c05901 |
| `BrCP` | bromocyclopentane | C5H9Br | sH | 5^12 6^8 | yes | full text | a = 12.32(1) A, c = 10.19(1) A (143 K, with CH4) | Matsumoto, Matsukawa, Kamo, Jeon, Katsuta, Bando, Makino, Sugahara & Ohgaki, J. Chem. Eng. Data 59, 2294 (2014); Jin, Kida & Nagao, J. Phys. Chem. C (2013); Jin, Kida & Nagao, J. Chem. Eng. Data 59, 1704 (2014) | 10.1021/je500349v, 10.1021/jp403430z, 10.1021/je500216u |
| `MeTHF2` | 2-methyltetrahydrofuran | C5H10O | sH | 5^12 6^8 | yes | full text | a = 12.141(3) A, c = 10.018(3) A (113 K, with CH4) | Takeya, Hori, Uchida & Ohmura, J. Phys. Chem. B 110, 12943 (2006); Lee, Lu, Moudrakovski, Ratcliffe & Ripmeester, J. Phys. Chem. B 114, 13393 (2010); Ohmura, Matsuda, Takeya, Ebinuma & Narita, Int. J. Thermophys. (2005) | 10.1021/jp060198v, 10.1021/jp106466s, 10.1007/s10765-005-8100-y |
| `MeDioxane4` | 4-methyl-1,3-dioxane | C5H10O2 | sH | 5^12 6^8 (large cage) | yes | full text | a = 12.2034, c = 10.1149 A (80 K, CH4) | Lee, Lu, Moudrakovski, Ratcliffe & Ripmeester, J. Phys. Chem. B 114, 13393 (2010) | 10.1021/jp106466s |
| `iC5H12` | isopentane (2-methylbutane) | C5H12 | sH | 5^12 6^8 (large cage) | yes | full text | a = 12.15(9), c = 10.031(8) A (113 K, CH4; Takeya 2006); a = 12.1894, c = 10.0811 A (85 K, CH4; Lee 2011); a = 12.135, c = 10.018 A (100 K, CH4; Tezuka 2013) | Ripmeester & Ratcliffe, J. Phys. Chem. 94, 8773 (1990); Takeya, Hori, Uchida & Ohmura, J. Phys. Chem. B 110, 12943 (2006); Lee, Lu, Moudrakovski, Ratcliffe, Ohmura, Alavi & Ripmeester, J. Phys. Chem. A 115, 1650 (2011) | 10.1021/j100388a006, 10.1021/jp060198v, 10.1021/jp1118184 |
| `DMB23` | 2,3-dimethylbutane | C6H14 | sH | 5^12 6^8 (large cage) | yes | full text | a = 12.2541, c = 10.0803 A (85 K, CH4; Lee 2011); a = 12.190, c = 9.997 A (100 K, CH4; Tezuka 2013) | Ripmeester & Ratcliffe, J. Phys. Chem. 94, 8773 (1990); Lee, Lu, Moudrakovski, Ratcliffe, Ohmura, Alavi & Ripmeester, J. Phys. Chem. A 115, 1650 (2011); Tezuka, Murayama, Takeya, Alavi & Ohmura, J. Phys. Chem. C 117, 10473 (2013) | 10.1021/j100388a006, 10.1021/jp1118184, 10.1021/jp4005899 |
| `TMB223` | 2,2,3-trimethylbutane (triptane) | C7H16 | sH | 5^12 6^8 (large cage) | yes | full text |  | Ripmeester & Ratcliffe, J. Phys. Chem. 94, 8773 (1990); Strobel, Koh & Sloan, J. Phys. Chem. B 112, 1885 (2008) | 10.1021/j100388a006, 10.1021/jp7110549 |
| `DMP22` | 2,2-dimethylpentane | C7H16 | sH | 5^12 6^8 (large cage) | yes | full text | a = 12.212(2), c = 10.143(2) A (173 K, Xe + H2S, single crystal); a = 12.23, c = 10.08 A (93 K, CH4, PXRD) | Ripmeester & Ratcliffe, J. Phys. Chem. 94, 8773 (1990); Udachin, Ratcliffe, Enright & Ripmeester, Supramol. Chem. 8, 173 (1997); Kozaki, Takeya & Ohmura, J. Chem. Eng. Data 53, 2820 (2008) | 10.1021/j100388a006, 10.1080/10610279708034933, 10.1021/je800552k |
| `DMP33` | 3,3-dimethylpentane | C7H16 | sH | 5^12 6^8 (large cage) | yes | full text |  | Ripmeester & Ratcliffe, J. Phys. Chem. 94, 8773 (1990) | 10.1021/j100388a006 |
| `HME` | hexamethylethane (2,2,3,3-tetramethylbutane) | C8H18 | sH | 5^12 6^8 (large cage) | yes | full text |  | Ripmeester & Ratcliffe, J. Phys. Chem. 94, 8773 (1990) | 10.1021/j100388a006 |
| `MCP` | methylcyclopentane | C6H12 | sH | 5^12 6^8 (large cage) | yes | full text | a = 12.2011, c = 10.0772 A (85 K, CH4; Lee 2011); a = 12.134, c = 10.031 A (100 K, CH4; Tezuka 2013) | Ripmeester & Ratcliffe, J. Phys. Chem. 94, 8773 (1990); Lee, Lu, Moudrakovski, Ratcliffe, Ohmura, Alavi & Ripmeester, J. Phys. Chem. A 115, 1650 (2011); Tezuka, Murayama, Takeya, Alavi & Ohmura, J. Phys. Chem. C 117, 10473 (2013) | 10.1021/j100388a006, 10.1021/jp1118184, 10.1021/jp4005899 |
| `MCH` | methylcyclohexane | C7H14 | sH | 5^12 6^8 (large cage) | yes | full text | a = 12.203(7), c = 10.056(4) A (163 K, CH4; Takeya 2010); a = 12.180, c = 10.032 A (138 K, CH4; Imasato 2015); a = 12.2014, c = 10.0831 A (85 K, CH4; Lee 2011); a = 12.174, c = 10.019 A (100 K, CH4; Tezuka 2013); a =… | Ripmeester & Ratcliffe, J. Phys. Chem. 94, 8773 (1990); Davidson, Gough, Handa, Ratcliffe, Ripmeester & Tse, J. Phys. Colloques (1987), C1-537 ff. (volume not checked); Takeya, Udachin, Moudrakovski, Susilo & Ripmeester, J. Am. Chem. Soc. 132, 524 (2010) | 10.1021/j100388a006, 10.1051/jphyscol:1987173, 10.1021/ja905426e |
| `DMCH11` | 1,1-dimethylcyclohexane | C8H16 | sH | 5^12 6^8 (large cage) | yes | full text |  | Strobel, Koh & Sloan, J. Phys. Chem. B 112, 1885 (2008); Sugahara, Hara, Hashimoto & Ohgaki, Chem. Eng. Sci. 60, 1783 (2005); Duarte, Shariati & Peters, J. Chem. Eng. Data 54, 1628 (2009) | 10.1021/jp7110549, 10.1016/j.ces.2004.11.011, 10.1021/je800993w |
| `cDMCH12` | cis-1,2-dimethylcyclohexane | C8H16 | sH | 5^12 6^8 (large cage) | yes | full text |  | Ripmeester & Ratcliffe, J. Phys. Chem. 94, 8773 (1990); Sugahara, Hara, Hashimoto & Ohgaki, Chem. Eng. Sci. 60, 1783 (2005) | 10.1021/j100388a006, 10.1016/j.ces.2004.11.011 |
| `cC7H14` | cycloheptane | C7H14 | sH | 5^12 6^8 (large cage) | yes | full text | a = 12.20, c = 9.96 A (93 K, CH4) | Kozaki, Taguchi, Takeya & Ohmura, J. Chem. Eng. Data 55, 3059 (2010) | 10.1021/je9010745 |
| `cC7H12` | cycloheptene | C7H12 | sH | 5^12 6^8 (large cage) | yes | full text |  | Ripmeester & Ratcliffe, J. Phys. Chem. 94, 8773 (1990) | 10.1021/j100388a006 |
| `cC8H16` | cyclooctane | C8H16 | sH | 5^12 6^8 (large cage) | yes | full text |  | Ripmeester & Ratcliffe, J. Phys. Chem. 94, 8773 (1990) | 10.1021/j100388a006 |
| `cC8H14` | cis-cyclooctene | C8H14 | sH | 5^12 6^8 (large cage) | yes | full text |  | Ripmeester & Ratcliffe, J. Phys. Chem. 94, 8773 (1990) | 10.1021/j100388a006 |
| `Adamantane` | adamantane | C10H16 | sH | 5^12 6^8 (large cage) | yes | full text | a = 12.3304(17), c = 9.9206(16) A (123 K, CH4, single crystal) | Ripmeester & Ratcliffe, J. Phys. Chem. 94, 8773 (1990); Kirchner, Boese, Billups & Norman, J. Am. Chem. Soc. 126, 9407 (2004); Davidson, Gough, Handa, Ratcliffe, Ripmeester & Tse, J. Phys. Colloques (1987), C1-537 ff. (volume not checked) | 10.1021/j100388a006, 10.1021/ja049247c, 10.1051/jphyscol:1987173 |
| `Adamantanone` | 2-adamantanone | C10H14O | sH | 5^12 6^8 (large cage) | yes | full text |  | Ripmeester & Ratcliffe, J. Phys. Chem. 94, 8773 (1990) | 10.1021/j100388a006 |
| `TMS` | tetramethylsilane | C4H12Si | sH | 5^12 6^8 (large cage) | yes | full text |  | Ripmeester & Ratcliffe, J. Phys. Chem. 94, 8773 (1990); Davidson, Gough, Handa, Ratcliffe, Ripmeester & Tse, J. Phys. Colloques (1987), C1-537 ff. (volume not checked) | 10.1021/j100388a006, 10.1051/jphyscol:1987173 |
| `TBME` | tert-butyl methyl ether (MTBE) | C5H12O | sH | 5^12 6^8 (large cage) | yes | full text | a = 12.2375(6), c = 10.0282(6) A (163 K, CH4; Takeya 2010); a = 12.203(9), c = 9.894(8) A (90 K, H2; Strobel 2008); a = 12.15(7), c = 10.05(6) A (5 K, H2S, D2O, neutron; Davidson 1987) | Ripmeester & Ratcliffe, J. Phys. Chem. 94, 8773 (1990); Davidson, Gough, Handa, Ratcliffe, Ripmeester & Tse, J. Phys. Colloques (1987), C1-537 ff. (volume not checked); Takeya, Udachin, Moudrakovski, Susilo & Ripmeester, J. Am. Chem. Soc. 132, 524 (2010) | 10.1021/j100388a006, 10.1051/jphyscol:1987173, 10.1021/ja905426e |
| `Pinacolone` | pinacolone (3,3-dimethyl-2-butanone) | C6H12O | sH | 5^12 6^8 (large cage) | yes | full text | a = 12.192(2), c = 9.981(8) A (113 K, CH4; Takeya 2006); a = 12.170, c = 9.992 A (100 K, CH4; Tezuka 2013) | Takeya, Hori, Uchida & Ohmura, J. Phys. Chem. B 110, 12943 (2006); Tezuka, Murayama, Takeya, Alavi & Ohmura, J. Phys. Chem. C 117, 10473 (2013); Davidson, Gough, Handa, Ratcliffe, Ripmeester & Tse, J. Phys. Colloques (1987), C1-537 ff. (volume not checked) | 10.1021/jp060198v, 10.1021/jp4005899, 10.1051/jphyscol:1987173 |
| `PinacolylOH` | pinacolyl alcohol (3,3-dimethyl-2-butanol) | C6H14O | sH | 5^12 6^8 (large cage) | yes | full text | a = 12.251(3), c = 9.966(3) A (113 K, CH4) | Takeya, Hori, Uchida & Ohmura, J. Phys. Chem. B 110, 12943 (2006) | 10.1021/jp060198v |
| `MeTHP3` | 3-methyltetrahydropyran | C6H12O | sH | 5^12 6^8 (large cage) | yes | full text | a = 12.126(3), c = 10.040(3) A (113 K, CH4) | Takeya, Hori, Uchida & Ohmura, J. Phys. Chem. B 110, 12943 (2006); Ohmura, Matsuda, Takeya, Ebinuma & Narita, Int. J. Thermophys. 26, 1515 (2005) | 10.1021/jp060198v, 10.1007/s10765-005-8100-y |
| `MCHone2` | 2-methylcyclohexanone | C7H12O | sH | 5^12 6^8 (large cage) | yes | full text | a = 12.171(4), c = 10.023(5) A (113 K, CH4) | Takeya, Hori, Uchida & Ohmura, J. Phys. Chem. B 110, 12943 (2006) | 10.1021/jp060198v |
| `MCHone4` | 4-methylcyclohexanone | C7H12O | sH | 5^12 6^8 (large cage) | yes | full text | a = 12.157(5), c = 10.068(5) A (113 K, CH4) | Takeya, Hori, Uchida & Ohmura, J. Phys. Chem. B 110, 12943 (2006) | 10.1021/jp060198v |
| `BrCH` | bromocyclohexane | C6H11Br | sH | 5^12 6^8 (large cage) | yes | full text | a = 12.1613(10), c = 10.0352(8) A (83 K, CH4) | Jin, Kida & Nagao, J. Phys. Chem. C 123, 17170 (2019); Jin, Kida & Nagao, J. Phys. Chem. C 117, 23469 (2013); Jin, Kida & Nagao, J. Chem. Eng. Data 59, 1704 (2014) | 10.1021/acs.jpcc.9b04691, 10.1021/jp403430z, 10.1021/je500216u |
| `HMI` | hexamethyleneimine (azepane) | C6H13N | sH | 5^12 6^8 (large cage) | yes | full text | a = 12.24, c = 10.06 A (113 K, CH4) | Shin, Park, Koh, Seol, Ro & Lee, J. Phys. Chem. C 115, 18885 (2011) | 10.1021/jp205433j |
| `BCO2ene` | bicyclo[2.2.2]oct-2-ene | C8H12 | sH | 5^12 6^8 (large cage) | yes | full text |  | Ripmeester & Ratcliffe, J. Phys. Chem. 94, 8773 (1990) | 10.1021/j100388a006 |
| `DMB23ene1` | 2,3-dimethyl-1-butene | C6H12 | sH | 5^12 6^8 (large cage) | yes | full text |  | Ripmeester & Ratcliffe, J. Phys. Chem. 94, 8773 (1990) | 10.1021/j100388a006 |
| `DMB23ene2` | 2,3-dimethyl-2-butene | C6H12 | sH | 5^12 6^8 (large cage) | yes | full text |  | Ripmeester & Ratcliffe, J. Phys. Chem. 94, 8773 (1990) | 10.1021/j100388a006 |
| `DMB33ene1` | 3,3-dimethyl-1-butene | C6H12 | sH | 5^12 6^8 (large cage) | yes | full text |  | Ripmeester & Ratcliffe, J. Phys. Chem. 94, 8773 (1990) | 10.1021/j100388a006 |
| `DMB33yne1` | 3,3-dimethyl-1-butyne | C6H10 | sH | 5^12 6^8 (large cage) | yes | full text |  | Ripmeester & Ratcliffe, J. Phys. Chem. 94, 8773 (1990) | 10.1021/j100388a006 |
| `C2Cl6` | hexachloroethane | C2Cl6 | sH | 5^12 6^8 (large cage) | yes | full text |  | Ripmeester & Ratcliffe, J. Phys. Chem. 94, 8773 (1990); Davidson, Gough, Handa, Ratcliffe, Ripmeester & Tse, J. Phys. Colloques (1987), C1-537 ff. (volume not checked) | 10.1021/j100388a006, 10.1051/jphyscol:1987173 |
| `MePip1` | 1-methylpiperidine (N-methylpiperidine) | C6H13N | sH | 5^12 6^8 (large cage) | yes | full text | a = 12.25, c = 10.07 A (113 K, CH4; Shin 2011); a = 12.198, c = 10.046 A (153 K, CH4; Imasato 2015) | Shin, Park, Koh, Seol, Ro & Lee, J. Phys. Chem. C 115, 18885 (2011); Imasato, Murayama, Takeya, Alavi & Ohmura, Can. J. Chem. 93, 906 (2015); Yamamoto, Misawa, Ito, Takeya, Alavi & Ohmura, J. Phys. Chem. C 128, 1312 (2024) | 10.1021/jp205433j, 10.1139/cjc-2014-0553, 10.1021/acs.jpcc.3c06276 |
| `MePip2` | 2-methylpiperidine | C6H13N | sH | 5^12 6^8 (large cage) | yes | full text |  | Shin, Park, Koh, Seol, Ro & Lee, J. Phys. Chem. C 115, 18885 (2011) | 10.1021/jp205433j |
| `MePip3` | 3-methylpiperidine | C6H13N | sH | 5^12 6^8 (large cage) | yes | full text |  | Shin, Park, Koh, Seol, Ro & Lee, J. Phys. Chem. C 115, 18885 (2011) | 10.1021/jp205433j |
| `MePip4` | 4-methylpiperidine | C6H13N | sH | 5^12 6^8 (large cage) | yes | full text |  | Shin, Park, Koh, Seol, Ro & Lee, J. Phys. Chem. C 115, 18885 (2011) | 10.1021/jp205433j |
| `MP2` | 2-methylpentane | C6H14 | sH | 5^12 6^8 (large cage) | yes | full text | a = 12.2003, c = 10.0709 A (85 K, CH4) | Lee, Lu, Moudrakovski, Ratcliffe, Ohmura, Alavi & Ripmeester, J. Phys. Chem. A 115, 1650 (2011) | 10.1021/jp1118184 |
| `MP3` | 3-methylpentane | C6H14 | sH | 5^12 6^8 (large cage) | yes | full text | a = 12.2241, c = 10.0721 A (85 K, CH4) | Lee, Lu, Moudrakovski, Ratcliffe, Ohmura, Alavi & Ripmeester, J. Phys. Chem. A 115, 1650 (2011); Fuseya, Takeya & Hachikubo, RSC Adv. (2020) | 10.1021/jp1118184, 10.1039/d0ra02748k |
| `cC7one` | cycloheptanone | C7H12O | sH | 5^12 6^8 (large cage) | yes | full text | a = 12.19, c = 9.96 A (93 K, CH4) | Kozaki, Taguchi, Takeya & Ohmura, J. Chem. Eng. Data 55, 3059 (2010) | 10.1021/je9010745 |
| `Oxepane` | oxepane (oxacycloheptane, hexamethylene oxide) | C6H12O | sH | 5^12 6^8 (large cage) | yes | full text | a = 12.18, c = 9.98 A (93 K, CH4) | Kozaki, Taguchi, Takeya & Ohmura, J. Chem. Eng. Data 55, 3059 (2010) | 10.1021/je9010745 |
| `ClCH` | chlorocyclohexane | C6H11Cl | sH | 5^12 6^8 (large cage) | yes | full text | a = 12.1494(12), c = 10.0163(9) A (83 K, CH4) | Jin, Kida & Nagao, J. Phys. Chem. C 123, 17170 (2019) | 10.1021/acs.jpcc.9b04691 |
| `ICH` | iodocyclohexane | C6H11I | sH | 5^12 6^8 (large cage) | yes | full text | a = 12.166(4), c = 10.056(3) A (83 K, CH4) | Jin, Kida & Nagao, J. Phys. Chem. C 123, 17170 (2019) | 10.1021/acs.jpcc.9b04691 |
| `HFCP` | 1,1,2,2,3,3,4-heptafluorocyclopentane | C5H3F7 | sH | 5^12 6^8 (large cage) | yes | full text | a = 12.21(2), c = 10.02(1) A (173 K, CH4) | Suzuki, Matsumoto, Katsuta, Hashimoto, Sugahara & Ohgaki, J. Phys. Chem. A 117, 4338 (2013) | 10.1021/jp402777a |
| `tAmylOH` | 2-methyl-2-butanol (tert-amyl alcohol) | C5H12O | sH | 5^12 6^8 (large cage) | yes | full text | a = 12.198(42), c = 10.005(53) A (CH4; T not stated) | Cha, Shin & Lee, J. Phys. Chem. B 113, 10562 (2009) | 10.1021/jp9056412 |
| `MB3ol2` | 3-methyl-2-butanol | C5H12O | sH | 5^12 6^8 (large cage) | yes | full text | a = 12.208(21), c = 9.901(49) A (CH4; T not stated) | Cha, Shin & Lee, J. Phys. Chem. B 113, 10562 (2009) | 10.1021/jp9056412 |
| `tBuONO` | tert-butyl nitrite | C4H9NO2 | sH | 5^12 6^8 (large cage) | yes | full text | a = 12.145(20), c = 10.127(59) A (93 K, CH4) | Sung, Shin, Cha, Choi, Lee, Seo & Lee, J. Chem. Eng. Data 55, 5906 (2010) | 10.1021/je100966g |
| `DIPA` | diisopropylamine | C6H15N | sH | 5^12 6^8 (large cage) | yes | abstract |  | Seol, J. Chem. Eng. Data 66, 3335 (2021) | 10.1021/acs.jced.1c00388 |
| `DEA` | diethylamine | C4H11N | sH | 5^12 6^8 (large cage) | yes | abstract |  | Seol, J. Chem. Eng. Data 66, 3335 (2021) | 10.1021/acs.jced.1c00388 |
| `CHMeOH` | cyclohexanemethanol | C7H14O | sH | 5^12 6^8 (large cage) | yes | abstract |  | Park, Kim, Yoon & Cha, J. Phys. Chem. Lett. 17, 3226 (2026) | 10.1021/acs.jpclett.6c00105 |

### Notes on single entries

- `H2S`: Earlier catalogue marked this compiled although the 1954 paper already gives a measured lattice constant. In sII double hydrates H2S is the help gas (small cage). Modern neutron paper (Hoshikawa & Hachikubo) identified but not read.
- `N2O`: sI (sII small-cage guest with THF) — Catalogue cage "not stated" can be updated to SC + LC (Takeya 2022).
- `SO2`: No modern diffraction paper found (only equilibrium data, e.g. Mohammadi & Richon 2010, 10.1021/je9009893, and IR spectra).
- `Cl2`: Resolves the "SC disputed" note: small cages are partly occupied.
- `NF3`: sI (also small+large cages of sII with SF6) — Clear new qualifier; two independent diffraction papers.
- `C2H2`: New qualifier.
- `CH3F`: sI alone; sII small-cage guest with THF or 2-propanol; sH with TBME, MCH, pinacolone — Qualifies via NMR (simple sI) and PXRD (binary sII). A diffraction paper for the simple sI hydrate was not found; von Stackelberg lists it without X-ray data.
- `CH3Cl`: Stays sI even with H2S. Single 1954 paper; no modern confirmation searched beyond titles.
- `CH3Br`: sI (sII with H2S, a = 17.31 A) — Large cages only (from M.8H2O). Structure switches with help gas. Single 1954 paper; no modern confirmation searched beyond titles.
- `CH3SH`: Large cages only (from composition). Single 1954 paper; no modern confirmation searched beyond titles.
- `BrCl`: Single 1954 paper; no modern confirmation searched beyond titles.
- `COS`: sI (sII with H2S, a = 17.30 A) — sI pattern observed but no lattice constant given. Single 1954 paper; no modern confirmation searched beyond titles.
- `C2H6`: sI (sII in mixtures with CH4; sI kept to 2.1 GPa) — Lattice constant not in the abstracts read. Modelling: allow a small small-cage occupancy; ethane enters the sII large cage in CH4+C2H6 and natural-gas hydrates (structure depends on composition).
- `C2H4`: Replaces the Raman-only evidence (Sugahara 2000). Lattice constant is in the full text, not the abstract.
- `EO`: Well determined; three independent diffraction papers.
- `R152a`: Lattice constant only in the full text of Mok 2021.
- `R23`: CORRECTION to the catalogue: cage is not "LC only" - Kim 2016 finds CHF3 in small cages too. Lattice constant in full text.
- `VinylF`: From the 1997 survey of halogenated formers; simple hydrate, no help gas.
- `VDF`: From the 1997 survey of halogenated formers; simple hydrate, no help gas.
- `cDFE12`: From the 1997 survey of halogenated formers; simple hydrate, no help gas.
- `CO`: sI (kinetic) -> sII after weeks — No error found in the present evidence.
- `cC3H6`: sI and sII (temperature dependent) — sI is backed by PXRD (abstract). The sII form (listed by Sloan & Koh) rests on Hafemann & Miller 1969 and Majid, Garg & Davidson 1969 (10.1139/v69-776, dielectric/NMR, mentions the sI-sII-gas line) - neither read in full. CH4 + cyclopropane switches to sII in the CH4-rich region (Makino 2005, Raman).
- `TMO`: Structure depends on composition, not on a help gas. Lattice constants need the full text of Rondinone 2003 (tables at 9 temperatures).
- `H2`: sII (simple, high pressure); sII small cages with THF — CHECK: the catalogue says several molecules per cage; Lokshin 2004 refines ONE per small cage and 2-4 per large cage (Mao 2002 assumed 2 per small). Multiple occupancy of the large cage must be modelled.
- `Ar`: sII (to 0.46 GPa); sH 0.46-0.77 GPa; tetragonal above — Ambient-pressure sII: single occupancy; double occupancy of the large cage only at high pressure.
- `O2`: Model double occupancy of the large cage for high-pressure samples.
- `SF6`: Qualifies. A pressure-induced structural transition is reported by Raman (Sugahara 2006, not read). With CO2 or N2O, sI/sII coexistence or small-cage filling occurs (Sa 2017, 10.1016/j.energy.2017.03.039; Lee 2024, 10.1016/j.fluid.2024.114238).
- `NO`: New qualifier (single paper).
- `CH3I`: Simple hydrate is only tabulated, without a pattern.
- `C3H8`: Small cages empty in the simple hydrate; with CH4, CO, CO2, H2 the small cages are filled (sII mixed hydrates: Kumar 2008, Jeong 2021).
- `nC4H10`: sII (needs help gas)
- `neoC5H12`: No further diffraction paper found in this search; evidence remains the single 129Xe NMR paper.
- `iC4H8`: No further diffraction paper found in this search; evidence remains the single 129Xe NMR paper.
- `c2C4H8`: No further diffraction paper found in this search; evidence remains the single 129Xe NMR paper.
- `Allene`: No further diffraction paper found in this search; evidence remains the single 129Xe NMR paper.
- `R125`: With CO2, sI (CO2) and sII (HFC-125a) phases coexist (Burla 2026, Raman).
- `R143a`: Nothing newer found.
- `R141b`: Nothing newer by diffraction found.
- `R134a`: sII (sI above about 65 MPa) — Qualifies. Not in Brouwer 1997 or Sloan & Koh. High-pressure sI form is Raman/thermodynamic evidence only.
- `C2H5Cl`: Simple hydrate; with H2S 17.26 A. Single 1954 paper; no modern confirmation searched beyond titles.
- `R21`: From the 1997 survey of halogenated formers; simple hydrate, no help gas.
- `R143`: From the 1997 survey of halogenated formers; simple hydrate, no help gas.
- `R124`: From the 1997 survey of halogenated formers; simple hydrate, no help gas.
- `iC3H7F`: From the 1997 survey of halogenated formers; simple hydrate, no help gas.
- `R245cb`: From the 1997 survey of halogenated formers; simple hydrate, no help gas.
- `tBuF`: From the 1997 survey of halogenated formers; simple hydrate, no help gas.
- `R1234zeE`: New qualifier (binary only).
- `R245fa`: New qualifier (binary only).
- `PO`: Seol 2023 (full text) also cites PO as a simple sII former.
- `Acetone`: sII (ambient pressure); other clathrate structures above about 0.8 GPa — Simple hydrate melts incongruently near -20 C. High-pressure phases are not sII.
- `DHF`: Read in the preprint; the journal version should be checked for changed numbers.
- `THP`: sII (CO2 double hydrate lowers symmetry below about 140 K) — Both lattice values are second-hand quotations.
- `CP`: Ripmeester & Ratcliffe 1990 place it among single sII formers (cited there, not measured).
- `CH`: No simple hydrate.
- `Bz`: Udachin 2002 is the stronger modern source; its cell constant needs the full text.
- `Norbornane`: Single source; no diffraction paper turned up in the searches run (not searched exhaustively).
- `MeCN`: Single source; no diffraction paper turned up in the searches run (not searched exhaustively).
- `MeFormate`: Single source; no diffraction paper turned up in the searches run (not searched exhaustively).
- `CH2Cl2`: Sloan & Koh quote 17.33 A.
- `CCl4`: Every structure determination found is of a double hydrate. A simple CCl4 hydrate is asserted (Ripmeester & Ratcliffe 1990 call it the largest single-hydrate former; Dyadin 1990) but no diffraction of it was found. Keep help_gas = true.
- `Dioxane14`: Simple hydrate melts peritectically below the ice point (Yoon 2008 cite 259.7 K).
- `Pyrrolidine`: No simple sII hydrate.
- `CHone`: No simple hydrate. Structure of the product depends on conditions (sII vs plain sI CO2 hydrate).
- `DHF23`: Table 4 caption in the preprint is mislabelled.
- `cEB23`: SMILES is the meso (cis) form.
- `ClCP`: Halogen size switches sII (Cl) to sH (Br).
- `iPrOH`: sII (tetragonal below about 110 K)
- `C2H5Br`: Simple hydrate is only tabulated, without a pattern.
- `nC3H7Br`: The anti conformer built here is too long for the large cage of sII in the placement test (closest approach 1.78 A to a host oxygen); the conformer in the cage is not reported in the paper read.
- `cC4F8`: New qualifier; a gas that is an sH large-cage guest.
- `DMEB33`: sH, listed here because it came from the same paper.
- `BrCP`: sH; outside the sII class.
- `MeTHF2`: No report of sII for this guest was found; the sII former is the 3-methyl isomer.
- `MeDioxane4`: Racemate; water-soluble. One paper; sample possibly mixed with sI.
- `iC5H12`: Conformer: gauche in the cage (Shin 2007; Lee 2011; Tezuka 2013 MD). Found in natural sH (Lu 2007). The three CH4 lattice sets are at different temperatures and differ by more than thermal expansion in a (12.135-12.19 A); the Takeya 2006 a has a large esd.
- `DMB23`: Present evidence line 'sH line with CH4 (Mehta & Sloan 1994)' is not structure evidence. Mehta & Sloan, J. Chem. Eng. Data 39, 887 (1994), doi 10.1021/je00016a056, is phase equilibria only (structure assumed) and does not count as structure evidence. Lee 2011 and Tezuka 2013 disagree by 0.06-0.08 A at nearly the same temperature (different laboratories and occupancies).
- `TMB223`: No lattice constant found in any paper read. With CH4 only phase equilibria (Mehta & Sloan 1994; Thomas & Behar 1994).
- `DMP22`: Structure changes with conditions: with CH4 the sH phase is stable only below 278.5 K, above it sI CH4 hydrate forms (Kozaki 2008). This is the reference single-crystal sH structure.
- `DMP33`: Only the 129Xe NMR paper; no diffraction paper found. Mehta & Sloan, J. Chem. Eng. Data 39, 887 (1994), doi 10.1021/je00016a056, is phase equilibria only (structure assumed) and does not count as structure evidence.
- `HME`: Only the 129Xe NMR paper; no diffraction paper found.
- `MCP`: Coexistence of sII and sH with natural-gas mixtures (Lee 2021). Found in natural sH (Lu 2007). CO2 swapping of sH CH4 + MCP followed by PXRD/NMR (Mok et al., ACS Sustain. Chem. Eng. 2024, doi 10.1021/acssuschemeng.4c01124, abstract only).
- `MCH`: Chair conformer (Udachin 2002 via Sloan & Koh; Takeya 2010). Help-gas dependence: Shimada et al., Fluid Phase Equilib. 205, 17 (2003), doi 10.1016/s0378-3812(02)00186-3, report an sH-to-sI transition in the MCH + Xe system (title only read). sH also with CH3F by NMR (Trueba et al., J. Chem. Phys. 140, 214703 (2014)).
- `DMCH11`: Backed now by Strobel 2008 (XRD with H2), but that paper prints no cell for this guest; no lattice constant found anywhere. Not in Ripmeester & Ratcliffe 1990 Table I.
- `cDMCH12`: Isomer selectivity: trans-1,2- gives no hydrate with Xe (R&R 1990; Sugahara 2005); a later Osaka note reports trans-1,2- entering only together with cis-1,2- and CH4 (Nakamura et al., Chem. Eng. Sci. 59, 163 (2003), doi 10.1016/j.ces.2003.10.002, title only). No lattice constant found.
- `cC7H14`: Was 'compiled'; now backed by a PXRD paper read in full. Not in Ripmeester & Ratcliffe 1990 Table I (only cycloheptene is). CO2 + cycloheptane phase equilibria exist (Mohammadi & Richon, Chem. Eng. Sci. 2010, doi 10.1016/j.ces.2010.02.027; title only, structure not checked).
- `cC7H12`: Only the 129Xe NMR paper; no diffraction paper found. Mehta & Sloan, J. Chem. Eng. Data 39, 887 (1994), doi 10.1021/je00016a056, is phase equilibria only (structure assumed) and does not count as structure evidence.
- `cC8H16`: Qualifies on the 129Xe NMR paper. A single-crystal structure by Udachin et al. is cited by Yang 2009 but could not be identified. Gaikwad et al., ACS Eng. Au 3, 173 (2023), doi 10.1021/acsengineeringau.2c00050, give Raman and phase equilibria only (CH4). Makino et al., Fluid Phase Equilib. 218, 235 (2004), doi 10.1016/j.fluid.2004.01.003: phase equilibria (title only).
- `cC8H14`: Only the 129Xe NMR paper; no diffraction paper found. Mehta & Sloan, J. Chem. Eng. Data 39, 887 (1994), doi 10.1021/je00016a056, is phase equilibria only (structure assumed) and does not count as structure evidence.
- `Adamantane`: Solid guest. First sH phase-equilibrium data were with CH4 + adamantane (Lederhos et al., AIChE J. (1992), doi 10.1002/aic.690380708).
- `Adamantanone`: Only the 129Xe NMR paper; no diffraction paper found.
- `TMS`: No lattice constant found.
- `TBME`: Ether oxygen hydrogen-bonds to the cage (Susilo 2009). The c axis with H2 (9.894 A at 90 K) is much shorter than with CH4.
- `Pinacolone`: Present evidence (Takeya 2006 only) is correct but thin; single-crystal and CO2 papers added. Ripmeester & Ratcliffe 1990 mention it only in a garbled footnote ('tert-butyl ketone'). One of the few guests reported to form sH with CO2 as help gas (Tezuka 2013).
- `PinacolylOH`: Racemate. Only one structure paper; phase equilibria in Ohmura et al., J. Chem. Eng. Data (2003), doi 10.1021/je034086y.
- `MeTHP3`: Racemate.
- `MCHone2`: Racemate. Phase equilibria for 2-, 3- and 4-methylcyclohexanone with CH4: Ohmura et al., J. Chem. Thermodyn. 35, 2045 (2003), doi 10.1016/j.jct.2003.08.010 (title and keywords only; 3-methylcyclohexanone has no structure paper that was found).
- `MCHone4`: Only one structure paper.
- `BrCH`: With Xe the sH phase is stable only below about 277 K (Jin 2014). Original cell of Jin 2013 not read (requested); the 83 K value is from the same group's 2019 paper.
- `HMI`: Water-miscible sH former. Qualifies.
- `BCO2ene`: Qualifies on the 129Xe NMR paper alone; no diffraction paper and no lattice constant found. Its 129Xe spectrum is the one shown in Fig. 1 of the paper (reproduced in Yang et al., PNAS 2009, Fig. 3A).
- `DMB23ene1`: Qualifies on the 129Xe NMR paper alone; no diffraction paper and no lattice constant found. Mehta & Sloan, J. Chem. Eng. Data 39, 887 (1994), doi 10.1021/je00016a056, is phase equilibria only (structure assumed) and does not count as structure evidence.
- `DMB23ene2`: Qualifies on the 129Xe NMR paper alone; no diffraction paper and no lattice constant found.
- `DMB33ene1`: Qualifies on the 129Xe NMR paper alone; no diffraction paper and no lattice constant found. Mehta & Sloan, J. Chem. Eng. Data 39, 887 (1994), doi 10.1021/je00016a056, is phase equilibria only (structure assumed) and does not count as structure evidence.
- `DMB33yne1`: Qualifies on the 129Xe NMR paper alone; no diffraction paper and no lattice constant found.
- `C2Cl6`: Solid guest. Two NRC papers; no lattice constant found.
- `MePip1`: Water-miscible. Help-gas conflict: sH with CH4, N2, Kr (Ohfuka et al., J. Chem. Thermodyn. 117, 21 (2017), doi 10.1016/j.jct.2017.07.038, title only) and HFC-32, but sI with CO2 (Yamamoto 2024).
- `MePip2`: Statement read in the full text, but the pattern and cell are in the SI, which was not read (requested). 2-methylpiperidine also used as an sH former in Seol 2025 (J. Phys. Chem. Lett.).
- `MePip3`: Statement read in the full text, but the pattern and cell are in the SI, which was not read (requested). 2-methylpiperidine also used as an sH former in Seol 2025 (J. Phys. Chem. Lett.).
- `MePip4`: Statement read in the full text, but the pattern and cell are in the SI, which was not read (requested). 2-methylpiperidine also used as an sH former in Seol 2025 (J. Phys. Chem. Lett.).
- `MP2`: New acyclic former: not in Ripmeester & Ratcliffe 1990 and absent from Sloan & Koh Table 2.7. One paper only.
- `MP3`: Two independent laboratories (NRC; Kitami/AIST).
- `cC7one`: One paper.
- `Oxepane`: One paper.
- `ClCH`: One paper.
- `ICH`: One paper.
- `HFCP`: One paper.
- `tAmylOH`: Measurement temperature of the cell not given in the text read. One paper.
- `MB3ol2`: Racemate. Isomer effect among the amyl alcohols: 3-methyl-2-butanol and 2-methyl-2-butanol give sH, 3-methyl-1-butanol and 2,2-dimethyl-1-propanol give sII (a = 17.346(8) A) with CH4. The abstract and the fetched summary disagree on which of the two sH alcohols shows the free-OH band; check the paper.
- `tBuONO`: Sample contained an sII impurity phase from tert-butyl alcohol. One paper.
- `DIPA`: Lattice constants not in the abstract. Negative results in the same paper: 2,4-dimethylpentane (agrees with R&R 1990) and di-isopropyl ether do not enter.
- `DEA`: Surprisingly small guest for the sH large cage; diethyl ether does not enter. Read the full text before listing.
- `CHMeOH`: Lattice constants not in the abstract.

## Not listed (50)

| molecule | formula | reported | why it is not listed | papers (DOI) |
|---|---|---|---|---|
| tetrafluoromethane (R14) | CF4 | sI (Raman/NMR literature); no diffraction paper found | no paper found that determines the structure by experiment | 10.1021/jp7114274, 10.1080/00268948608080205 |
| propylene (propene) | C3H6 | sII (textbook only) | no paper found that determines the structure by experiment |  |
| difluoromethane (R32, HFC-32) | CH2F2 | sI (Raman only); sH small-cage help gas with N-methylpiperidine (PXRD) | no paper found that determines the structure by experiment | 10.1021/je9009859, 10.1021/acs.jpcc.9b11910 |
| dichlorodifluoromethane (R12) | CCl2F2 | sII (textbook/composition only) | no paper found that determines the structure by experiment | 10.1021/j100245a023, 10.1080/00268948608080205 |
| 1-chloro-1,1-difluoroethane (R142b) | C2H3ClF2 | sII (textbook); PXRD paper exists | a paper is identified but neither its text nor a clear abstract was read | 10.1016/j.jiec.2022.03.051 |
| trichlorofluoromethane (R11) | CCl3F | sII (textbook); XRD paper exists | a paper is identified but neither its text nor a clear abstract was read | 10.1016/j.fluid.2006.10.006 |
| 2,3,3,3-tetrafluoropropene (HFO-1234yf) | C3H2F4 | sII with CH4 or CO2; no simple hydrate | a paper is identified but neither its text nor a clear abstract was read | 10.1021/je400481r, 10.1016/j.est.2025.116162 |
| neon | Ne | other: sII (high-pressure synthesis) and ice-II-structured hydrate at 480 MPa | forms a hydrate only at high pressure | 10.1073/pnas.1410690111, 10.3390/cryst12010009, 10.1038/nature14014 |
| dimethyl ether | C2H6O | conflict: sII (1954 powder, a = 17.44 A) versus two hydrates incl. a tetragonal one (1977-78) and a later single-crystal structure | conflicting reports: Do not add until Miller 1977 and Udachin 2001 are read: the stable DME hydrate may not be sII. | 10.1002/bbpc.19540580105, 10.1021/j100538a004, 10.3189/s0022143000033281, 10.1002/1521-3773(20010401)40:7<1303::aid-anie1303>3.0.co;2-9, 10.1021/j100538a005 |
| bromine | Br2 | conflict: sI in the 1954 powder work versus tetragonal sIII by single crystal (2013) | conflicting reports: Liquid at room temperature (other class) but recorded here because it shares the halogen paper. Not representable as sI/sII/sH. | 10.1002/bbpc.19540580105, 10.1021/jp402399r |
| ozone | O3 | not established in the abstract read (mixed O3 + O2 hydrate with CCl4 or Xe) | a paper is identified but neither its text nor a clear abstract was read | 10.1021/jp105031n |
| 1,3-dioxolane | C3H6O2 | sII | weak: the one diffraction statement was read from a machine-made extract, and the 1967 paper infers sII from dielectric data | 10.1021/acs.energyfuels.5c03862, 10.1021/acs.jpclett.4c03106, 10.1021/j100880a503, 10.1080/00268948608080205, 10.1139/v67-147, 10.1016/j.cej.2021.131771 |
| cyclobutanone | C4H6O | sII (textbook) | a paper is identified but neither its text nor a clear abstract was read | 10.1021/j100880a503, 10.1139/v71-202 |
| cyclopentene | C5H8 | sII (textbook; assumed in phase-equilibrium papers) | no paper found that determines the structure by experiment | 10.1021/je060233r, 10.1021/je700624q |
| 1,3-dioxane | C4H8O2 | sII (assumed) | no paper found that determines the structure by experiment | 10.1021/acs.jced.9b00862 |
| tetrahydrothiophene | C4H8S | sII (stated, method unclear) | a paper is identified but neither its text nor a clear abstract was read | 10.1016/j.ces.2009.06.018 |
| fluorocyclopentane | C5H9F | sII (assumed) | no paper found that determines the structure by experiment | 10.1021/je500349v, 10.1021/je700624q |
| 3-methyltetrahydrofuran | C5H10O | sII | the structure was read only from a machine-made extract of the paper | 10.1021/jp106466s |
| 4-methyl-1,3-dioxolane | C4H8O2 | sII | the structure was read only from a machine-made extract of the paper | 10.1021/jp106466s |
| gamma-butyrolactone | C4H6O2 | sII | the structure was read only from a machine-made extract of the paper | 10.1021/jp106466s |
| cyclopentanone | C5H8O | not read | a paper is identified but neither its text nor a clear abstract was read | 10.1016/j.ijhydene.2025.03.307 |
| thiophene | C4H4S | sII | the structure was read only from a machine-made extract of the paper | 10.1039/c4ra03680h |
| tert-butylamine | C4H11N | other: cubic I-43d "sVI" as simple hydrate; sII with a help gas | its simple hydrate is not sI, sII or sH | 10.1063/1.1712071, 10.1021/jp906492j, 10.1002/chem.200902351 |
| acetaldehyde | C2H4O | sII | the structure was read only from a machine-made extract of the paper | 10.1007/s11814-016-0028-3, 10.1139/v76-439 |
| propionaldehyde | C3H6O | sII | the structure was read only from a machine-made extract of the paper | 10.1007/s11814-016-0028-3, 10.1139/v76-439 |
| isobutyraldehyde | C4H8O | sII | the structure was read only from a machine-made extract of the paper | 10.1007/s11814-016-0028-3 |
| cyclohexanol | C6H12O | sII | conflicting reports: Same behaviour as cyclohexylamine. The co-former 4-methyltetrahydropyran is treated by the author as an sH former, but no paper on 4-methyltetrahydropyran alone was found in this survey. | 10.1021/acs.jpcc.1c09140, 10.1021/acs.jpclett.4c03692 |
| 1,2-epoxycyclopentane (cyclopentene oxide) | C5H8O | not read (sII per citing papers) | a paper is identified but neither its text nor a clear abstract was read | 10.1007/s11814-025-00379-3, 10.1016/j.cej.2021.130647 |
| epoxyisobutane (2,2-dimethyloxirane) | C4H8O | not read | a paper is identified but neither its text nor a clear abstract was read | 10.1002/er.7378 |
| cyclobutanemethanol | C5H10O | not read | a paper is identified but neither its text nor a clear abstract was read | 10.1016/j.cej.2020.127835 |
| 1,1-dichloroethane | C2H4Cl2 | sII (tabulated only) | no paper found that determines the structure by experiment | 10.1002/bbpc.19540580105 |
| 1,1,1-trichloroethane | C2H3Cl3 | sII | the structure was read only from a machine-made extract of the paper | 10.1021/jp025685z |
| 2,5-dimethyltetrahydrofuran | C6H12O | unknown | no paper found that determines the structure by experiment |  |
| morpholine | C4H9NO | unknown | no paper found that determines the structure by experiment |  |
| ethylcyclopentane | C7H14 | sH (reported from phase equilibria only) | no paper found that determines the structure by experiment |  |
| ethylcyclohexane | C8H16 | sH (reported from phase equilibria only) | no paper found that determines the structure by experiment |  |
| 3-methyl-1-butanol (isoamyl alcohol) | C5H12O | sH with Xe; sII with CH4; no double hydrate with CO2 | conflicting reports: CONFLICT. (1) Xe: sH by 129Xe NMR (R&R 1990). (2) CH4: sII by PXRD + NMR (Cha 2009, read in full), and Cha says Ohmura 2004 found sII too; Shin 2009 says Ohmura 2004 found sH - one of the two citations is wrong, and the Ohmura paper must be read to decide.… | 10.1021/j100388a006, 10.1021/jp9056412, 10.1016/j.fluid.2004.05.003, 10.1016/j.ces.2009.08.019 |
| n-pentane (co-guest only) | C5H12 | sH (only as a co-guest with 2,2-dimethylbutane) | only a co-guest in sH with neohexane | 10.1002/anie.200504366, 10.1021/jp1118184, 10.1038/nature05463 |
| n-hexane (co-guest only) | C6H14 | sH (only as a co-guest with 2,2-dimethylbutane) | only a co-guest in sH with neohexane | 10.1002/anie.200504366, 10.1021/jp1118184, 10.1038/nature05463 |
| iodocyclopentane | C5H9I | sH | a paper is identified but neither its text nor a clear abstract was read | 10.1021/acs.jced.3c00252 |
| chlorocycloheptane | C7H13Cl | sH | a paper is identified but neither its text nor a clear abstract was read | 10.1021/acs.jced.3c00252 |
| bromocycloheptane | C7H13Br | sH | a paper is identified but neither its text nor a clear abstract was read | 10.1021/acs.jced.3c00252 |
| trans-1,4-dichlorocyclohexane | C6H10Cl2 | sH | a paper is identified but neither its text nor a clear abstract was read | 10.1021/acs.jced.3c00252 |
| 1,2-epoxycyclooctane (cyclooctene oxide) | C8H14O | sH | a paper is identified but neither its text nor a clear abstract was read | 10.1007/s11814-025-00380-w |
| 1,2,5,6-diepoxycyclooctane | C8H12O2 | sH | a paper is identified but neither its text nor a clear abstract was read | 10.1007/s11814-025-00380-w |
| 4-methylmorpholine | C5H11NO | sH (from the title only) | a paper is identified but neither its text nor a clear abstract was read | 10.1016/j.ces.2015.08.027 |
| cyclohexylamine | C6H13N | sII alone with CH4; sH only together with an sH former | conflicting reports: Structure depends on the co-guest ('chameleon'): sII on its own, sH only when mixed with an sH former. Not an independent sH guest; the evidence that it sits in the sH large cage is indirect (mixed samples). | 10.1021/acs.jpclett.4c03692 |
| thiane (tetrahydrothiopyran) | C5H10S | sII and sH (both with CH4) | conflicting reports: One guest, two structures, depending on conditions and on the help gas. Abstract only; diffraction evidence not confirmed. Do not list until read. | 10.1002/sstr.202500470 |
| cis-1,4-dimethylcyclohexane | C8H16 | sH with CH4; none with Xe | conflicting reports: Help-gas conflict: sH with CH4 but not with Xe. No diffraction or NMR evidence seen; the abstract does not name a structural method, so it does not qualify yet. A JSME proceedings abstract by the same group (doi 10.1299/jsmemecjo.2003.3.0_365) states that of… | 10.1021/je034108g, 10.1016/j.ces.2004.11.011 |
| hydrogen selenide | H2Se | sI | meets the rule (X-ray powder diffraction, sI; von Stackelberg & Mueller 1954, read in full), but the molecule builder of the engine has no selenium in its element table, so the molecule cannot be opened there; add the element first | 10.1002/bbpc.19540580105 |

## Full texts requested

Papers whose full text could not be read. First those that would decide a molecule that is not listed, then those
that would confirm a molecule listed on its abstract, then those that would only add numbers.

### Would decide a molecule that is not listed (48)

| DOI | paper | molecules it would settle or confirm |
|---|---|---|
| 10.1021/j100880a503 | Sargent & Calvert, J. Phys. Chem. 70, 2689 (1966) | TMO, PO, DHF, 1,3-dioxolane, cyclobutanone |
| 10.1080/00268948608080205 | Davidson, Handa, Ratcliffe, Ripmeester, Tse et al., Mol. Cryst. Liq. Cryst. (1986) "Crystallographic studies of clathrate hydrates. Part I" | THF, tetrafluoromethane, dichlorodifluoromethane, 1,3-dioxolane |
| 10.1021/acs.jced.3c00252 | Jin, Oshima & Nagao, J. Chem. Eng. Data 68, 1826 (2023) | iodocyclopentane, chlorocycloheptane, bromocycloheptane, trans-1,4-dichlorocyclohexane |
| 10.1021/jp025685z | Seo & Lee, J. Phys. Chem. B (2002) | CH2Cl2, CCl4, 1,1,1-trichloroethane |
| 10.1007/s11814-016-0028-3 | Kang, Ahn, Koh & Lee, Korean J. Chem. Eng. (2016) | acetaldehyde, propionaldehyde, isobutyraldehyde |
| 10.1016/j.jiec.2022.03.051 | Lee, Moon, Cho, Jung & Kang, J. Ind. Eng. Chem. (2022) | R22, 1-chloro-1,1-difluoroethane |
| 10.1002/er.7378 | Seol, Int. J. Energy Res. (2021) | PO, epoxyisobutane |
| 10.1016/j.ces.2009.06.018 | Tsuda, Ogata, Hashimoto, Sugahara, Moritoki & Ohgaki, Chem. Eng. Sci. (2009) | Furan, tetrahydrothiophene |
| 10.1002/chem.200902351 | Alavi, Udachin & Ripmeester, Chem. Eur. J. 16, 1017 (2010) | Pinacolone, tert-butylamine |
| 10.1021/acs.jpcc.9b11910 | Kondo, Alavi, Murayama, Ruiz, Takeya et al., J. Phys. Chem. C (2020) | MePip1, difluoromethane |
| 10.1021/je700624q | Takeya, Yasuda & Ohmura, J. Chem. Eng. Data (2007) | cyclopentene, fluorocyclopentane |
| 10.1139/v76-439 | Davidson, Gough & Ripmeester, Can. J. Chem. (1976) | acetaldehyde, propionaldehyde |
| 10.1002/anie.200504366 | Lee, Lu, Moudrakovski, Ratcliffe & Ripmeester, Angew. Chem. Int. Ed. 45, 2456 (2006) | n-pentane, n-hexane |
| 10.1007/s11814-025-00380-w | Seol, Korean J. Chem. Eng. 42, 2879 (2025) | 1,2-epoxycyclooctane, 1,2,5,6-diepoxycyclooctane |
| 10.1021/jp7114274 | Uchida, Ohmura & Hori, J. Phys. Chem. C 112, 4719 (2008) | tetrafluoromethane |
| 10.1021/je9009859 | Hashimoto, Miyauchi, Inoue & Ohgaki, J. Chem. Eng. Data 55, 2764 (2010) | difluoromethane |
| 10.1021/j100245a023 | Cady, J. Phys. Chem. (1983) | dichlorodifluoromethane |
| 10.1016/j.fluid.2006.10.006 | Fouconnier, Komunjer, Ollivon, Lesieur, Keller et al., Fluid Phase Equilib. 250, 76 (2006) | trichlorofluoromethane |
| 10.1021/je400481r | Katsuta, Hashimoto, Kido, Sugahara & Ohgaki, J. Chem. Eng. Data (2013) | 2,3,3,3-tetrafluoropropene |
| 10.1016/j.est.2025.116162 | Jang, Lim, Mok, Kim & Seo, J. Energy Storage (2025) | 2,3,3,3-tetrafluoropropene |
| 10.1073/pnas.1410690111 | Yu et al., PNAS (2014) | neon |
| 10.3390/cryst12010009 | Brant Carvalho et al., Crystals (2021/2022) | neon |
| 10.1038/nature14014 | Falenty, Hansen & Kuhs, Nature (2014) | neon |
| 10.1021/j100538a004 | Miller, Gough & Davidson, J. Phys. Chem. (1977) | dimethyl ether |
| 10.3189/s0022143000033281 | Davidson & Ripmeester, J. Glaciol. (1978) | dimethyl ether |
| 10.1002/1521-3773(20010401)40:7<1303::aid-anie1303>3.0.co;2-9 | Udachin, Ratcliffe & Ripmeester, Angew. Chem. Int. Ed. 40, 1303 (2001) | dimethyl ether |
| 10.1021/j100538a005 | Gough, Garg, Ripmeester & Davidson, J. Phys. Chem. (1977) | dimethyl ether |
| 10.1021/jp402399r | Udachin et al., J. Phys. Chem. C (2013) | bromine |
| 10.1021/jp105031n | Muromachi, Ohmura, Takeya & Mori, J. Phys. Chem. B (2010) | ozone |
| 10.1021/acs.energyfuels.5c03862 | Hondo, Xu, Vishwakarma, Zhang & Linga, Energy Fuels (2025) | 1,3-dioxolane |
| 10.1021/acs.jpclett.4c03106 | Malla, Yang & Pradeep, J. Phys. Chem. Lett. (2024) | 1,3-dioxolane |
| 10.1016/j.cej.2021.131771 | Zhang, Bhattacharjee, Zheng & Linga, Chem. Eng. J. (2021) | 1,3-dioxolane |
| 10.1139/v71-202 | Morris & Davidson, Can. J. Chem. (1971) | cyclobutanone |
| 10.1021/je060233r | Takeya & Ohmura, J. Chem. Eng. Data (2006) | cyclopentene |
| 10.1021/acs.jced.9b00862 | Li, Chen & Tang, J. Chem. Eng. Data 65, 177 (2020) | 1,3-dioxane |
| 10.1016/j.ijhydene.2025.03.307 | Kamiya, Kasai, Takeya & Ohmura, Int. J. Hydrogen Energy (2025) | cyclopentanone |
| 10.1039/c4ra03680h | Cha, Baek, Lee & Lee, RSC Adv. (2014) | thiophene |
| 10.1063/1.1712071 | McMullan, Jordan & Jeffrey, J. Chem. Phys. (1967) [Polyhedral clathrate hydrates XII] | tert-butylamine |
| 10.1021/jp906492j | Prasad, Sugahara, Sloan, Sum & Koh, J. Phys. Chem. A (2009) | tert-butylamine |
| 10.1021/acs.jpcc.1c09140 | Jin, Kida & Nagao, J. Phys. Chem. C (2022) | cyclohexanol |
| 10.1007/s11814-025-00379-3 | Park, Cha & Park, Korean J. Chem. Eng. (2025) | 1,2-epoxycyclopentane |
| 10.1016/j.cej.2021.130647 | Moon, Lee, Ahn & Park, Chem. Eng. J. (2021) | 1,2-epoxycyclopentane |
| 10.1016/j.cej.2020.127835 | Park, Kim & Cha, Chem. Eng. J. (2020) | cyclobutanemethanol |
| 10.1016/j.fluid.2004.05.003 | Ohmura, Takeya, Uchida, Ikeda, Ebinuma & Narita, Fluid Phase Equilib. 221, 151 (2004) | 3-methyl-1-butanol |
| 10.1016/j.ces.2015.08.027 | Park, Kang, Lim, Lee, Seo & Lee, Chem. Eng. Sci. 138, 347 (2015) | 4-methylmorpholine |
| 10.1002/sstr.202500470 | Jin, Fujihisa, Kida, Takeya & Nagao, Small Struct. 6, e202500470 (2025) | thiane |
| 10.1021/je034108g | Nakamura, Sugahara & Ohgaki, J. Chem. Eng. Data 49, 99 (2004) | cis-1,4-dimethylcyclohexane |
| 10.1016/j.ces.2004.11.011 | Sugahara, Hara, Hashimoto & Ohgaki, Chem. Eng. Sci. 60, 1783 (2005) | cis-1,4-dimethylcyclohexane |

### Would confirm a molecule listed on the abstract (63)

| DOI | paper | molecules it would settle or confirm |
|---|---|---|
| 10.1021/acs.jpcc.8b05314 | Takeya, Alavi, Hashimoto, Yasuda, Yamauchi & Ohmura, J. Phys. Chem. C 122, 18134 (2018) | THF, Furan, THP, CP |
| 10.1016/s1472-7862(03)00049-2 | Udachin, Ratcliffe & Ripmeester, J. Supramol. Chem. (2002) | C2H6, THP, CHCl3, MCH |
| 10.1139/v75-009 | Bertie, Bates & Hendricksen, Can. J. Chem. (1975) | EO, cC3H6 |
| 10.1021/jp071342v | Udachin, Ratcliffe & Ripmeester, J. Phys. Chem. B 111, 11366 (2007) | EO, TMO |
| 10.1016/j.jct.2011.08.018 | Shin, Park, Ro, Koh, Seol & Lee, J. Chem. Thermodyn. (2011/2012) | Pyrrolidine, Piperidine |
| 10.1021/jp4076564 | Cha, Lee & Lee, J. Phys. Chem. C (2013) | Pyrrole, Pyridine |
| 10.1021/acs.jced.1c00388 | Seol, J. Chem. Eng. Data 66, 3335 (2021) | DIPA, DEA |
| 10.1039/d1cp02327f | Mok, Lim, Choi, Yun, Lee, Ko et al., Phys. Chem. Chem. Phys. 23, 15693 (2021) | R22 |
| 10.1016/j.energy.2024.132474 | Lim, Mok & Seo, Energy (2024) | R22 |
| 10.1021/jp901685t | Yasuda, Takeya, Sakashita, Yamawaki & Ohmura, J. Phys. Chem. C (2009) | EtOH |
| 10.1021/jp101440y | Facq, Danede & Chazallon, J. Phys. Chem. A (2010) | EtOH |
| 10.1039/c002187c | Makiya, Murakami, Takeya, Sum, Alavi & Ohmura, Phys. Chem. Chem. Phys. (2010) | EtOH |
| 10.1063/1.435619 | Boutron & Kaufmann, J. Chem. Phys. (1978) | EtOH |
| 10.1007/s10973-025-15062-2 | Satoh, Kamiya, Takeya & Ohmura, J. Therm. Anal. Calorim. (2025) | EtOH |
| 10.1139/v84-204 | Davidson, Garg, Ratcliffe, Tse & Gough, Can. J. Chem. (1984) | NF3 |
| 10.1016/j.fluid.2018.04.013 | Kim, Choi & Seo, Fluid Phase Equilib. 471, 55 (2018) | NF3 |
| 10.1021/acs.jpca.9b04426 | Vu, Hodyss, Cable & Choukroun, J. Phys. Chem. A (2019) | C2H2 |
| 10.1063/1.3036006 | Hirai et al., J. Chem. Phys. (2008) | C2H6 |
| 10.1016/j.cplett.2022.139679 | Hoshikawa, Chem. Phys. Lett. 800, 139679 (2022) | C2H6 |
| 10.1016/s0009-2509(99)00389-9 | Subramanian, Kini, Dec & Sloan, Chem. Eng. Sci. 55, 1981 (2000) | C2H6 |
| 10.1002/anie.200701821 | Udachin, Lu, Enright, Ratcliffe, Ripmeester et al., Angew. Chem. Int. Ed. 46, 8220 (2007) | C2H6 |
| 10.1021/acs.jpcc.1c09464 | Takeya & Hachikubo, J. Phys. Chem. C 125, 28150 (2021) | C2H4 |
| 10.1063/1.433682 | Hollander & Jeffrey, J. Chem. Phys. (1977) | EO |
| 10.1063/1.1703228 | McMullan & Jeffrey, J. Chem. Phys. (1965) | EO |
| 10.1016/j.watres.2021.116882 | Mok, Choi & Seo, Water Res. 193, 116882 (2021) | R152a |
| 10.1021/je200543d | Sugahara, Endo, Miyauchi et al., J. Chem. Eng. Data 56, 4592 (2011) | R152a |
| 10.1016/j.cej.2024.157205 | Mun, Kim, Mok et al., Chem. Eng. J. 500, 157205 (2024) | R152a |
| 10.1016/j.cej.2016.07.067 | Kim, Shin, Ko, Kim, Han et al., Chem. Eng. J. 306, 298 (2016) | R23 |
| 10.1021/acssuschemeng.7b00821 | Kim, Ko & Seo, ACS Sustainable Chem. Eng. 5, 5485 (2017) | R23 |
| 10.1007/s11814-023-1385-3 | Ko et al., Korean J. Chem. Eng. (2023) | R23 |
| 10.1021/j100725a037 | Hafemann & Miller, J. Phys. Chem. (1969) | cC3H6 |
| 10.1021/jp027127q | Rondinone, Chakoumakos, Rawn & Ishii, J. Phys. Chem. B 107, 6046 (2003) | TMO |
| 10.1002/anie.199406911 | Hallbrucker, Angew. Chem. Int. Ed. Engl. (1994) | NO |
| 10.1139/p03-022 | Rawn, Rondinone, Chakoumakos et al., Can. J. Phys. 81, 431 (2003) | C3H8 |
| 10.7566/jpscp.8.032001 | Hoshikawa, Yoshida, Matsukawa & Ishigaki, JPS Conf. Proc. 8, 032001 (2015) | C3H8 |
| 10.1039/c9nj02605c | Nemoto, Ikeda, Mori, Alavi, Takeya et al., New J. Chem. (2019) | R1234zeE |
| 10.1021/acs.jpcc.0c05565 | Kodera, Matsueda, Belosludov et al., J. Phys. Chem. C (2020) | R245fa |
| 10.1021/jp904479r | Jones & Nevers, J. Phys. Chem. C (2010) | PO |
| 10.1021/jp0155260 | Storhaug, Liebig & Bowers, J. Phys. Chem. B (2002) | Acetone |
| 10.1021/jp105379x | Sugahara, Haag, Warntjes, Prasad, Sloan, Koh & Sum, J. Phys. Chem. C (2010) | Acetone |
| 10.1021/acs.jpclett.1c03911 | Pakhomova et al., J. Phys. Chem. Lett. (2022) | Acetone |
| 10.1016/0921-4526(95)00171-5 | Yamamuro, Matsuo, Suga, David, Ibberson & Leadbetter, Physica B (1995) | Acetone |
| 10.1021/j100821a501 | Quist & Frank, J. Phys. Chem. (1961) | Acetone |
| 10.1007/s10847-006-9159-1 | Manakov, Ogienko, Komarov, Ancharov & Sheromov, J. Incl. Phenom. Macrocycl. Chem. (2007) | Acetone |
| 10.1021/acs.jpcc.5b08220 | Narayanan, Imasato, Takeya, Alavi & Ohmura, J. Phys. Chem. C (2015) | THP |
| 10.1021/acs.jpclett.2c03392 | Takeya, Fujihisa, Alavi & Ohmura, J. Phys. Chem. Lett. (2023) | THP |
| 10.1016/j.fuel.2014.01.040 | Iino, Takeya & Ohmura, Fuel (2014) | THP |
| 10.1016/j.cej.2019.121974 | Lee, Kim & Seo, Chem. Eng. J. (2019) | CP |
| 10.1016/j.jct.2022.106998 | Maruyama, Nagayama, Misawa, Takeya & Ohmura, J. Chem. Thermodyn. (2022) | CP |
| 10.1021/acs.cgd.0c01745 | Muromachi, Sharifi, Alavi, Ripmeester & Englezos, Cryst. Growth Des. 21, 2828 (2021) | Pyrrolidine |
| 10.1021/acs.cgd.5b00527 | Dobrzycki, Taraszewska, Boese & Cyranski, Cryst. Growth Des. (2015) | Pyrrolidine |
| 10.14288/1.0041017 | Park, Cha, Shin, Cha, Lee et al., Proc. 6th Int. Conf. Gas Hydrates (2008) | tBuOH |
| 10.1021/jp804447r | Park, Cha, Shin, Lee & Ripmeester, J. Phys. Chem. B (2008) | tBuOH |
| 10.1016/j.fuel.2015.10.005 | Kim, Lee, Lee & Seo, Fuel (2015) | tBuOH |
| 10.1021/ie0498089 | Ohmura, Takeya, Uchida & Ebinuma, Ind. Eng. Chem. Res. (2004) | iPrOH |
| 10.1002/anie.201602733 | Takeya, Fujihisa, Yamawaki, Gotoh, Ohmura et al., Angew. Chem. Int. Ed. (2016) | iPrOH |
| 10.1021/ie900954w | Yasuda, Takeya, Sakashita, Yamawaki & Ohmura, Ind. Eng. Chem. Res. (2009) | nPrOH |
| 10.1063/1.3574393 | Udachin, Alavi & Ripmeester, J. Chem. Phys. (2011) | nPrOH |
| 10.1007/s11814-017-0153-7 | Cha, Shin & Lee, Korean J. Chem. Eng. (2017) | nPrOH |
| 10.1016/j.jece.2022.108402 | Lee, Ok, Lee, Seo, Moon & Park, J. Environ. Chem. Eng. (2022) | CPamine |
| 10.1016/j.cej.2023.147015 | Park, Kim, Yoon & Cha, Chem. Eng. J. (2023) | cPrCHO |
| 10.1016/j.cej.2018.11.170 | Kim et al., Chem. Eng. J. (2018/2019) "A novel discovery of a gaseous sH clathrate hydrate former" | cC4F8 |
| 10.1021/acs.jpclett.6c00105 | Park, Kim, Yoon & Cha, J. Phys. Chem. Lett. 17, 3226 (2026) | CHMeOH |

### Would add lattice constants or occupancies (30)

| DOI | paper | molecules it would settle or confirm |
|---|---|---|
| 10.1139/p03-040 | Loveday et al., Can. J. Phys. (2003) | CH4, N2, Xe |
| 10.1021/acs.jpcb.0c09818 | Kondo, Alavi, Takeya & Ohmura, J. Phys. Chem. B (2020) | CH3F, Pinacolone |
| 10.1063/1.4940729 | Hansen, Falenty & Kuhs, J. Chem. Phys. (2016); arXiv:1510.06901 | CH4 |
| 10.1016/j.ces.2005.11.049 | Takeya et al., Chem. Eng. Sci. (2006) | CH4 |
| 10.1021/jp004389o | Udachin, Ratcliffe & Ripmeester, J. Phys. Chem. B (2001) | CO2 |
| 10.1021/jp0351371 | Seo & Lee, J. Phys. Chem. B 108, 530 (2004) | CO2 |
| 10.1023/a:1007960217691 | Kuhs, Chazallon, Radaelli & Pauer, J. Incl. Phenom. (1997) | N2 |
| 10.1002/cphc.201900591 | Takeya et al., ChemPhysChem (2019) | Xe |
| 10.1021/acs.jpcc.5b00529 | Jin, Kida & Nagao, J. Phys. Chem. C 119, 9069 (2015) | NH |
| 10.1021/acs.jpcc.8b09923 | Arai, Takeya, Alavi, Yamauchi & Ohmura, J. Phys. Chem. C 122, 27631 (2018) | NH |
| 10.1016/j.fluid.2013.12.011 | Murayama, Takeya & Ohmura, Fluid Phase Equilib. 365, 64 (online 2013) | NH |
| 10.1021/ef970171y | Ripmeester & Ratcliffe, Energy Fuels 12, 197 (1998) | NH |
| 10.1007/bf01131285 | Tse, J. Incl. Phenom. Mol. Recognit. Chem. 8, 25 (1990) | NH |
| 10.1016/j.cplett.2022.140274 | Hoshikawa & Hachikubo, Chem. Phys. Lett. 812, 140274 (2022) | H2S |
| 10.1021/acs.est.6b05978 | Yang et al., Environ. Sci. Technol. 51, 3550 (2017) | N2O |
| 10.1016/j.jssc.2020.121220 | Brant Carvalho et al., J. Solid State Chem. (2020) | Ar |
| 10.1021/acs.est.5b00866 | Seo et al., Environ. Sci. Technol. 49, 6045 (2015) | SF6 |
| 10.1021/je050447t | Sugahara et al., J. Chem. Eng. Data 51, 301 (2006) | SF6 |
| 10.1021/je400143m | Katsuta et al., J. Chem. Eng. Data 58, 1378 (2013) | R134a |
| 10.1007/bf01133502 | Dyadin, Zhurko, Mikina & Udachin, J. Incl. Phenom. (1990) | CCl4 |
| 10.1007/s11814-007-0051-5 | Shin, Park, Hong & Lee, Korean J. Chem. Eng. 24, 843 (2007) | iC5H12 |
| 10.1021/je300761q | Jin, Kida & Nagao, J. Chem. Eng. Data (2012) | MCP |
| 10.1021/acs.energyfuels.0c04372 | Lee, Ko, Mok & Seo, Energy Fuels 35, 6081 (2021) | MCP |
| 10.1038/325135a0 | Ripmeester, Tse, Ratcliffe & Powell, Nature 325, 135 (1987) | MCH |
| 10.1016/j.ces.2005.01.009 | Hara, Hashimoto, Sugahara & Ohgaki, Chem. Eng. Sci. 60, 3117 (2005) | DMCH11 |
| 10.1016/s0009-2509(02)00518-3 | Nakamura, Makino, Sugahara & Ohgaki, Chem. Eng. Sci. 58, 269 (2002/2003) | cDMCH12 |
| 10.1073/pnas.0809342106 | Yang, Tulk, Klug, Moudrakovski, Ratcliffe, Ripmeester et al., Proc. Natl Acad. Sci. USA 106, 6060 (2009) | cC8H16 |
| 10.1021/jp312130c | Kida, Sakagami, Takahashi & Nagao, J. Phys. Chem. A 117, 4108 (2013) | Adamantane |
| 10.1002/cphc.200900024 | Susilo, Alavi, Moudrakovski, Englezos & Ripmeester, ChemPhysChem 10, 824 (2009) | TBME |
| 10.1039/c2cc37717a | Tezuka, Shen, Watanabe, Takeya, Alavi, Ripmeester & Ohmura, Chem. Commun. 49, 505 (2013) | Pinacolone |

No DOI: Thomas & Behar (1994), a conference paper on sH phase equilibria (ethylcyclopentane, ethylcyclohexane); it
would not meet the rule by itself.

## Geometry

- **From experiment** (21): H2S, N2O, SO2, Cl2, NF3, C2H2, CH3F, CH3Cl, CH3Br, CH3SH, BrCl, COS, CO, H2, Ar, Kr, O2, SF6, NO, CH3I, CS2. Bond lengths and angles come from the NIST
  Computational Chemistry Comparison and Benchmark Database and the NIST Chemistry WebBook, opened during the check;
  each entry names its source in `geometry_source`. SO2 was corrected to 1.432 Å and 119.5°.
- **Force field with bonds pinned to experiment** (8): C2H6, EO, R23, c2C4H8, DHF, CP, Norbornane, MeFormate. Their MMFF94 geometry was off
  by 0.02 Å or 2° or more in a heavy-atom parameter, so those bond lengths and angles are held at the measured
  values while the rest relaxes.
- **Force field** (the rest): the MMFF94 conformer of lowest energy out of 30 ETKDGv3 embeddings (seed 7), made with
  RDKit 2026.09.3. Of 28 further molecules compared with experiment, all were within 0.02 Å and 2°; for the others,
  mostly the large sH guests, no experimental gas-phase structure was found, so they are unchecked models.
  The threshold is small beside the guests' displacement (rms 0.23 to 0.30 Å in the reference structures) and the
  resolution of Cu Kα data (d ≥ 1.09 Å at 2θ = 90°).
- A molecule is one rigid conformer. Rings are in their expected minima (checked: chairs with equatorial
  substituents, twist-chair cycloheptane, boat-chair cyclooctane). `nC4H10` is gauche, as reported for the cage.
  The conformer in the cage is not reported for 1-propanol, 1-bromopropane, 2-methylpentane or the
  halocyclohexanes; they are built in their gas-phase minimum.
- Chiral guests are built as one enantiomer of the racemate.
- Physical state and boiling point are from the NIST WebBook where it has them; entries without a source have none.

## Tests

- Every built-in molecule is a sound rigid body (mass centre, bonded atoms, size).
- Library fit (`tests/guests_library_fit.rs`): each molecule is put in the large cage of its reported structure at
  θ = 0.9 (with CH4 as help gas where needed), a noisy pattern is computed and the checked `structure` routine is run
  from θ = 0.6. Result of the exhaustive run (made with hydrogen selenide still in the list, 153 molecules): 152 of 153 pass; |θ − 0.9|: median 0.0033, largest 0.0366; 421 s on 2 threads. One molecule is not placed:
  1-bromopropane, whose anti conformer is too long for the large cage of sII. These fits use the engine's own
  patterns with the true pose and cell: they show that each molecule runs and that θ returns, not agreement with
  measured data.

## What changed in the engine and the page for this list

- The record reaches the page: `library_info()` and the wasm call `guest_molecules()` return it, and the guest
  picker groups by reported structure, filters by typing and shows structure, cage, help gas, reported lattice,
  note, how far the paper was read and the references with DOI links.
- A project that has its own molecule under a built-in name opens as before; its molecule takes precedence and the
  load notes it.
- A cage group may hold more than one molecule (`max_molecules`, default 1) for H2, CO and N2 in the large cage of
  sII: θ then runs up to that number. The molecules of such a cage are one rigid-body site with occupancy above
  one; their mutual arrangement is not modelled.

## Still open

- `web/pkg` is not rebuilt, so the page shows the first eight until the maintainers rebuild it; the new wasm
  arguments are untested from JavaScript.
- 31 molecules rest on an abstract, and 50 are not listed; see the DOI lists above.
- Guests whose structure depends on the help gas (1-methylpiperidine, neohexane with CO2, 2,2-dimethylpentane,
  HFC-134a at pressure) carry it in their note; the record has one `structure` field.
- No fit against measured data was run with the new molecules.

// SPDX-License-Identifier: Apache-2.0
// A small guest library for the tests, made up so that they do not depend on which molecules guests.json holds:
// every kind of record the page has to show, in the order an engine lists a library. Not part of the page.
import type { Molecule } from "./engine";

const at = (elements: string[]): Pick<Molecule, "elements" | "xyz"> => ({ elements, xyz: elements.map((_, k) => [k, 0, 0]) });
const rep = (el: string, n: number) => Array.from({ length: n }, () => el);

export const LONG_NOTE = `Structure: sII as a simple hydrate and with help gases; ${"the structure depends on the conditions of formation and on the second guest. ".repeat(6)}End of note.`;

/** Twelve molecules as an engine with records gives them; `Bare` has no record. */
export const SAMPLE: Molecule[] = [
  { name: "CH4", title: "methane", ...at(["C", ...rep("H", 4)]), formula: "CH4", state: "gas", boiling_point_C: -162.1, structure: "sI", cage: "SC, LC", help_gas: false, tier: "full text", evidence: "Neutron powder diffraction, sI (a test source).", reference: "Test & Source, J. Test. (1984)", doi: ["10.1000/ch4.a", "10.1000/ch4.b"], lattice: "a = 11.88 A (100 K)" },
  { name: "CO2", title: "carbon dioxide", ...at(["C", "O", "O"]), formula: "CO2", state: "gas", structure: "sI", cage: "SC, LC", help_gas: false, tier: "full text", reference: "Test (1990)", doi: ["10.1000/co2"] },
  { name: "N2", title: "nitrogen", ...at(["N", "N"]), formula: "N2", structure: "sII", cage: "SC, LC", help_gas: false, tier: "abstract", evidence: "Diffraction, sII (abstract only).", reference: "Abstract (1986)", doi: ["10.1000/n2"] },
  { name: "THF", title: "tetrahydrofuran", ...at([...rep("C", 4), ...rep("H", 8), "O"]), formula: "C4H8O", state: "liquid", boiling_point_C: 65.9, structure: "sII", cage: "LC", help_gas: false, tier: "full text", evidence: "Single-crystal X-ray diffraction, sII.", reference: "Crystal (1970)", doi: ["10.1000/thf"], lattice: "a = 17.2 A (250 K)", note: LONG_NOTE },
  { name: "NH", title: "neohexane (2,2-dimethylbutane)", ...at([...rep("C", 6), ...rep("H", 14)]), formula: "C6H14", state: "liquid", structure: "sH", cage: "LC", help_gas: true, tier: "full text", reference: "Large (1987)", doi: ["10.1000/nh"] },
  { name: "CO", title: "carbon monoxide", ...at(["C", "O"]), formula: "CO", structure: "sI (sII after weeks)", cage: "SC, LC", help_gas: false, tier: "full text", doi: ["10.1000/co"] },
  { name: "TMO", title: "trimethylene oxide (oxetane)", ...at([...rep("C", 3), ...rep("H", 6), "O"]), formula: "C3H6O", structure: "sI and sII", cage: "LC", help_gas: false },
  { name: "CP", title: "cyclopentane", ...at([...rep("C", 5), ...rep("H", 10)]), formula: "C5H10", structure: "sII", cage: "LC", help_gas: false, reference: "Ring (2001)", doi: ["10.1000/cp"] },
  { name: "THP", title: "tetrahydropyran", ...at([...rep("C", 5), ...rep("H", 10), "O"]), formula: "C5H10O", structure: "sII", cage: "not stated", help_gas: false, lattice: "a = 17.316 A (-100 C)" },
  { name: "MCP", title: "methylcyclopentane", ...at([...rep("C", 6), ...rep("H", 12)]), formula: "C6H12", structure: "sH", cage: "LC", help_gas: true },
  { name: "MCH", title: "methylcyclohexane", ...at([...rep("C", 7), ...rep("H", 14)]), formula: "C7H14", structure: "sH", cage: "LC", help_gas: true, tier: "abstract" },
  { name: "Bare", title: "a molecule without a record", ...at(["C", "S", "S"]) },
];

/** The same molecules from an engine that reads only name, title, elements and coordinates. */
export const SAMPLE_BARE: Molecule[] = SAMPLE.map(({ name, title, elements, xyz }) => ({ name, title, elements, xyz }));

/** The sample as the text of a guests.json. */
export const SAMPLE_FILE = JSON.stringify({ mass: {}, molecules: SAMPLE });

// SPDX-License-Identifier: Apache-2.0
// Sample inputs the tutorial can load: a measured sII THF hydrate pattern (Cu Kα) and a
// GenIce2 sII 2×2×2 frame (fixtures/md/PROVENANCE.md). Both live in public/samples/ and are fetched on demand.
export const SAMPLES = { pattern: "pure_THF_0026.dat", gro: "sII_222.gro" } as const;

export async function fetchSample(name: string): Promise<File> {
  const res = await fetch(`${import.meta.env.BASE_URL}samples/${name}`);
  if (!res.ok) throw new Error(`${name}: HTTP ${res.status}`);
  return new File([await res.blob()], name);
}

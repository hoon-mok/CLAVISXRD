// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo
// The header checks follow ClavisCage `frontend/src/lib/trajectory/decoder/tprTopology.ts` (same
// authors, who license this copy under Apache-2.0; see NOTICE). Its fixed recipes are replaced by a
// search for the molecule types and molecule blocks themselves.

//! Molecules and atom names from a GROMACS `.tpr` (GROMACS 2020 and newer).
//!
//! The force-field tables between the symbols and the molecule types depend on the GROMACS version,
//! so they are not read: a molecule type is found by its own layout (name, counts, one 32-byte row
//! per atom, then symbol indices), and the block list by its atom total.

use super::{topo::Topology, Xdr, MAX_ATOMS};

/// First version whose body is one big-endian block.
const FIRST_VERSION: i32 = 119;

struct Type {
    name: String,
    atoms: Vec<String>,
    residue_of: Vec<usize>,
    residues: Vec<(String, i32)>,
}

struct Scan<'a> {
    bytes: &'a [u8],
    symbols: Vec<String>,
    real: usize,
    natoms: usize,
}

impl Scan<'_> {
    fn symbol(&self, r: &mut Xdr) -> Option<&String> {
        self.symbols.get(usize::try_from(r.i32()?).ok()?)
    }

    /// A molecule type starting at `at`: its content and where it ends.
    fn molecule_type(&self, at: usize) -> Option<(Type, usize)> {
        let mut r = Xdr { bytes: self.bytes, pos: at };
        let name = self.symbol(&mut r)?;
        let nr = usize::try_from(r.i32()?).ok().filter(|n| (1..=self.natoms).contains(n))?;
        let nres = usize::try_from(r.i32()?).ok().filter(|n| (1..=nr).contains(n))?;
        let mut residue_of = Vec::new();
        let mut mass = 0.0;
        for _ in 0..nr {
            for k in 0..4 {
                let v = r.real(self.real)?;
                if !v.is_finite() || (k == 0 && !(0.0..1000.0).contains(&v)) {
                    return None;
                }
                mass += if k == 0 { v } else { 0.0 };
            }
            r.take(4)?;
            let ptype = r.i32()?;
            let resind = usize::try_from(r.i32()?).ok()?;
            let number = r.i32()?;
            let previous = residue_of.last().copied();
            let in_order = match previous {
                None => resind == 0,
                Some(p) => resind == p || resind == p + 1,
            };
            if !(0..8).contains(&ptype) || !(-1..120).contains(&number) || !in_order || resind >= nres {
                return None;
            }
            residue_of.push(resind);
        }
        if *residue_of.last()? != nres - 1 || mass == 0.0 || name.is_empty() {
            return None;
        }
        let atoms = (0..nr).map(|_| self.symbol(&mut r).cloned()).collect::<Option<Vec<_>>>()?;
        for _ in 0..2 * nr {
            self.symbol(&mut r)?;
        }
        let mut residues = Vec::with_capacity(nres);
        for _ in 0..nres {
            let name = self.symbol(&mut r)?.clone();
            let number = r.i32()?;
            r.take(1)?;
            residues.push((name, number));
        }
        Some((Type { name: name.clone(), atoms, residue_of, residues }, r.pos))
    }

    /// Molecule blocks starting at `at`: (type, molecules), when they use every type, add up to every
    /// atom and are followed by the atom count.
    fn blocks(&self, at: usize, types: &[Type]) -> Option<Vec<(usize, usize)>> {
        let mut r = Xdr { bytes: self.bytes, pos: at };
        let n = usize::try_from(r.i32()?).ok().filter(|n| (1..=10_000).contains(n))?;
        let (mut out, mut total) = (Vec::new(), 0usize);
        for _ in 0..n {
            let t = usize::try_from(r.i32()?).ok()?;
            let count = usize::try_from(r.i32()?).ok().filter(|c| *c >= 1)?;
            let per = usize::try_from(r.i32()?).ok()?;
            if per != types.get(t)?.atoms.len() {
                return None;
            }
            for _ in 0..2 {
                let restrained = usize::try_from(r.i32()?).ok()?;
                r.take(restrained.checked_mul(3 * self.real)?)?;
            }
            total = total.checked_add(count.checked_mul(per)?)?;
            if total > self.natoms {
                return None;
            }
            out.push((t, count));
        }
        let used = (0..types.len()).all(|t| out.iter().any(|b: &(usize, usize)| b.0 == t));
        (used && total == self.natoms && r.i32()? as usize == self.natoms).then_some(out)
    }
}

pub fn read(bytes: &[u8]) -> Result<Topology, String> {
    let cut = || "TPR header is truncated".to_string();
    let mut r = Xdr::new(bytes);
    let version = xdr_string(&mut r).ok_or("not a TPR file (no GROMACS version string)")?;
    if !version.starts_with("VERSION ") {
        return Err(format!("not a TPR file (starts with {version:?})"));
    }
    let real = r.i32().ok_or_else(cut)?;
    if real != 4 && real != 8 {
        return Err(format!("TPR precision of {real} bytes"));
    }
    let real = real as usize;
    let tpx = r.i32().ok_or_else(cut)?;
    if tpx < FIRST_VERSION {
        return Err(format!("TPR version {tpx} ({}) is older than GROMACS 2020; give a .gro instead", version.trim()));
    }
    r.i32().ok_or_else(cut)?;
    xdr_string(&mut r).ok_or_else(cut)?;
    let natoms = r.i32().and_then(|n| usize::try_from(n).ok()).filter(|n| (1..=MAX_ATOMS).contains(n)).ok_or("TPR atom count is not valid")?;
    let coupling = r.i32().and_then(|n| usize::try_from(n).ok()).filter(|n| *n <= 10_000).ok_or("TPR coupling group count is not valid")?;
    r.i32().ok_or_else(cut)?;
    r.real(real).ok_or_else(cut)?;
    let mut parts = [0; 6];
    for p in &mut parts {
        *p = r.i32().ok_or_else(cut)?;
    }
    if parts[1] == 0 {
        return Err("the TPR file holds no topology".into());
    }
    r.take(8).ok_or_else(cut)?;
    let boxes = if parts[5] != 0 { 27 } else { 0 };
    r.take((boxes + coupling) * real).ok_or_else(cut)?;
    let count = r.i32().and_then(|n| usize::try_from(n).ok()).filter(|n| *n <= 1_000_000).ok_or("TPR symbol count is not valid")?;
    let mut symbols = Vec::new();
    for _ in 0..count {
        let len = r.take(8).map(|b| u64::from_be_bytes(b.try_into().expect("eight bytes"))).filter(|n| *n <= 4096).ok_or("TPR symbol table is not valid")?;
        let s = r.take(len as usize).ok_or("TPR symbol table is truncated")?;
        symbols.push(String::from_utf8_lossy(s).into_owned());
    }
    let scan = Scan { bytes, symbols, real, natoms };
    let mut types: Vec<Type> = Vec::new();
    let mut at = r.pos;
    let mut blocks = None;
    while at < bytes.len() && blocks.is_none() {
        match scan.molecule_type(at) {
            Some((t, next)) => {
                types.push(t);
                at = next;
                blocks = (at..bytes.len()).find_map(|at| scan.blocks(at, &types));
            }
            None => at += 1,
        }
    }
    let blocks = blocks.ok_or("the molecules of this TPR file were not found; give a .gro instead")?;
    let mut rows = Vec::with_capacity(natoms);
    let mut molecule = 0usize;
    for (t, n) in blocks {
        let t = &types[t];
        for _ in 0..n {
            for (name, res) in t.atoms.iter().zip(&t.residue_of) {
                rows.push((t.residues[*res].0.as_str(), name.as_str(), molecule));
            }
            molecule += 1;
        }
    }
    let mut topology = Topology::build(rows.into_iter())?;
    for t in &types {
        if t.residues.len() > 1 {
            let names: Vec<&str> = t.residues.iter().map(|r| r.0.as_str()).collect();
            topology.warnings.push(format!("molecule {} has {} residues ({}); it counts as one molecule", t.name, names.len(), names.join(", ")));
        }
    }
    Ok(topology)
}

/// A string as the XDR file layer writes it: length + 1, length, bytes padded to four.
fn xdr_string(r: &mut Xdr) -> Option<String> {
    let outer = r.i32()?;
    let len = r.i32()?;
    if !(0..=4096).contains(&len) || outer != len + 1 {
        return None;
    }
    let s = r.take((len as usize).next_multiple_of(4))?;
    Some(String::from_utf8_lossy(&s[..len as usize]).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair() -> Vec<u8> {
        std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/md/native_pair.tpr")).unwrap()
    }

    #[test]
    fn topo_tpr_of_the_native_pair() {
        let t = read(&pair()).unwrap();
        assert_eq!(t.atoms.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["OW", "HW1", "HW2"]);
        assert_eq!(t.residues["SOL"].molecules, 1);
    }

    #[test]
    fn topo_tpr_bad_files_are_errors() {
        let good = pair();
        assert!(read(b"").is_err());
        assert!(read(b"not a tpr file at all").unwrap_err().contains("not a TPR"));
        let mut old = good.clone();
        let at = 8 + (good[7] as usize).next_multiple_of(4) + 4;
        old[at..at + 4].copy_from_slice(&83i32.to_be_bytes());
        assert!(read(&old).unwrap_err().contains("older than GROMACS 2020"));
        for n in (0..good.len()).step_by(7) {
            let _ = read(&good[..n]);
        }
        assert!(read(&good[..good.len() / 8]).is_err());
    }
}

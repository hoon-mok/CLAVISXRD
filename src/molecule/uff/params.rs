// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo
//
// The parameter values below are those of the Universal Force Field (Rappé et al., J. Am. Chem.
// Soc. 114, 10024 (1992)) as tabulated in RDKit's Code/ForceField/UFF/Params.cpp at commit
// 7b7a8a4e177911ad1b152718ac703cd6b3382c2d, Copyright (C) 2004-2021 Greg Landrum and other RDKit
// contributors, under the BSD 3-Clause License (see NOTICE). Only the rows of the elements the
// molecule builder knows are kept.

//! UFF atom parameters.

/// One UFF atom type: bond radius r1 (Å), natural angle θ0 (degrees), van der Waals distance x1
/// (Å) and well depth D1 (kcal/mol), effective charge Z1, sp3 torsion barrier V1 and sp2 torsion
/// constant U1 (kcal/mol), and the GMP electronegativity Xi.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AtomParams {
    pub label: &'static str,
    pub r1: f64,
    pub theta0: f64,
    pub x1: f64,
    pub d1: f64,
    pub z1: f64,
    pub v1: f64,
    pub u1: f64,
    pub xi: f64,
}

/// Scale of the Pauling bond-order correction of the rest length.
pub const LAMBDA: f64 = 0.1332;
/// Prefactor of the bond and angle force constants (kcal·Å/mol/e²).
pub const G: f64 = 332.06;

const fn p(label: &'static str, r1: f64, theta0: f64, x1: f64, d1: f64, z1: f64, v1: f64, u1: f64, xi: f64) -> AtomParams {
    AtomParams { label, r1, theta0, x1, d1, z1, v1, u1, xi }
}

pub const TABLE: &[AtomParams] = &[
    p("H_", 0.354, 180.0, 2.886, 0.044, 0.712, 0.0, 0.0, 4.528),
    p("He4+4", 0.849, 90.0, 2.362, 0.056, 0.098, 0.0, 0.0, 9.66),
    p("Li", 1.336, 180.0, 2.451, 0.025, 1.026, 0.0, 2.0, 3.006),
    p("B_3", 0.838, 109.47, 4.083, 0.18, 1.755, 0.0, 2.0, 5.11),
    p("B_2", 0.828, 120.0, 4.083, 0.18, 1.755, 0.0, 2.0, 5.11),
    p("C_3", 0.757, 109.47, 3.851, 0.105, 1.912, 2.119, 2.0, 5.343),
    p("C_R", 0.729, 120.0, 3.851, 0.105, 1.912, 0.0, 2.0, 5.343),
    p("C_2", 0.732, 120.0, 3.851, 0.105, 1.912, 0.0, 2.0, 5.343),
    p("C_1", 0.706, 180.0, 3.851, 0.105, 1.912, 0.0, 2.0, 5.343),
    p("N_3", 0.7, 106.7, 3.66, 0.069, 2.544, 0.45, 2.0, 6.899),
    p("N_R", 0.699, 120.0, 3.66, 0.069, 2.544, 0.0, 2.0, 6.899),
    p("N_2", 0.685, 111.2, 3.66, 0.069, 2.544, 0.0, 2.0, 6.899),
    p("N_1", 0.656, 180.0, 3.66, 0.069, 2.544, 0.0, 2.0, 6.899),
    p("O_3", 0.658, 104.51, 3.5, 0.06, 2.3, 0.018, 2.0, 8.741),
    p("O_R", 0.68, 110.0, 3.5, 0.06, 2.3, 0.0, 2.0, 8.741),
    p("O_2", 0.634, 120.0, 3.5, 0.06, 2.3, 0.0, 2.0, 8.741),
    p("O_1", 0.639, 180.0, 3.5, 0.06, 2.3, 0.0, 2.0, 8.741),
    p("F_", 0.668, 180.0, 3.364, 0.05, 1.735, 0.0, 2.0, 10.874),
    p("Ne4+4", 0.92, 90.0, 3.243, 0.042, 0.194, 0.0, 2.0, 11.04),
    p("Na", 1.539, 180.0, 2.983, 0.03, 1.081, 0.0, 1.25, 2.843),
    p("Mg3+2", 1.421, 109.47, 3.021, 0.111, 1.787, 0.0, 1.25, 3.951),
    p("Si3", 1.117, 109.47, 4.295, 0.402, 2.323, 1.225, 1.25, 4.168),
    p("P_3+3", 1.101, 93.8, 4.147, 0.305, 2.863, 2.4, 1.25, 5.463),
    p("P_3+5", 1.056, 109.47, 4.147, 0.305, 2.863, 2.4, 1.25, 5.463),
    p("S_3+2", 1.064, 92.1, 4.035, 0.274, 2.703, 0.484, 1.25, 6.928),
    p("S_3+4", 1.049, 103.2, 4.035, 0.274, 2.703, 0.484, 1.25, 6.928),
    p("S_3+6", 1.027, 109.47, 4.035, 0.274, 2.703, 0.484, 1.25, 6.928),
    p("S_R", 1.077, 92.2, 4.035, 0.274, 2.703, 0.0, 1.25, 6.928),
    p("S_2", 0.854, 120.0, 4.035, 0.274, 2.703, 0.0, 1.25, 6.928),
    p("Cl", 1.044, 180.0, 3.947, 0.227, 2.348, 0.0, 1.25, 8.564),
    p("Ar4+4", 1.032, 90.0, 3.868, 0.185, 0.3, 0.0, 1.25, 9.465),
    p("K_", 1.953, 180.0, 3.812, 0.035, 1.165, 0.0, 0.7, 2.421),
    p("Ca6+2", 1.761, 90.0, 3.399, 0.238, 2.141, 0.0, 0.7, 3.231),
    p("Fe6+2", 1.335, 90.0, 2.912, 0.013, 2.43, 0.0, 0.7, 3.76),
    p("Cu3+1", 1.302, 109.47, 3.495, 0.005, 1.756, 0.0, 0.7, 4.2),
    p("Zn3+2", 1.193, 109.47, 2.763, 0.124, 1.308, 0.0, 0.7, 5.106),
    p("Br", 1.192, 180.0, 4.189, 0.251, 2.519, 0.0, 0.7, 7.79),
    p("Kr4+4", 1.147, 90.0, 4.141, 0.22, 0.452, 0.0, 0.7, 8.505),
    p("I_", 1.382, 180.0, 4.5, 0.339, 2.65, 0.0, 0.2, 6.822),
    p("Xe4+4", 1.267, 90.0, 4.404, 0.332, 0.556, 0.0, 0.2, 7.595),
];

pub fn get(label: &str) -> Option<&'static AtomParams> {
    TABLE.iter().find(|p| p.label == label)
}

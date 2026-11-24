/* tslint:disable */
/* eslint-disable */
export const memory: WebAssembly.Memory;
export const fit_cancel: (a: number) => [number, number];
export const fit_create: (a: number, b: number) => [number, number, number];
export const fit_result: (a: number) => [number, number, number];
export const fit_run: (a: number, b: number, c: number, d: number) => [number, number, number];
export const list_recipes: () => [number, number, number];
export const list_references: () => [number, number, number];
export const parse_experimental: (a: number, b: number) => [number, number, number];
export const parse_md: (a: number, b: number) => [number, number, number];
export const parse_structure: (a: number, b: number, c: number, d: number) => [number, number, number];
export const simulate: (a: number, b: number, c: any) => [number, number, number];
export const simulate_md: (a: number, b: number, c: number, d: any) => [number, number, number];
export const simulate_structure: (a: number, b: any) => [number, number, number];
export const start: () => void;
export const version: () => [number, number];
export const __wbindgen_malloc: (a: number, b: number) => number;
export const __wbindgen_realloc: (a: number, b: number, c: number, d: number) => number;
export const __wbindgen_free: (a: number, b: number, c: number) => void;
export const __wbindgen_exn_store: (a: number) => void;
export const __externref_table_alloc: () => number;
export const __wbindgen_externrefs: WebAssembly.Table;
export const __externref_table_dealloc: (a: number) => void;
export const __wbindgen_start: () => void;

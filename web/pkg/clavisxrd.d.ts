/* tslint:disable */
/* eslint-disable */

export function list_references(): any;

export function parse_experimental(text: string): any;

export function parse_md(text: string): any;

export function parse_structure(cif_text: string, block?: string | null): any;

export function simulate(ref_id: string, request: any): any;

export function simulate_md(text: string, frame: number, request: any): any;

export function simulate_structure(handle: number, request: any): any;

export function start(): void;

export function version(): string;

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly list_references: () => [number, number, number];
    readonly parse_experimental: (a: number, b: number) => [number, number, number];
    readonly parse_md: (a: number, b: number) => [number, number, number];
    readonly parse_structure: (a: number, b: number, c: number, d: number) => [number, number, number];
    readonly simulate: (a: number, b: number, c: any) => [number, number, number];
    readonly simulate_md: (a: number, b: number, c: number, d: any) => [number, number, number];
    readonly simulate_structure: (a: number, b: any) => [number, number, number];
    readonly start: () => void;
    readonly version: () => [number, number];
    readonly __wbindgen_malloc: (a: number, b: number) => number;
    readonly __wbindgen_realloc: (a: number, b: number, c: number, d: number) => number;
    readonly __wbindgen_free: (a: number, b: number, c: number) => void;
    readonly __wbindgen_exn_store: (a: number) => void;
    readonly __externref_table_alloc: () => number;
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __externref_table_dealloc: (a: number) => void;
    readonly __wbindgen_start: () => void;
}

export type SyncInitInput = BufferSource | WebAssembly.Module;

/**
 * Instantiates the given `module`, which can either be bytes or
 * a precompiled `WebAssembly.Module`.
 *
 * @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
 *
 * @returns {InitOutput}
 */
export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;

/**
 * If `module_or_path` is {RequestInfo} or {URL}, makes a request and
 * for everything else, calls `WebAssembly.instantiate` directly.
 *
 * @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
 *
 * @returns {Promise<InitOutput>}
 */
export default function __wbg_init (module_or_path?: { module_or_path: InitInput | Promise<InitInput> } | InitInput | Promise<InitInput>): Promise<InitOutput>;

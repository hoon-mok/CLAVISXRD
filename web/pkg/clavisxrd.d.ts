/* tslint:disable */
/* eslint-disable */

/**
 * Zip with the files and script that build the project in GSAS-II.
 */
export function export_bundle(project_json: string): Uint8Array;

/**
 * CIF of one phase of a project JSON.
 */
export function export_cif(project_json: string, phase: number): string;

/**
 * Observed and calculated pattern of a project JSON with points, as CSV.
 */
export function export_csv(project_json: string): string;

export function fit_cancel(handle: number): void;

/**
 * Keep a fit for a project JSON whose `histogram.data.points` holds the pattern.
 */
export function fit_create(project_json: string): number;

export function fit_result(handle: number): any;

/**
 * Run a recipe (JSON) and return its result. `progress` is called with every cycle, scan point and
 * stage, and may call `fit_cancel`; the call blocks until the run ends.
 */
export function fit_run(handle: number, recipe_json: string, progress?: Function | null): any;

/**
 * 1D patterns from a TIFF image, an optional .bmp mask and image controls (JSON).
 */
export function integrate_image(tif: Uint8Array | number[], mask: Uint8Array | number[] | null | undefined, controls_json: string): any;

/**
 * Recipes `fit_run` can take, as objects.
 */
export function list_recipes(): any;

export function list_references(): any;

export function parse_experimental(text: string): any;

/**
 * A GSAS-II project file as `{project, histograms, warnings}`; `histogram` picks one by name (the
 * first by default).
 */
export function parse_gpx(data: Uint8Array | number[], histogram?: string | null): any;

/**
 * Size, range and description of a TIFF detector image.
 */
export function parse_image(data: Uint8Array | number[]): any;

export function parse_imctrl(text: string): any;

export function parse_md(text: string): any;

export function parse_structure(cif_text: string, block?: string | null): any;

/**
 * Check a project JSON and return it as an object.
 */
export function project_from_json(json: string): any;

/**
 * Check a project object and return its JSON.
 */
export function project_to_json(project: any): string;

export function simulate(ref_id: string, request: any): any;

export function simulate_md(text: string, frame: number, request: any): any;

/**
 * Pattern of a parsed structure: X-ray or constant-wavelength neutron ([`StructRequest`]), or
 * time-of-flight neutron when `radiation` is "tof" ([`TofRequest`]).
 */
export function simulate_structure(handle: number, request: any): any;

export function start(): void;

export function version(): string;

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly export_bundle: (a: number, b: number) => [number, number, number, number];
    readonly export_cif: (a: number, b: number, c: number) => [number, number, number, number];
    readonly export_csv: (a: number, b: number) => [number, number, number, number];
    readonly fit_cancel: (a: number) => [number, number];
    readonly fit_create: (a: number, b: number) => [number, number, number];
    readonly fit_result: (a: number) => [number, number, number];
    readonly fit_run: (a: number, b: number, c: number, d: number) => [number, number, number];
    readonly integrate_image: (a: number, b: number, c: number, d: number, e: number, f: number) => [number, number, number];
    readonly list_recipes: () => [number, number, number];
    readonly list_references: () => [number, number, number];
    readonly parse_experimental: (a: number, b: number) => [number, number, number];
    readonly parse_gpx: (a: number, b: number, c: number, d: number) => [number, number, number];
    readonly parse_image: (a: number, b: number) => [number, number, number];
    readonly parse_imctrl: (a: number, b: number) => [number, number, number];
    readonly parse_md: (a: number, b: number) => [number, number, number];
    readonly parse_structure: (a: number, b: number, c: number, d: number) => [number, number, number];
    readonly project_from_json: (a: number, b: number) => [number, number, number];
    readonly project_to_json: (a: any) => [number, number, number, number];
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

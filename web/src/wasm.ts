// WebAssembly loader and engine wrapper.
//
// The engine follows the flat C ABI documented in docs/wasm-abi.md: strings
// are UTF-8 pointers into the module's exported linear memory. Views over that
// memory are always re-created after every call because the memory can grow.

import type { SynthesisOutcome, SynthesisResult } from "./types";

/** Balanced search effort (bits 0-1 of the options word). */
export const DEFAULT_OPTIONS = 1;

const OPTIONS_MASK = 0b11;

const EMBEDDED_GLOBAL = "__SWCIRC_WASM_BASE64__";

export type EngineKind = "wasm" | "embedded" | "mock";

export interface SynthesisEngine {
  readonly kind: EngineKind;
  readonly version: string | null;
  run(source: string, options?: number): SynthesisOutcome;
}

/** Raised when the engine module cannot be loaded or does not expose the ABI. */
export class EngineLoadError extends Error {
  constructor(message: string, options?: ErrorOptions) {
    super(message, options);
    this.name = "EngineLoadError";
  }
}

interface SwcircExports {
  memory: WebAssembly.Memory;
  swcirc_alloc(length: number): number;
  swcirc_dealloc(pointer: number, length: number): void;
  swcirc_run(sourcePointer: number, sourceLength: number, options: number): number;
  swcirc_result_ptr(): number;
  swcirc_result_len(): number;
  swcirc_version_ptr(): number;
  swcirc_version_len(): number;
}

const REQUIRED_EXPORTS = [
  "swcirc_alloc",
  "swcirc_dealloc",
  "swcirc_run",
  "swcirc_result_ptr",
  "swcirc_result_len",
] as const;

const encoder = new TextEncoder();
const decoder = new TextDecoder("utf-8");

function embeddedModule(): string | null {
  const value = (globalThis as { [key: string]: unknown })[EMBEDDED_GLOBAL];
  return typeof value === "string" && value.trim().length > 0 ? value : null;
}

function decodeBase64(base64: string): Uint8Array<ArrayBuffer> {
  const clean = base64.replace(/\s+/g, "");
  let binary: string;
  try {
    binary = atob(clean);
  } catch (error) {
    throw new EngineLoadError("embedded wasm is not valid base64", { cause: error });
  }
  const bytes = new Uint8Array(new ArrayBuffer(binary.length));
  for (let index = 0; index < binary.length; index += 1) {
    bytes[index] = binary.charCodeAt(index);
  }
  return bytes;
}

async function instantiateFromUrl(url: URL): Promise<WebAssembly.Instance> {
  if (typeof WebAssembly.instantiateStreaming === "function") {
    try {
      const response = await fetch(url, { cache: "no-cache" });
      if (!response.ok) {
        throw new EngineLoadError(`engine request failed with HTTP ${response.status}`);
      }
      const instantiated = await WebAssembly.instantiateStreaming(response, {});
      return instantiated.instance;
    } catch (error) {
      // Wrong MIME types and engines without streaming support reject here; the
      // array-buffer path below handles both. A missing module is reported by
      // the second fetch.
      console.info("swcirc: streaming instantiation unavailable, retrying with bytes", error);
    }
  }

  const response = await fetch(url, { cache: "no-cache" });
  if (!response.ok) {
    throw new EngineLoadError(`engine request failed with HTTP ${response.status}`);
  }
  const bytes = await response.arrayBuffer();
  if (!WebAssembly.validate(bytes)) {
    throw new EngineLoadError("engine module failed WebAssembly validation");
  }
  const instantiated = await WebAssembly.instantiate(bytes, {});
  return instantiated.instance;
}

function readVersion(wasm: SwcircExports): string | null {
  try {
    const pointer = wasm.swcirc_version_ptr();
    const length = wasm.swcirc_version_len();
    if (pointer === 0 || length === 0) return null;
    const bytes = new Uint8Array(wasm.memory.buffer, pointer, length);
    return decoder.decode(bytes);
  } catch {
    return null;
  }
}

function createEngine(instance: WebAssembly.Instance, kind: EngineKind): SynthesisEngine {
  const exports = instance.exports as unknown as Record<string, unknown>;
  if (!(exports.memory instanceof WebAssembly.Memory)) {
    throw new EngineLoadError("engine module does not export its memory");
  }
  for (const name of REQUIRED_EXPORTS) {
    if (typeof exports[name] !== "function") {
      throw new EngineLoadError(`engine module does not export ${name}`);
    }
  }

  const wasm = exports as unknown as SwcircExports;
  const version = readVersion(wasm);

  return {
    kind,
    version,
    run(source: string, options = DEFAULT_OPTIONS): SynthesisOutcome {
      const bytes = encoder.encode(source);
      const sourcePointer = wasm.swcirc_alloc(bytes.length);
      if (sourcePointer === 0 && bytes.length > 0) {
        throw new Error("engine could not allocate input memory");
      }

      try {
        // The memory may have grown during allocation, so the view is created
        // only after the call returns a pointer.
        new Uint8Array(wasm.memory.buffer, sourcePointer, bytes.length).set(bytes);
        const started = performance.now();
        const status = wasm.swcirc_run(
          sourcePointer,
          bytes.length,
          options & OPTIONS_MASK,
        );
        const elapsedMs = performance.now() - started;

        const resultPointer = wasm.swcirc_result_ptr();
        const resultLength = wasm.swcirc_result_len();
        const resultBytes = new Uint8Array(
          wasm.memory.buffer,
          resultPointer,
          resultLength,
        );
        const result = parseResult(decoder.decode(resultBytes));
        if (result.ok) {
          // The engine has no clock in WebAssembly builds; report the wall
          // time measured by the host instead of the engine's zero.
          result.stats.search.elapsedMs = Math.round(elapsedMs * 1000) / 1000;
        }
        return { status, result };
      } finally {
        wasm.swcirc_dealloc(sourcePointer, bytes.length);
      }
    },
  };
}

function parseResult(json: string): SynthesisResult {
  let parsed: unknown;
  try {
    parsed = JSON.parse(json) as unknown;
  } catch (error) {
    throw new Error("engine returned malformed JSON", { cause: error });
  }
  if (typeof parsed !== "object" || parsed === null || typeof (parsed as { ok?: unknown }).ok !== "boolean") {
    throw new Error("engine returned an unexpected result object");
  }
  return parsed as SynthesisResult;
}

/**
 * Load the synthesis engine.
 *
 * An embedded base64 module takes precedence over the network, which lets
 * packaged applications run the engine from their own bundle without fetching
 * anything. Otherwise `swcirc.wasm` is resolved relative to the page.
 */
export async function loadEngine(): Promise<SynthesisEngine> {
  const embedded = embeddedModule();
  if (embedded) {
    const bytes = decodeBase64(embedded);
    if (!WebAssembly.validate(bytes)) {
      throw new EngineLoadError("embedded engine module failed WebAssembly validation");
    }
    try {
      const instantiated = await WebAssembly.instantiate(bytes, {});
      return createEngine(instantiated.instance, "embedded");
    } catch (error) {
      if (error instanceof EngineLoadError) throw error;
      throw new EngineLoadError("embedded engine module could not be instantiated", {
        cause: error,
      });
    }
  }

  const url = new URL("swcirc.wasm", document.baseURI);
  let instance: WebAssembly.Instance;
  try {
    instance = await instantiateFromUrl(url);
  } catch (error) {
    if (error instanceof EngineLoadError) throw error;
    throw new EngineLoadError(`engine could not be loaded from ${url.href}`, {
      cause: error,
    });
  }
  return createEngine(instance, "wasm");
}

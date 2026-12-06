// Development-only stand-in for the synthesis engine.
//
// The real engine is a WebAssembly module served next to the page. Until that
// artifact exists, `pnpm dev` can be reviewed against the checked-in JSON
// fixtures: add `?mock=1` to the URL, or simply leave `swcirc.wasm` missing.
// `?mock=error` shows the error-result shape. This module is imported
// dynamically and only under `import.meta.env.DEV`, so production builds never
// contain it.

import type { SynthesisResult } from "./types";
import type { SynthesisEngine } from "./wasm";

const RESULT_FIXTURE = "docs/fixtures/half-adder.result.json";
const ERROR_FIXTURE = "docs/fixtures/parse-error.result.json";

async function fetchFixture(path: string): Promise<SynthesisResult> {
  const response = await fetch(new URL(path, document.baseURI), {
    cache: "no-store",
  });
  if (!response.ok) {
    throw new Error(`fixture ${path} request failed with HTTP ${response.status}`);
  }
  return (await response.json()) as SynthesisResult;
}

/**
 * Create an engine that returns a fixture instead of synthesising.
 *
 * `mode` selects the half-adder netlist (the default) or the parse-error shape,
 * which is useful for reviewing the error panel.
 */
export async function createMockEngine(
  mode: "result" | "error" = "result",
): Promise<SynthesisEngine> {
  const successResult = await fetchFixture(RESULT_FIXTURE);
  const failureResult = mode === "error" ? await fetchFixture(ERROR_FIXTURE) : null;

  return {
    kind: "mock",
    version: "0.1.0",
    run(_source: string) {
      if (failureResult) {
        return { status: 1, result: failureResult };
      }
      return { status: 0, result: successResult };
    },
  };
}

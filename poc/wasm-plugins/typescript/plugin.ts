import { readFileSync } from "node:fs";
import { recordEvent } from "crystarium:poc/host@0.1.0";

export function start(): void {
  recordEvent("typescript:start");
}

export function readText(path: string): string {
  try {
    return readFileSync(path, "utf8");
  } catch (error) {
    throw error instanceof Error ? error.message : String(error);
  }
}

export function stop(): void {
  recordEvent("typescript:stop");
}

import {
  readText as readRust,
  start as startRust,
  stop as stopRust,
} from "crystarium:sdk/rust-api@0.1.0";
import {
  readText as readTypeScript,
  start as startTypeScript,
  stop as stopTypeScript,
} from "crystarium:sdk/typescript-api@0.1.0";
import {
  readText as readPython,
  start as startPython,
  stop as stopPython,
} from "crystarium:sdk/python-api@0.1.0";
import { startCrystarium } from "../.build/crystarium-app.js";

const languages = ["rust", "typescript", "python"] as const;
type Language = (typeof languages)[number];

const providers: Record<Language, {
  start: () => void;
  readText: (path: string) => string;
  stop: () => void;
}> = {
  rust: { start: startRust, readText: readRust, stop: stopRust },
  typescript: { start: startTypeScript, readText: readTypeScript, stop: stopTypeScript },
  python: { start: startPython, readText: readPython, stop: stopPython },
};

export async function run(): Promise<string> {
  const expectedText = "Crystariumからこんにちは。\nRust / TypeScript / Python\n";
  const events: string[] = [];
  const observations: string[] = [];
  const reads: Array<{ language: string; text: string }> = [];
  const deniedChecks: Array<{ language: string; path: string; denied: boolean }> = [];

  for (const language of languages) {
    const provider = providers[language];
    const allowed = provider.readText("/workspace/note.txt");
    if (allowed !== expectedText) {
      throw new Error(`${language} returned unexpected text`);
    }
    for (const path of ["/workspace/../secret.txt", "/workspace/outside-link.txt", "/workspace/other.txt"]) {
      let denied = false;
      try {
        provider.readText(path);
      } catch (error) {
        if (typeof (error as { payload?: unknown })?.payload !== "string" ||
            !(error as { payload: string }).payload.includes("path is not readable")) {
          throw error;
        }
        denied = true;
      }
      if (!denied) throw new Error(`${language} read an ungranted path: ${path}`);
      deniedChecks.push({ language, path, denied });
    }
  }

  const completed = Promise.withResolvers<string>();
  (globalThis as any).crystariumPoc = {
    start(language: Language) {
      providers[language].start();
      events.push(`${language}:start`);
    },
    read(language: Language, path: string) {
      const text = providers[language].readText(path);
      reads.push({ language, text });
      return text;
    },
    stop(language: Language) {
      providers[language].stop();
      events.push(`${language}:stop`);
    },
    observe(text: string) {
      observations.push(text);
    },
    finish() {
      completed.resolve(
        JSON.stringify({
          profile: "wasm-only",
          languages,
          expectedText,
          observations,
          reads,
          events,
          deniedChecks,
        }),
      );
    },
    fail(message: string) {
      completed.reject(new Error(message));
    },
  };
  startCrystarium();
  let timeout: ReturnType<typeof setTimeout> | undefined;
  try {
    return await Promise.race([
      completed.promise,
      new Promise<never>((_, reject) => {
        timeout = setTimeout(
          () => reject(new Error("Crystarium did not finish within 30 seconds")),
          30_000,
        );
      }),
    ]);
  } finally {
    if (timeout !== undefined) clearTimeout(timeout);
  }
}

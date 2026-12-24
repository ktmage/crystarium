import { readText as readWorkspaceText } from "crystarium:sdk/workspace@0.1.0";

export const typescriptApi = {
  start(): void {},

  readText(path: string): string {
    return readWorkspaceText(path);
  },

  stop(): void {},
};

import { invoke } from "@tauri-apps/api/core";

export interface SlashCommand {
  name: string;
  description: string;
  handled: boolean;
}

export const slash = {
  list: (query = "") => invoke<SlashCommand[]>("slash_list", { query }),
};

export function slashName(input: string): string | null {
  const text = input.trim();
  if (!text.startsWith("/")) return null;
  const name = text.slice(1).split(/\s+/)[0];
  return name || null;
}

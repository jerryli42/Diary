import { invoke } from "@tauri-apps/api/core";

export interface BlockData {
  origIndex: number;
  text: string;
  softLines: string[];
  hasAttachments: boolean;
}

export interface EntryPayload {
  entry: {
    blocks: BlockData[];
  };
  mtimeMs: number;
}

export interface EditedBlock {
  origIndex?: number;
  text: string;
  softLines: string[];
}

export interface EntryInfo {
  date: string;
  path: string;
  mtimeMs: number;
}

export interface SearchHit {
  date: string;
  text: string;
}

export interface Settings {
  root: string | null;
  template: string;
}

export const api = {
  getSettings: () => invoke<Settings>("get_settings"),
  setRoot: (root: string) => invoke<Settings>("set_root", { root }),
  setTemplate: (template: string) => invoke<Settings>("set_template", { template }),
  listEntries: () => invoke<EntryInfo[]>("list_entries"),
  readEntry: (date: string) => invoke<EntryPayload>("read_entry", { date }),
  writeEntry: (date: string, blocks: EditedBlock[]) =>
    invoke<number>("write_entry", { date, blocks }),
  search: (query: string) => invoke<SearchHit[]>("search_entries", { query }),
  entryExists: (date: string) => invoke<boolean>("entry_exists", { date }),
};

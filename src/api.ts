import { invoke } from "@tauri-apps/api/core";

/* 类型与命令签名需与 src-tauri/src/commands.rs 保持一致。 */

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
  rev: string;
  exists: boolean;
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

export interface WriteResult {
  rev: string;
}

/** 后端 `AppError` 的前端形态：`code ∈ conflict | no_root | not_found | invalid | io`。 */
export class ApiError extends Error {
  readonly code: string;

  constructor(code: string, message: string) {
    super(message);
    this.name = "ApiError";
    this.code = code;
  }
}

/** Tauri 的拒绝值可能是 `{ code, message }`，也可能是纯字符串（权限、参数等）。 */
function toApiError(e: unknown): ApiError {
  if (typeof e === "string") return new ApiError("unknown", e);
  if (e && typeof e === "object") {
    const { code, message } = e as { code?: unknown; message?: unknown };
    if (typeof code === "string") {
      return new ApiError(code, typeof message === "string" ? message : code);
    }
  }
  return new ApiError("unknown", String(e));
}

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(cmd, args);
  } catch (e) {
    throw toApiError(e);
  }
}

export const api = {
  getSettings: () => call<Settings>("get_settings"),
  setRoot: (root: string) => call<Settings>("set_root", { root }),
  setTemplate: (template: string) => call<Settings>("set_template", { template }),
  listEntries: () => call<EntryInfo[]>("list_entries"),
  readEntry: (date: string) => call<EntryPayload>("read_entry", { date }),
  writeEntry: (date: string, blocks: EditedBlock[], baseRev: string, force: boolean) =>
    call<WriteResult>("write_entry", { date, blocks, baseRev, force }),
  search: (query: string) => call<SearchHit[]>("search_entries", { query }),
};

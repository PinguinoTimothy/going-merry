import { invoke } from "@tauri-apps/api/core";

/**
 * Wrappers tipados de los comandos IPC.
 * Ningún componente llama a `invoke` directamente.
 */

export interface PingResponse {
  message: string;
  core_version: string;
}

export function ping(): Promise<PingResponse> {
  return invoke<PingResponse>("ping");
}

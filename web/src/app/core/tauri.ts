import { Injectable } from '@angular/core';

/// The link to the Rust side. Tauri provides `window.__TAURI__` (withGlobalTauri);
/// the smoke test puts a fake version there.
interface TauriGlobal {
  core: { invoke<T>(command: string, args?: Record<string, unknown>): Promise<T> };
  event: { listen<T>(name: string, handler: (event: { payload: T }) => void): Promise<() => void> };
}

const tauri = (): TauriGlobal => (window as unknown as { __TAURI__: TauriGlobal }).__TAURI__;

@Injectable({ providedIn: 'root' })
export class Tauri {
  invoke<T = any>(command: string, args?: Record<string, unknown>): Promise<T> {
    return tauri().core.invoke<T>(command, args);
  }

  listen<T>(name: string, handler: (event: { payload: T }) => void): Promise<() => void> {
    return tauri().event.listen<T>(name, handler);
  }
}

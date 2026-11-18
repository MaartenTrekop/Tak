import { Injectable } from '@angular/core';

/// De koppeling met de Rust-kant. Tauri zet `window.__TAURI__` neer (withGlobalTauri);
/// de rooktest zet daar een nagebootste versie.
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

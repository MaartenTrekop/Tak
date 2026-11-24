import { Injector, Type, inject, signal } from '@angular/core';

/// A service that is only fetched on first use. Tak's services call each other
/// back and forth (opening refreshes the pipelines, the pipelines open a page…);
/// this way they do not need to know each other at construction time.
export function lazy<T>(token: Type<T>): () => T {
  const injector = inject(Injector);
  let value: T | undefined;
  return () => (value ??= injector.get(token));
}

/// A plain, mutable state with one signal next to it. `state()` reads the signal, so a
/// template using `state()` re-renders after `touch()`. Handy for parts with many
/// small fields that always change together (pipelines, cloning, conflicts…).
export class Versioned<T extends object> {
  private readonly version = signal(0);

  constructor(private readonly value: T) {}

  readonly state = (): T => {
    this.version();
    return this.value;
  };

  /// Without reading the signal, for code outside a template.
  get raw(): T {
    return this.value;
  }

  touch(): void {
    this.version.update((n) => n + 1);
  }

  patch(changes: Partial<T>): void {
    Object.assign(this.value, changes);
    this.touch();
  }
}

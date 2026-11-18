import { Injector, Type, inject, signal } from '@angular/core';

/// Een service die pas bij het eerste gebruik wordt opgehaald. De services van Tak roepen
/// elkaar over en weer aan (openen ververst de pipelines, de pipelines openen een pagina…);
/// zo hoeven ze elkaar niet al bij het maken te kennen.
export function lazy<T>(token: Type<T>): () => T {
  const injector = inject(Injector);
  let value: T | undefined;
  return () => (value ??= injector.get(token));
}

/// Een gewone, veranderlijke stand met één signal ernaast. `state()` leest het signal, dus een
/// template dat `state()` gebruikt tekent opnieuw na `touch()`. Handig voor onderdelen met veel
/// kleine velden die altijd samen veranderen (pipelines, klonen, conflicten…).
export class Versioned<T extends object> {
  private readonly version = signal(0);

  constructor(private readonly value: T) {}

  readonly state = (): T => {
    this.version();
    return this.value;
  };

  /// Zonder het signal te lezen, voor code buiten een template.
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

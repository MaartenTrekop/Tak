import { DOCUMENT, Inject, Injectable, Injector } from '@angular/core';
import { EventManagerPlugin } from '@angular/platform-browser';

import { Render } from './render';

/// Elke handeling in het scherm wordt meteen bijgetekend, nog voordat de gebeurtenis klaar is.
/// Zo ziet code die direct na een klik of invoer het scherm leest (een focus, de rooktest)
/// al het nieuwe scherm, net als in de eerste versie die alles meteen tekende.
@Injectable()
export class SyncEvents extends EventManagerPlugin {
  private render: Render | null = null;

  constructor(@Inject(DOCUMENT) doc: Document, private readonly injector: Injector) {
    super(doc);
  }

  override supports(): boolean {
    return true;
  }

  override addEventListener(element: HTMLElement, eventName: string, handler: (event: Event) => void): () => void {
    const wrapped = (event: Event) => {
      const result = (handler as (event: Event) => unknown)(event);
      (this.render ??= this.injector.get(Render)).now();
      return result;
    };
    element.addEventListener(eventName, wrapped, false);
    return () => element.removeEventListener(eventName, wrapped, false);
  }
}

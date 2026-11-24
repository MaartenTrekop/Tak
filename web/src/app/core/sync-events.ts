import { DOCUMENT, Inject, Injectable, Injector } from '@angular/core';
import { EventManagerPlugin } from '@angular/platform-browser';

import { Render } from './render';

/// Every interaction in the UI is re-rendered right away, even before the event has finished.
/// This way code that reads the UI right after a click or input (focus, the smoke test)
/// already sees the new UI, just like in the first version that rendered everything immediately.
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

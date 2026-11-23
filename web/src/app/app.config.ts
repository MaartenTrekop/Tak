import { ApplicationConfig, provideBrowserGlobalErrorListeners } from '@angular/core';
import { EVENT_MANAGER_PLUGINS } from '@angular/platform-browser';

import { SyncEvents } from './core/sync-events';

export const appConfig: ApplicationConfig = {
  providers: [
    provideBrowserGlobalErrorListeners(),
    { provide: EVENT_MANAGER_PLUGINS, useClass: SyncEvents, multi: true },
  ],
};

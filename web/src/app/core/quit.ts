import { Injectable, effect, inject } from '@angular/core';

import { Dialogs, Check } from '../dialogs/dialogs.service';
import { baseName } from '../shared/format';
import { I18n } from './i18n';
import { Store } from './store';
import { Tauri } from './tauri';

/// What the Rust side found when Tak was about to close (see app/src/quit.rs).
interface Pending {
  path: string;
  changes: number;
  unpushed: { branch: string; count: number }[];
  /// Windows is signing out or shutting down.
  session: boolean;
}

/// Warning before closing: Rust watches the open repository (only while the setting is on)
/// and asks here when local changes or commits that are not pushed would stay behind.
@Injectable({ providedIn: 'root' })
export class Quit {
  private readonly store = inject(Store);
  private readonly tauri = inject(Tauri);
  private readonly i18n = inject(I18n);
  private readonly dialogs = inject(Dialogs);

  constructor() {
    effect(() => {
      const path = this.store.quitWarn() ? this.store.repo() : null;
      this.tauri.invoke('quit_guard', { path, dutch: this.i18n.lang() === 'nl' }).catch(() => {});
    });
    this.tauri.listen<Pending>('quit-requested', (event) => this.ask(event.payload)).catch(() => {});
  }

  private ask(p: Pending): void {
    const t = this.i18n.t;
    const d = this.dialogs;
    const items: Check[] = [];
    for (const u of p.unpushed) {
      items.push(['warn', t(u.count === 1 ? '1 commit on {branch} is not pushed' : '{n} commits on {branch} are not pushed', { n: u.count, branch: u.branch })]);
    }
    if (p.changes) items.push(['warn', t(p.changes === 1 ? '1 file has local changes' : '{n} files have local changes', { n: p.changes })]);
    d.open(t('Close Tak?'), () => ({
      body: [
        d.p(`${baseName(p.path)} · ${p.path}`, 'mono small'),
        d.p(t('This work exists only on this computer:'), ''),
        { k: 'checks', items },
        p.session ? d.p(t('Windows is waiting to sign out or shut down. Choose Cancel there to keep working; Tak stays open.'), 'small warn-text') : null,
        d.p(t('You can turn this warning off in Settings.'), 'small muted'),
      ],
      buttons: [
        d.button(t('Keep Tak open'), () => {
          d.close();
          this.tauri.invoke('quit_cancel').catch(() => {});
        }, 'primary'),
        d.button(t('Close anyway'), () => this.tauri.invoke('quit_now').catch(() => {}), 'danger'),
      ],
    }));
  }
}

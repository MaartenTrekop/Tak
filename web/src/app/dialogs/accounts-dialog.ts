import { Component, ElementRef, Injectable, inject, signal, viewChild } from '@angular/core';

import { I18n } from '../core/i18n';
import { Render } from '../core/render';
import { Tauri } from '../core/tauri';
import { Account } from '../core/types';
import { Ui } from '../core/ui';
import { Workspace } from '../core/workspace';
import { providerName } from '../shared/format';
import { Icon } from '../shared/icon';
import { OutsideClose } from '../shared/outside-close';

/// Accounts beheren: toevoegen, wijzigen en verwijderen.
@Injectable({ providedIn: 'root' })
export class AccountsDialogService {
  private readonly tauri = inject(Tauri);
  private readonly i18n = inject(I18n);
  private readonly ui = inject(Ui);
  private readonly workspace = inject(Workspace);

  readonly list = signal<Account[]>([]);
  readonly note = signal('');
  /// Een account om in het formulier te zetten.
  readonly fill = signal<{ account: Account; n: number } | null>(null);

  async open(): Promise<void> {
    this.ui.closeMenu();
    this.note.set('');
    await this.load();
    (document.getElementById('acc-dialog') as HTMLDialogElement).showModal();
  }

  async load(): Promise<void> {
    try {
      this.list.set(await this.tauri.invoke<Account[]>('list_accounts'));
    } catch (e) {
      this.list.set([]);
      this.note.set(this.i18n.noticeText(e));
    }
  }

  private async afterChange(): Promise<void> {
    await this.load();
    await this.workspace.loadAccounts();
    await this.workspace.refresh();
  }

  async remove(id: string): Promise<void> {
    try {
      await this.tauri.invoke('remove_account', { id });
      this.note.set(this.i18n.t('Account {id} was removed.', { id }));
      await this.afterChange();
    } catch (e) {
      this.note.set(this.i18n.noticeText(e));
    }
  }

  /// Slaat op; geeft true als het lukte (dan gaat het formulier leeg).
  async save(account: Account): Promise<boolean> {
    const t = this.i18n.t;
    try {
      const warnings = await this.tauri.invoke<unknown[]>('save_account', { account });
      this.note.set(warnings.length
        ? t('Saved. Note: {warnings}', { warnings: warnings.map(this.i18n.noticeText).join(' ') })
        : t('Account {id} was saved.', { id: account.id.trim() }));
      await this.afterChange();
      return true;
    } catch (e) {
      this.note.set(this.i18n.noticeText(e));
      return false;
    }
  }
}

@Component({
  selector: 'tak-accounts-dialog',
  imports: [Icon, OutsideClose],
  host: { style: 'display: contents' },
  template: `
    <dialog id="acc-dialog" aria-labelledby="acc-dialog-title">
      <div class="dialog-head">
        <h2 id="acc-dialog-title">{{ t('Accounts') }}</h2>
        <button type="button" id="acc-dialog-close" class="btn icon" [attr.aria-label]="t('Close')" (click)="close()"><svg takIcon="x" [size]="14"></svg></button>
      </div>
      <p class="small muted">{{ t('An account holds no passwords or tokens. Only who you are and which key belongs to it.') }}</p>
      <div id="acc-existing" class="menu-list">
        @for (a of svc.list(); track a.id) {
          <div class="item">
            <span [attr.class]="'dot ' + (a.provider)" aria-hidden="true"></span>
            <span class="col">
              <span class="strong">{{ a.id }} · {{ provider(a.provider) }}</span>
              <span class="small muted">{{ a.name }} &lt;{{ a.email }}&gt;{{ a.sshKey ? ' · ' + t('key: {key}', { key: a.sshKey }) : '' }}</span>
            </span>
            <button type="button" class="btn" (click)="fillForm(a)">{{ t('Change') }}</button>
            <button type="button" class="btn icon" [attr.aria-label]="t('Remove account {id}', { id: a.id })" [title]="t('Remove account {id}', { id: a.id })" (click)="svc.remove(a.id)"><svg takIcon="trash"></svg></button>
          </div>
        } @empty {
          <div class="empty">{{ t('No accounts yet.') }}</div>
        }
      </div>
      <form #form id="acc-form" class="form" (submit)="save($event)">
        <h3>{{ t('Add or change an account') }}</h3>
        <div class="fields">
          <div class="field"><label for="f-id">{{ t('Short name') }}</label><input #id id="f-id" type="text" placeholder="work" autocomplete="off" required></div>
          <div class="field"><label for="f-provider">{{ t('Provider') }}</label>
            <select #prov id="f-provider"><option value="github">GitHub</option><option value="azure">Azure DevOps</option><option value="other">{{ t('Other') }}</option></select></div>
          <div class="field"><label for="f-name">{{ t('Name in commits') }}</label><input #name id="f-name" type="text" autocomplete="off" required></div>
          <div class="field"><label for="f-email">{{ t('Email in commits') }}</label><input #email id="f-email" type="email" autocomplete="off" required></div>
          <div class="field wide"><label for="f-key">{{ t('Path to SSH key (optional)') }}</label><input #key id="f-key" type="text" class="mono" placeholder="C:\\Users\\you\\.ssh\\id_rsa_work" autocomplete="off"></div>
          <div class="field wide"><label for="f-user">{{ t('Username for HTTPS (optional)') }}</label><input #user id="f-user" type="text" autocomplete="off"></div>
        </div>
        <div id="acc-form-note" class="small" role="status" [textContent]="svc.note()"></div>
        <div class="row">
          <button type="submit" class="btn primary">{{ t('Save') }}</button>
        </div>
      </form>
    </dialog>
  `,
})
export class AccountsDialog {
  protected readonly svc = inject(AccountsDialogService);
  private readonly render = inject(Render);
  protected readonly t = inject(I18n).t;

  private readonly form = viewChild.required<ElementRef<HTMLFormElement>>('form');
  private readonly id = viewChild.required<ElementRef<HTMLInputElement>>('id');
  private readonly provider_ = viewChild.required<ElementRef<HTMLSelectElement>>('prov');
  private readonly name = viewChild.required<ElementRef<HTMLInputElement>>('name');
  private readonly email = viewChild.required<ElementRef<HTMLInputElement>>('email');
  private readonly key = viewChild.required<ElementRef<HTMLInputElement>>('key');
  private readonly user = viewChild.required<ElementRef<HTMLInputElement>>('user');

  protected provider(p: string): string {
    return providerName(p, this.t);
  }

  protected close(): void {
    (document.getElementById('acc-dialog') as HTMLDialogElement).close();
  }

  protected fillForm(a: Account): void {
    this.id().nativeElement.value = a.id;
    this.provider_().nativeElement.value = a.provider;
    this.name().nativeElement.value = a.name;
    this.email().nativeElement.value = a.email;
    this.key().nativeElement.value = a.sshKey || '';
    this.user().nativeElement.value = a.username || '';
    this.render.focus(this.name().nativeElement);
  }

  protected async save(event: Event): Promise<void> {
    event.preventDefault();
    const account: Account = {
      id: this.id().nativeElement.value, provider: this.provider_().nativeElement.value as Account['provider'],
      name: this.name().nativeElement.value, email: this.email().nativeElement.value,
      sshKey: this.key().nativeElement.value || null, username: this.user().nativeElement.value || null,
    };
    if (await this.svc.save(account)) this.form().nativeElement.reset();
  }
}

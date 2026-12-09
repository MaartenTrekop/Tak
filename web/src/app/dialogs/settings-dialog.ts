import { Component, inject } from '@angular/core';

import { I18n } from '../core/i18n';
import { FEATURES, Feature, Store } from '../core/store';
import { Work } from '../core/work';
import { Icon } from '../shared/icon';
import { OutsideClose } from '../shared/outside-close';

const FEATURE_TEXT: Record<Feature, [string, string]> = {
  terminal: ['Terminal', 'A shell inside Tak to run git commands yourself.'],
  pipelines: ['Pipelines', 'Watch and start GitHub Actions. When off, Tak does not contact GitHub for runs.'],
  pulls: ['Pull requests', 'Your pull requests on Azure DevOps. When off, Tak does not ask Azure DevOps for them.'],
  rules: ['Rules', 'Automatic branch rules. When off, rules no longer run after fetching; they stay saved.'],
  amend: ['Amend the last commit', 'The tick under the commit message that adds to the last commit.'],
};

@Component({
  selector: 'tak-settings-dialog',
  imports: [Icon, OutsideClose],
  host: { style: 'display: contents' },
  template: `
    <dialog id="settings-dialog" aria-labelledby="settings-title">
      <div class="dialog-head">
        <h2 id="settings-title">{{ t('Settings') }}</h2>
        <button type="button" id="settings-close" class="btn icon" [attr.aria-label]="t('Close')" (click)="close()"><svg takIcon="x" [size]="14"></svg></button>
      </div>
      <div class="fields">
        <div class="field"><label for="s-lang">{{ t('Language') }}</label>
          <select id="s-lang" (change)="work.setLanguage($any($event.target).value)">
            <option value="en" [selected]="i18n.lang() === 'en'">English</option><option value="nl" [selected]="i18n.lang() === 'nl'">Nederlands</option>
          </select></div>
        <div class="field"><label for="s-autofetch">{{ t('Fetch automatically') }}</label>
          <select id="s-autofetch" (change)="work.setAutoFetch(+$any($event.target).value || 0)">
            @for (m of [0, 5, 15, 30]; track m) {
              <option [value]="'' + m" [selected]="store.autoFetch() === m">{{ m ? t('Every {m} minutes'.replace('{m}', '' + m)) : t('Off') }}</option>
            }
          </select></div>
        <div class="field"><label for="s-quit">{{ t('When closing Tak') }}</label>
          <select id="s-quit" (change)="work.setQuitWarn($any($event.target).value === 'warn')">
            <option value="warn" [selected]="store.quitWarn()">{{ t('Warn about work that is not committed or pushed') }}</option><option value="close" [selected]="!store.quitWarn()">{{ t('Just close') }}</option>
          </select></div>
        <div class="field"><label for="s-conflicts">{{ t('Resolving conflicts') }}</label>
          <select id="s-conflicts" (change)="work.setConflictView($any($event.target).value === 'two' ? 'two' : 'three')">
            <option value="three" [selected]="store.conflictView() === 'three'">{{ t('Three-way: A, B and C (like KDiff3)') }}</option><option value="two" [selected]="store.conflictView() === 'two'">{{ t('Two sides next to each other') }}</option>
          </select></div>
        <div class="field"><label for="s-theme">{{ t('Theme') }}</label>
          <select id="s-theme" (change)="work.setTheme($any($event.target).value === 'light')">
            <option value="dark" [selected]="!store.light()">{{ t('Dark') }}</option><option value="light" [selected]="store.light()">{{ t('Light') }}</option>
          </select></div>
      </div>
      <fieldset class="features">
        <legend class="strong">{{ t('Extra features') }}</legend>
        <p class="small muted">{{ t('Turn off what you do not use. It disappears from the menu; nothing in your repositories changes.') }}</p>
        @for (name of features; track name) {
          <label class="check top"><input type="checkbox" [id]="'s-feat-' + name" [checked]="store.feat(name)" (change)="work.setFeature(name, $any($event.target).checked)"><span class="col tight"><span>{{ t(text[name][0]) }}</span><span class="small muted">{{ t(text[name][1]) }}</span></span></label>
        }
      </fieldset>
      <p class="small muted">{{ t('Changes apply immediately and are remembered on this computer.') }}</p>
    </dialog>
  `,
})
export class SettingsDialog {
  protected readonly store = inject(Store);
  protected readonly work = inject(Work);
  protected readonly i18n = inject(I18n);
  protected readonly t = this.i18n.t;
  protected readonly features = FEATURES;
  protected readonly text = FEATURE_TEXT;

  protected close(): void {
    (document.getElementById('settings-dialog') as HTMLDialogElement).close();
  }
}

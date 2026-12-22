import { Injectable, inject, signal } from '@angular/core';

import { PLATFORM } from '../shared/shortcuts';
import { Prefs } from './prefs';
import { FIELDS_NL, NL, NOTICES } from './text';

export type Lang = 'en' | 'nl';
export type Vars = Record<string, unknown>;

/// An error or warning from the Rust side: a fixed code, the English text and the variable part.
export interface Notice {
  code: string;
  message?: string;
  arg?: string | null;
}

export function fill(text: string, vars?: Vars): string {
  return vars ? text.replace(/\{(\w+)\}/g, (all, key: string) => (key in vars ? String(vars[key]) : all)) : text;
}

/// Only Windows calls it the Recycle Bin. Dutch has one word for all systems.
const forSystem = (text: string): string => (PLATFORM === 'windows' ? text : text.replace(/Recycle Bin/g, 'Trash'));

/// Language as in the first version: the English text is the key, Dutch is a translation,
/// and switching takes effect immediately. If a component reads `t()` in its template, it
/// re-renders as soon as the language changes.
@Injectable({ providedIn: 'root' })
export class I18n {
  private readonly prefs = inject(Prefs);
  readonly lang = signal<Lang>(this.prefs.get<string>('tak.lang', 'en') === 'nl' ? 'nl' : 'en');

  /// Translates an English text into the chosen language and fills in the {placeholders}.
  t = (english: string, vars?: Vars): string =>
    fill(this.lang() === 'nl' ? NL[english] || english : forSystem(english), vars);

  /// Turns an error or warning from the Rust side into a sentence in the chosen language.
  noticeText = (n: unknown): string => {
    if (n == null) return '';
    if (typeof n !== 'object') return String(n);
    const notice = n as Notice;
    const lang = this.lang();
    const template = NOTICES[lang][notice.code];
    if (!template) return notice.message || String(n);
    const arg = lang === 'nl' && notice.arg && FIELDS_NL[notice.arg] ? FIELDS_NL[notice.arg] : notice.arg;
    return fill(forSystem(template), { arg: arg == null ? '' : arg });
  };

  plural = (n: number, one: string, many: string): string => `${n} ${this.t(n === 1 ? one : many)}`;

  setLang(lang: Lang): void {
    this.lang.set(lang);
    this.prefs.set('tak.lang', lang);
    document.documentElement.lang = lang;
  }
}

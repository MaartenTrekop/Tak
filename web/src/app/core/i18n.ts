import { Injectable, inject, signal } from '@angular/core';

import { Prefs } from './prefs';
import { FIELDS_NL, NL, NOTICES } from './text';

export type Lang = 'en' | 'nl';
export type Vars = Record<string, unknown>;

/// Een fout of waarschuwing van de Rust-kant: een vaste code, de Engelse tekst en het veranderlijke deel.
export interface Notice {
  code: string;
  message?: string;
  arg?: string | null;
}

export function fill(text: string, vars?: Vars): string {
  return vars ? text.replace(/\{(\w+)\}/g, (all, key: string) => (key in vars ? String(vars[key]) : all)) : text;
}

/// Taal zoals in de eerste versie: de Engelse tekst is de sleutel, Nederlands is een vertaling,
/// en wisselen werkt meteen. Leest een component `t()` in zijn template, dan tekent hij
/// opnieuw zodra de taal verandert.
@Injectable({ providedIn: 'root' })
export class I18n {
  private readonly prefs = inject(Prefs);
  readonly lang = signal<Lang>(this.prefs.get<string>('tak.lang', 'en') === 'nl' ? 'nl' : 'en');

  /// Vertaalt een Engelse tekst naar de gekozen taal en vult de {plekken} in.
  t = (english: string, vars?: Vars): string =>
    fill(this.lang() === 'nl' ? NL[english] || english : english, vars);

  /// Maakt van een fout of waarschuwing van de Rust-kant een zin in de gekozen taal.
  noticeText = (n: unknown): string => {
    if (n == null) return '';
    if (typeof n !== 'object') return String(n);
    const notice = n as Notice;
    const lang = this.lang();
    const template = NOTICES[lang][notice.code];
    if (!template) return notice.message || String(n);
    const arg = lang === 'nl' && notice.arg && FIELDS_NL[notice.arg] ? FIELDS_NL[notice.arg] : notice.arg;
    return fill(template, { arg: arg == null ? '' : arg });
  };

  plural = (n: number, one: string, many: string): string => `${n} ${this.t(n === 1 ? one : many)}`;

  setLang(lang: Lang): void {
    this.lang.set(lang);
    this.prefs.set('tak.lang', lang);
    document.documentElement.lang = lang;
  }
}

import { Branch } from '../core/types';

export const KIND: Record<string, string> = {
  added: 'New', modified: 'Modified', deleted: 'Deleted', renamed: 'Renamed',
  copied: 'Copied', typechanged: 'Type changed', untracked: 'New',
};

export function providerName(p: string, t: (s: string) => string): string {
  return p === 'github' ? 'GitHub' : p === 'azure' ? 'Azure DevOps' : t('Other');
}

export function baseName(path: string): string {
  const parts = String(path).split(/[\\/]/).filter(Boolean);
  return parts.length ? parts[parts.length - 1] : String(path);
}

/// Today's time as hour:minute, otherwise the date (with the year if it is not this year).
export function when(seconds: number | null | undefined, lang: string): string {
  if (!seconds) return '';
  const locale = lang === 'nl' ? 'nl-NL' : 'en-GB';
  const date = new Date(seconds * 1000);
  const now = new Date();
  if (date.toDateString() === now.toDateString()) {
    return date.toLocaleTimeString(locale, { hour: '2-digit', minute: '2-digit' });
  }
  const options: Intl.DateTimeFormatOptions = { day: 'numeric', month: 'short' };
  if (date.getFullYear() !== now.getFullYear()) options.year = 'numeric';
  return date.toLocaleDateString(locale, options);
}

// Name without the remote in front: 'origin/feature/x' becomes 'feature/x'.
export const shortName = (b: Branch): string => (b.remote ? b.name.slice(b.name.indexOf('/') + 1) : b.name);
export const remoteOf = (b: Branch): string => b.name.slice(0, b.name.indexOf('/'));

export const LANE_COLORS = ['var(--blue)', 'var(--orange)', 'var(--ok)', 'var(--violet)', 'var(--warn)', 'var(--muted)'];
export const ROW = 36;
export const laneX = (lane: number): number => 12 + lane * 16;
export const laneColor = (lane: number): string => LANE_COLORS[lane % LANE_COLORS.length];

/// Is the focus in a place where you type text? Then '?' is just a question mark.
export function typing(target: EventTarget | null): boolean {
  const el = target as HTMLElement | null;
  return !!el && (/^(INPUT|TEXTAREA|SELECT)$/.test(el.tagName) || el.isContentEditable);
}

/// A ticket number from the branch name, such as ABC-123 in "feature/team/ABC-123-something".
export function ticketOf(branch: string | null | undefined): string | null {
  const m = /(?:^|\/)([A-Za-z][A-Za-z0-9]{1,9}-\d+)(?=$|[-_./])/.exec(branch || '');
  if (!m || /^(release|hotfix|version|v|rc)-/i.test(m[1])) return null;
  return m[1];
}

/// How a branch relates to its upstream, in words.
export function trackingText(b: Branch, t: (s: string, v?: Record<string, unknown>) => string): string {
  if (b.remote) return t('Remote');
  if (b.tracking === 'none') return t('No upstream');
  if (b.tracking === 'gone') return t('Upstream gone');
  if (!b.ahead && !b.behind) return t('Up to date with upstream');
  const parts: string[] = [];
  if (b.ahead) parts.push(t('{n} ahead', { n: b.ahead }));
  if (b.behind) parts.push(t('{n} behind', { n: b.behind }));
  return parts.join(' · ');
}

export function branchMeta(b: Branch, t: (s: string, v?: Record<string, unknown>) => string): string {
  return (b.isHead ? `${t('Current')} · ` : '') + trackingText(b, t);
}

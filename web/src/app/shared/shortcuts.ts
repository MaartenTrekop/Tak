export const PLATFORM: 'mac' | 'windows' | 'linux' = (() => {
  const nav = window.navigator as Navigator & { userAgentData?: { platform?: string } };
  const name = ((nav.userAgentData && nav.userAgentData.platform) || nav.platform || '').toLowerCase();
  if (name.includes('mac')) return 'mac';
  if (name.includes('win')) return 'windows';
  return 'linux';
})();

export interface ShortcutRow {
  section?: string;
  id?: string;
  action?: string;
  pc?: string[];
  mac?: string[];
  mouse?: string;
}

// Keys per system. Windows and Linux are the same; macOS uses Command and symbols.
const PC = (...keys: string[]) => ({ pc: keys, mac: keys.map((k) => ({ Ctrl: '⌘', Shift: '⇧' } as Record<string, string>)[k] || k) });

export const SHORTCUTS: ShortcutRow[] = [
  { section: 'Everywhere' },
  { id: 'find', action: 'Find a remote branch', ...PC('Ctrl', 'K') },
  { id: 'search', action: 'Search the history', ...PC('Ctrl', 'F') },
  { id: 'fetch', action: 'Fetch all remotes', ...PC('Ctrl', 'Shift', 'F') },
  { id: 'pull', action: 'Pull the current branch', ...PC('Ctrl', 'Shift', 'P') },
  { id: 'branch', action: 'New branch', ...PC('Ctrl', 'B') },
  { id: 'vscode', action: 'Open the repository in VS Code', ...PC('Ctrl', 'Shift', 'E') },
  { id: 'sidebar', action: 'Minimise or expand the sidebar', ...PC('Ctrl', '\\') },
  { id: 'stash', action: 'Put changes aside', ...PC('Ctrl', 'Shift', 'S') },
  { action: 'Move a commit while cleaning up commits', pc: ['Alt', '↑ / ↓'], mac: ['⌥', '↑ / ↓'] },
  { id: 'help', action: 'Show keyboard shortcuts', ...PC('?') },
  { id: 'back', action: 'Back to the previous page', pc: ['Alt', '←'], mac: ['⌘', '['] },
  { id: 'forward', action: 'Forward again', pc: ['Alt', '→'], mac: ['⌘', ']'] },
  { action: 'Back or forward with the mouse', mouse: 'mouse back and forward buttons' },
  { action: 'More actions on a branch, commit, file or stash', mouse: 'right-click, or the menu key' },
  { action: 'Close a menu or window', ...PC('Esc') },
  { section: 'In the search window' },
  { action: 'Choose a branch', ...PC('↑', '↓') },
  { action: 'Check out the chosen branch', ...PC('Enter') },
  { section: 'On the edge of the branch list' },
  { action: 'Narrower or wider', ...PC('←', '→') },
  { action: 'Narrowest or widest', ...PC('Home', 'End') },
  { action: 'Back to the standard width', mouse: 'double-click' },
];

/// The keys of a shortcut as text, for a button or tooltip.
export function keyText(id: string, system: string = PLATFORM): string {
  const row = SHORTCUTS.find((s) => s.id === id)!;
  const keys = (system === 'mac' ? row.mac : row.pc) || [];
  return system === 'mac' ? keys.join('') : keys.join('+');
}

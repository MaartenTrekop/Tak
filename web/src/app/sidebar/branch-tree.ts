import { Branch } from '../core/types';
import { shortName } from '../shared/format';

export type TreeNode =
  | { kind: 'branch'; branch: Branch; label: string }
  | { kind: 'folder'; key: string; name: string; path: string; count: number; closed: boolean; pinned: boolean; pinnable: boolean; scope: string; closedByDefault: boolean; kids: TreeNode[] }
  | { kind: 'pinned'; kids: TreeNode[] };

interface Dir {
  name: string;
  path: string;
  dirs: Map<string, Dir>;
  leaves: { branch: Branch; label: string }[];
  count: number;
}

export interface TreeOptions {
  pins: string[];
  pinDirs: string[];
  isClosed: (key: string, byDefault?: boolean) => boolean;
}

/// Builds a tree from the parts of the name between the slashes:
/// 'feature/team/x' goes into the group 'feature', and within it into 'team'.
/// `strip` is the number of characters to remove from the path (for a pinned group).
function branchTree(list: Branch[], strip = 0): Dir {
  const root: Dir = { name: '', path: '', dirs: new Map(), leaves: [], count: 0 };
  for (const b of list) {
    const parts = shortName(b).slice(strip).split('/');
    let node = root;
    node.count += 1;
    parts.slice(0, -1).forEach((part, i) => {
      if (!node.dirs.has(part)) {
        node.dirs.set(part, { name: part, path: shortName(b).slice(0, strip) + parts.slice(0, i + 1).join('/'), dirs: new Map(), leaves: [], count: 0 });
      }
      node = node.dirs.get(part)!;
      node.count += 1;
    });
    node.leaves.push({ branch: b, label: parts[parts.length - 1] });
  }
  return root;
}

/// The contents of a group: first the subgroups, then the branches.
/// A group with only one branch does not become a group; that branch is shown with its path.
function treeKids(node: Dir, scope: string, closedByDefault: boolean, o: TreeOptions): TreeNode[] {
  const out: TreeNode[] = [];
  const loose = [...node.leaves];
  for (const dir of [...node.dirs.values()].sort((a, b) => a.name.localeCompare(b.name))) {
    if (dir.count === 1) {
      let only = dir;
      let label = dir.name;
      while (!only.leaves.length) {
        only = [...only.dirs.values()][0];
        label += `/${only.name}`;
      }
      loose.push({ branch: only.leaves[0].branch, label: `${label}/${only.leaves[0].label}` });
    } else out.push(folder(dir, scope, closedByDefault, o));
  }
  loose.sort((a, b) => a.label.localeCompare(b.label));
  return [...out, ...loose.map((leaf) => ({ kind: 'branch' as const, branch: leaf.branch, label: leaf.label }))];
}

function folder(dir: Dir, scope: string, closedByDefault: boolean, o: TreeOptions): TreeNode {
  const key = `${scope}:${dir.path}`;
  const closed = o.isClosed(key, closedByDefault);
  return {
    kind: 'folder', key, name: dir.name, path: dir.path, count: dir.count, closed, scope, closedByDefault, pinnable: true,
    pinned: o.pinDirs.includes(`${scope}|${dir.path}`),
    kids: closed ? [] : treeKids(dir, scope, closedByDefault, o),
  };
}

/// The contents of one section (local, or one remote). What is pinned in this section
/// is at the top of the section; below it the rest as a tree.
export function sectionKids(list: Branch[], scope: string, closedByDefault: boolean, o: TreeOptions): TreeNode[] {
  const dirs = o.pinDirs
    .filter((k) => k.startsWith(`${scope}|`))
    .map((k) => k.slice(scope.length + 1))
    .sort((a, b) => a.localeCompare(b));
  const rows = list.filter((b) => o.pins.includes(b.name)).sort((a, b) => shortName(a).localeCompare(shortName(b)));
  const free = list.filter((b) => !o.pins.includes(b.name));
  // A branch belongs to the longest pinned group it falls into.
  const owner = (b: Branch) => dirs.filter((d) => shortName(b).startsWith(`${d}/`)).sort((a, b) => b.length - a.length)[0];
  const top: TreeNode[] = [
    ...dirs.map((d) => {
      const tree = branchTree(free.filter((b) => owner(b) === d), d.length + 1);
      return folder({ name: d, path: d, dirs: tree.dirs, leaves: tree.leaves, count: tree.count }, scope, false, o);
    }),
    ...rows.map((b) => ({ kind: 'branch' as const, branch: b, label: shortName(b) })),
  ];
  const rest = treeKids(branchTree(free.filter((b) => !owner(b))), scope, closedByDefault, o);
  return top.length ? [{ kind: 'pinned', kids: top }, ...rest] : rest;
}

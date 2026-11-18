import { Component, computed, input } from '@angular/core';

/// Lijnen per icoon. 'c:x,y,r' is een cirkel, de rest is een pad.
export const ICONS = {
  down: ['M6 9l6 6 6-6'],
  right: ['M9 6l6 6-6 6'],
  left: ['M15 6l-6 6 6 6'],
  up: ['M6 15l6-6 6 6'],
  check: ['M5 12.5l4.5 4.5L19 7'],
  warn: ['M12 3l10 18H2z', 'M12 10v5', 'M12 18h.01'],
  okCircle: ['c:12,12,9', 'M8 12.5l3 3 5-6'],
  info: ['c:12,12,9', 'M12 11v6', 'M12 7.5h.01'],
  pin: ['M9 4h6l-1 6 3 3v2H7v-2l3-3z', 'M12 15v5'],
  sun: ['c:12,12,4', 'M12 2v2', 'M12 20v2', 'M2 12h2', 'M20 12h2', 'M5 5l1.5 1.5', 'M17.5 17.5L19 19', 'M5 19l1.5-1.5', 'M17.5 6.5L19 5'],
  moon: ['M20 14.5A8 8 0 0 1 9.5 4a8 8 0 1 0 10.5 10.5z'],
  trash: ['M4 7h16', 'M9 7V4h6v3', 'M6 7l1 13h10l1-13'],
  search: ['c:11,11,6.5', 'M16 16l4.5 4.5'],
  clock: ['c:12,12,9', 'M12 7v5l3 2'],
  copy: ['M9 9h11v11H9z', 'M5 15H4V4h11v1'],
  x: ['M6 6l12 12', 'M18 6L6 18'],
  undo: ['M9 14L4 9l5-5', 'M4 9h10.5a5.5 5.5 0 0 1 0 11H11'],
  branch: ['c:6,6,2.5', 'c:6,18,2.5', 'c:18,8,2.5', 'M6 8.5v7', 'M18 10.5c0 4-6 3-11 6'],
  more: ['c:5,12,1', 'c:12,12,1', 'c:19,12,1'],
  plus: ['M12 5v14', 'M5 12h14'],
  stash: ['M4 8h16v12H4z', 'M2 4h20v4H2z', 'M10 12h4'],
  grip: ['c:9,6,1', 'c:15,6,1', 'c:9,12,1', 'c:15,12,1', 'c:9,18,1', 'c:15,18,1'],
} as const;

export type IconName = keyof typeof ICONS;

interface Shape {
  circle: boolean;
  d: string;
  cx: string;
  cy: string;
  r: string;
}

/// `<svg takIcon="check" [size]="14">`: een icoon met lijnen in de tekstkleur.
@Component({
  selector: 'svg[takIcon]',
  host: {
    'aria-hidden': 'true',
    '[attr.width]': 'size()',
    '[attr.height]': 'size()',
    viewBox: '0 0 24 24',
    '[attr.fill]': 'fill()',
    stroke: 'currentColor',
    '[attr.stroke-width]': 'strokeWidth()',
    'stroke-linecap': 'round',
    'stroke-linejoin': 'round',
  },
  template: `@for (s of shapes(); track $index) {
    @if (s.circle) {<svg:circle [attr.cx]="s.cx" [attr.cy]="s.cy" [attr.r]="s.r" />} @else {<svg:path [attr.d]="s.d" />}
  }`,
})
export class Icon {
  readonly takIcon = input.required<IconName | readonly string[]>();
  readonly size = input(16);
  readonly fill = input('none');
  readonly strokeWidth = input(2);

  protected readonly shapes = computed<Shape[]>(() => {
    const name = this.takIcon();
    const paths: readonly string[] = typeof name === 'string' ? ICONS[name as IconName] : name;
    return paths.map((d) => {
      if (d.startsWith('c:')) {
        const [cx, cy, r] = d.slice(2).split(',');
        return { circle: true, d: '', cx, cy, r };
      }
      return { circle: false, d, cx: '', cy: '', r: '' };
    });
  });
}

import { Directive, ElementRef, inject } from '@angular/core';

/// Een venster sluit ook met een klik ernaast. Alleen als zowel het indrukken als het
/// loslaten naast het venster gebeurt, zodat tekst selecteren en buiten loslaten het
/// venster niet sluit.
@Directive({
  selector: 'dialog',
  host: {
    '(pointerdown)': 'down($event)',
    '(click)': 'click($event)',
  },
})
export class OutsideClose {
  private readonly el = inject<ElementRef<HTMLDialogElement>>(ElementRef).nativeElement;
  private downOutside = false;

  private outside(e: MouseEvent): boolean {
    if (e.target !== this.el) return false;
    const r = this.el.getBoundingClientRect();
    return e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom;
  }

  protected down(e: PointerEvent): void {
    this.downOutside = this.outside(e);
  }

  protected click(e: MouseEvent): void {
    if (this.downOutside && this.outside(e) && this.el.hasAttribute('open')) this.el.close();
    this.downOutside = false;
  }
}

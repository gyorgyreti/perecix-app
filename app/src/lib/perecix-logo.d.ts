export type PerecixStatus = "default" | "ok" | "offline" | "loading" | "updating" | "warning" | "error" | "paused";

/** An app's mark, drawn in 200 by 200: its line with a gap for the dot, the whole line, the pieces that close the gap,
    and where the dot is at rest and for a status. */
export interface LogoShape { line: string; whole: string; gap: string[]; dot: [number, number]; status: [number, number] }

export class PerecixLogo extends HTMLElement {
  variant: "logo" | "mark" | "home" | "safe" | "notes";
  status: PerecixStatus;
  theme: "auto" | "light" | "dark";
  intro: boolean;
  /** Plays the intro from the start. */
  replay(): void;
  /** Adds one more app's mark. */
  static add(name: string, shape: LogoShape): void;
  static has(name: string): boolean;
}

declare global {
  interface HTMLElementTagNameMap { "perecix-logo": PerecixLogo }
  interface HTMLElementEventMap { introend: CustomEvent<void> }
}

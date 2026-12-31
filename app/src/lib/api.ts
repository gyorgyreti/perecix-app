import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { Language } from './messages';
import type { LogoShape } from './perecix-logo.js';

export type Reason = 'guide' | 'no-release' | 'apple-silicon' | 'system' | 'processor';
export type Failure =
  | 'offline' | 'server' | 'not-yet' | 'signature' | 'permission' | 'declined' | 'running' | 'old-system' | 'misplaced'
  | 'install' | 'uninstall' | 'not-installed' | 'unavailable' | 'busy';

export interface AppView {
  id: string;
  kind: 'app' | 'guide' | 'self';
  about: Partial<Record<Language, string>>;
  targets: string[];
  /** The drawing of its mark, for an app newer than this program. */
  logo: LogoShape | null;
  unavailable: Reason | null;
  installed: string | null;
  latest: string | null;
  update: boolean;
  error: Failure | null;
}

export interface Settings {
  language: 'auto' | 'hu' | 'en';
  theme: 'auto' | 'light' | 'dark';
  /** Tell about updates in the background. null: not asked yet. */
  watch: boolean | null;
}

export interface Info extends Settings {
  os: string;
  version: string;
}

export const api = {
  apps: () => invoke<AppView[]>('apps'),
  check: () => invoke<AppView[]>('check'),
  install: (id: string) => invoke<AppView[]>('install', { id }),
  uninstall: (id: string) => invoke<AppView[]>('uninstall', { id }),
  launch: (id: string) => invoke<void>('launch', { id }),
  page: (id: string, releases = false) => invoke<void>('page', { id, releases }),
  settings: () => invoke<Info>('get_settings'),
  save: (s: Settings, hungarian: boolean) => invoke<void>('set_settings', { ...s, hungarian }),
  /** percent is null while it is being installed */
  onProgress: (f: (p: { id: string; percent: number | null }) => void) => listen<{ id: string; percent: number | null }>('progress', (e) => f(e.payload)),
  onChanged: (f: () => void) => listen('changed', f),
};

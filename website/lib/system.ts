// The systems templebash is built for, in the order they are listed.
export const SYSTEMS = ['linux', 'windows', 'macos'] as const;

export type System = (typeof SYSTEMS)[number];

export const SYSTEM_NAMES: Record<System, string> = { linux: 'Linux', windows: 'Windows', macos: 'macOS' };

export function isSystem(value: string): value is System {
  return (SYSTEMS as readonly string[]).includes(value);
}

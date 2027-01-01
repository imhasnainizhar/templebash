// The sections below the opener, in page order. Each id is also its command and its anchor.
export const SECTIONS = ['gallery', 'templates', 'agents', 'install'] as const;

export type SectionId = (typeof SECTIONS)[number];

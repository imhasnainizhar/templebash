// The scenes the page shows, in `/art` order. scripts/sync-art.mjs copies exactly these.
export const WIDE_PIECES = [
  'night-train',
  'lighthouse',
  'ringed-planet',
  'aquarium',
  'campfire',
  'rainy-city',
  'mars-base-truck',
  'forest-cabin-night-large',
  'orbiting-planets',
] as const;

export const SMALL_PIECES = ['night-train-small', 'ringed-planet-small', 'lighthouse-small'] as const;

export type PieceId = (typeof WIDE_PIECES)[number] | (typeof SMALL_PIECES)[number];

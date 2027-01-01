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

export type PieceId =
  | (typeof WIDE_PIECES)[number]
  | (typeof SMALL_PIECES)[number]
  | (typeof GALLERY_PIECES)[number]['wide' | 'small'];

// The /gallery picker: moving pieces by their library names, each with the version phones get.
export const GALLERY_PIECES = [
  { name: 'Lighthouse', wide: 'lighthouse', small: 'lighthouse-small' },
  { name: 'Aquarium', wide: 'aquarium', small: 'aquarium-small' },
  { name: 'Sleeping cat', wide: 'sleeping-cat-large', small: 'sleeping-cat-small' },
  { name: 'Night train', wide: 'night-train', small: 'night-train-small' },
  { name: 'Rocket launch', wide: 'rocket-launch-large', small: 'rocket-launch-small' },
  { name: 'Campfire', wide: 'campfire', small: 'campfire-small' },
  { name: 'Neon sign', wide: 'neon-sign-large', small: 'neon-sign-small' },
  { name: 'Cliff waterfall', wide: 'waterfall-large', small: 'waterfall-small' },
  { name: 'Fireworks', wide: 'fireworks-large', small: 'fireworks-small' },
  { name: 'Coffee', wide: 'coffee-large', small: 'coffee-small' },
  { name: 'Mars base and pickup', wide: 'mars-base-truck', small: 'mars-base-truck' },
  { name: 'Split-flap board', wide: 'split-flap-large', small: 'split-flap-small' },
  { name: 'Typewriter', wide: 'typewriter-large', small: 'typewriter-small' },
  { name: 'Ringed planet', wide: 'ringed-planet', small: 'ringed-planet-small' },
] as const;

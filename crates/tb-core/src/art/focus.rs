//! The best point of a picture: the part that stays in view when the picture is cropped to fit
//! (BH-start-46).

use serde::{Deserialize, Serialize};

use crate::geom::GridSize;
use crate::template::Crop;

/// Where the best point is, in percent of the picture from its left and from its top, so that it
/// holds for every size of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Focus {
    pub x: u8,
    pub y: u8,
}

impl Default for Focus {
    fn default() -> Self {
        Self::MIDDLE
    }
}

impl Focus {
    pub const MIDDLE: Self = Self { x: 50, y: 50 };

    pub(super) fn is_middle(&self) -> bool {
        *self == Self::MIDDLE
    }

    /// `crop` of `picture`, cut further at its sides so that at most `columns` are left, with the
    /// best point as near their middle as what `crop` left allows.
    pub fn crop(self, picture: GridSize, crop: Crop, columns: u16) -> Crop {
        let crop = crop.within(picture);
        let have = crop.of(picture).cols;
        if columns >= have {
            return crop;
        }
        let point = u32::from(picture.cols) * u32::from(self.x.min(100)) / 100;
        let point = u16::try_from(point).unwrap_or(u16::MAX);
        let left = point
            .saturating_sub(columns / 2)
            .clamp(crop.left, crop.left + have - columns);
        Crop {
            left,
            right: picture.cols - left - columns,
            ..crop
        }
    }

    /// [`Focus::crop`] from the top and the bottom, so that at most `rows` are left.
    pub fn crop_rows(self, picture: GridSize, crop: Crop, rows: u16) -> Crop {
        let turned = |c: Crop| Crop {
            left: c.top,
            top: c.left,
            right: c.bottom,
            bottom: c.right,
        };
        let point = Self {
            x: self.y,
            y: self.x,
        };
        let picture = GridSize::new(picture.rows, picture.cols);
        turned(point.crop(picture, turned(crop), rows))
    }
}

/// The best points of the built-in pictures whose subject is not in the middle, or whose lettering
/// stands above it.
const BUILT_IN_POINTS: [(&str, u8, u8); 48] = [
    ("campfire", 50, 75),
    ("campfire-small", 45, 75),
    ("coffee-large", 42, 60),
    ("coffee-small", 45, 70),
    ("daylight-desk-window", 62, 55),
    ("daylight-sunrise-coast", 70, 55),
    ("daylight-sunrise-coast-large", 70, 55),
    ("decode-small", 35, 50),
    ("forest-cabin-night", 43, 70),
    ("forest-cabin-night-large", 43, 70),
    ("forest-cabin-night-small", 48, 70),
    ("forest-campfire", 62, 65),
    ("forest-misty-ridge", 65, 40),
    ("forest-misty-ridge-large", 65, 40),
    ("forest-pine", 40, 60),
    ("forest-pines-cabin", 45, 60),
    ("forest-pines-cabin-large", 45, 60),
    ("headline-night-shift", 40, 50),
    ("lighthouse", 76, 46),
    ("lighthouse-small", 78, 46),
    ("mars-base", 40, 60),
    ("mars-base-truck", 40, 65),
    ("mars-base-truck-large", 40, 65),
    ("mars-dunes-two-moons", 20, 30),
    ("mars-dunes-two-moons-large", 20, 30),
    ("mars-planet", 38, 45),
    ("mars-rover", 45, 65),
    ("mars-windmill", 32, 45),
    ("mars-windmill-small", 38, 45),
    ("midnight-moon-mountains", 60, 25),
    ("midnight-moon-mountains-large", 60, 25),
    ("midnight-night-city", 62, 55),
    ("midnight-night-city-large", 62, 55),
    ("new-year", 50, 20),
    ("new-year-large", 50, 20),
    ("new-year-small", 50, 20),
    ("ocean-wave", 58, 35),
    ("organic-botanical-garden", 40, 55),
    ("rainy-city", 48, 65),
    ("rainy-city-small", 48, 65),
    ("rocket-liftoff", 50, 35),
    ("rocket-liftoff-large", 50, 35),
    ("rocket-liftoff-small", 50, 35),
    ("sleeping-cat-large", 40, 65),
    ("sleeping-cat-small", 55, 65),
    ("temple-lake", 60, 45),
    ("temple-lake-large", 60, 45),
    ("typewriter-large", 30, 45),
];

pub(super) fn of_built_in(id: &str) -> Focus {
    let found = BUILT_IN_POINTS.iter().find(|(name, ..)| *name == id);
    found.map_or(Focus::MIDDLE, |&(_, x, y)| Focus { x, y })
}

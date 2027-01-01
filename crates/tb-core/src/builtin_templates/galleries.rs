//! The Galleries: framed pictures with a little text. The wide sizes are hung as drawn; the medium
//! and small ones take the same pictures, fewer or closer cut.
//!
//! A framed picture's rectangle counts the frame: the picture starts two columns and one row in, and
//! is four columns and two rows smaller. A window from 100 to 111 columns brings the places of the
//! wide size closer together and leaves the pictures as large, so there are gaps to take that up.

use crate::art;
use crate::color::ColorRole;
use crate::template::{
    ArtFrame, ArtSize, ArtSource, BoxLine, Crop, Field, Piece, PieceKind, Template, TextAlign,
    TextBox,
};

use super::{
    aligned, crop, headed, line, picture, placed, sized, text_at, text_lines, trimmed, up_to,
};

/// `piece` in a thin frame with `title` in it.
fn framed(mut piece: Piece, title: &str, title_color: ColorRole) -> Piece {
    if let PieceKind::Art { frame, .. } = &mut piece.kind {
        *frame = Some(ArtFrame {
            title: title.into(),
            title_color,
            ..ArtFrame::default()
        });
    }
    piece
}

/// `piece` as a picture of its drawing's size, which shrinks in proportion where the window is too
/// narrow for it: the medium sizes are drawn for 76 columns and serve from 60.
fn shrinks(mut piece: Piece) -> Piece {
    if let PieceKind::Art {
        source: ArtSource::Piece(id),
        size,
        ..
    } = &mut piece.kind
    {
        *size = art::find(id).map(|art| ArtSize::new(art.columns, art.rows));
    }
    piece
}

/// Text under a heading in the accent colour, as the Galleries write it.
fn accented(title: &str, lines: Vec<BoxLine>) -> TextBox {
    headed(title, ColorRole::Accent, lines)
}

/// Fixed lines of text in the dim colour.
fn dim(lines: &[&str]) -> TextBox {
    TextBox {
        value_color: ColorRole::Dim,
        ..accented("", plain_lines(lines))
    }
}

fn plain_lines(lines: &[&str]) -> Vec<BoxLine> {
    let all: Vec<(&str, &str)> = lines.iter().map(|&text| ("", text)).collect();
    text_lines(&all)
}

/// Three small pictures under a wide one, and a line of readings.
pub(super) fn filmstrip() -> Template {
    let centred = |id: &str, at, width, lines| {
        let text = TextBox {
            lines,
            ..TextBox::default()
        };
        text_at(id, at, width, aligned(TextAlign::Center, text))
    };
    let day = || vec![line("", Field::Date), line("", Field::ColorDots)];
    let system = || vec![line("", Field::Os), line("", Field::Shell)];
    let room = || vec![line("Memory", Field::Memory), line("Disk", Field::Disk)];
    let facts = || -> Vec<BoxLine> { system().into_iter().chain(room()).collect() };

    let train = |at, size, crop| {
        let art = trimmed(picture("art-2", "night-train-small", at, size), crop);
        up_to(framed(art, "02  Night train", ColorRole::Dim), size.0)
    };
    let planet = |at, size, crop| {
        let art = trimmed(picture("art-3", "ringed-planet-small", at, size), crop);
        up_to(framed(art, "03  Ringed planet", ColorRole::Dim), size.0)
    };
    let windmill = |title, at, size, crop| {
        let art = trimmed(picture("art-4", "mars-windmill-small", at, size), crop);
        // The pictures of the row keep one size in a wider window; the temple takes its width.
        up_to(framed(art, title, ColorRole::Dim), size.0)
    };
    let lake = |art: Piece| framed(art, "01  Temple lake", ColorRole::Text);
    sized(
        "gallery",
        "Gallery filmstrip",
        "A temple by a lake at night over three small framed pictures.",
        vec![
            lake(trimmed(
                picture("art", "temple-lake", (0, 0), (100, 17)),
                crop(4, 6, 4, 5),
            )),
            train((0, 18), (31, 11), crop(4, 3, 3, 0)),
            planet((35, 18), (31, 11), crop(4, 1, 3, 2)),
            windmill("04  Mars windmill", (70, 18), (30, 11), crop(2, 0, 4, 0)),
            centred("today", (0, 30), 37, day()),
            centred("system", (38, 30), 29, system()),
            centred("load", (70, 30), 30, room()),
        ],
        // The planet gives way: two small pictures fill the width.
        placed(vec![
            shrinks(lake(trimmed(
                picture("art", "temple-lake-large", (0, 0), (76, 15)),
                crop(0, 4, 0, 5),
            ))),
            shrinks(train((0, 16), (38, 11), crop(0, 3, 0, 0))),
            shrinks(windmill(
                "03  Mars windmill",
                (40, 16),
                (36, 11),
                Crop::default(),
            )),
            centred("today", (0, 28), 38, day()),
            centred("system", (40, 28), 36, facts()),
        ]),
        placed(vec![
            lake(picture("art", "temple-lake-small", (0, 0), (38, 14))),
            windmill("02  Mars windmill", (0, 15), (36, 11), Crop::default()),
            centred("today", (0, 27), 38, day()),
            centred("system", (0, 30), 38, facts()),
        ]),
    )
}

/// A rocket at full height beside a temple and a night train, with the story of the evening between
/// them.
pub(super) fn launch_night() -> Template {
    let rocket = |id, size, crop| {
        let art = trimmed(picture("art", id, (0, 0), size), crop);
        framed(art, "Lift off", ColorRole::Text)
    };
    let lake = |id, at, size, crop| {
        let art = trimmed(picture("art-2", id, at, size), crop);
        framed(art, "Temple lake", ColorRole::Dim)
    };
    let train = |id, at, size, crop| {
        let art = trimmed(picture("art-3", id, at, size), crop);
        // The temple over it takes the width of a wider window.
        up_to(framed(art, "Night train", ColorRole::Dim), size.0)
    };
    // The three parts stand one right under the other, `(x, y)` being the first.
    let story = |x: u16, y: u16, width| {
        let opening = ["The pad is lit and the lake is still."];
        let tip = text_lines(&[("Tip", "Ctrl+R finds an old command.")]);
        [
            text_at(
                "story",
                (x, y),
                width,
                accented("Launch night", plain_lines(&opening)),
            ),
            text_at(
                "train",
                (x, y + 2),
                width,
                dim(&["The last train is heading home."]),
            ),
            text_at("tip", (x, y + 3), width, accented("", tip)),
        ]
    };
    let now = |at, width| {
        let lines = vec![
            line("Memory", Field::Memory),
            line("Disk", Field::Disk),
            line("Uptime", Field::Uptime),
        ];
        text_at("now", at, width, accented("Right now", lines))
    };
    let with = |art: [Piece; 3], story: [Piece; 3], now: Piece| {
        let mut pieces = art.to_vec();
        pieces.extend(story);
        pieces.push(now);
        pieces
    };
    sized(
        "gallery-launch-night",
        "Gallery launch night",
        "A rocket lifting off beside a temple and a night train.",
        with(
            [
                rocket("rocket-liftoff", (32, 32), crop(38, 0, 38, 0)),
                lake("temple-lake", (36, 0), (68, 17), crop(29, 6, 11, 5)),
                train("night-train", (36, 23), (68, 9), crop(8, 11, 0, 4)),
            ],
            story(36, 18, 41),
            now((78, 18), 34),
        ),
        placed(with(
            [
                rocket("rocket-liftoff-large", (30, 24), crop(25, 0, 21, 0)),
                lake("temple-lake-large", (32, 0), (44, 14), crop(24, 4, 8, 6)),
                train("night-train", (0, 25), (76, 9), crop(0, 11, 0, 4)),
            ]
            .map(shrinks),
            story(32, 15, 44),
            now((32, 20), 44),
        )),
        // The rocket and the train: the temple gives way.
        placed({
            let mut pieces = vec![
                rocket("rocket-liftoff-small", (38, 14), Crop::default()),
                train("night-train-small", (0, 15), (38, 9), crop(0, 4, 0, 1)),
            ];
            pieces.extend(story(0, 25, 44));
            pieces.push(now((0, 30), 44));
            pieces
        }),
    )
}

/// Three tall pictures side by side, each with a caption under it, and one line of readings.
pub(super) fn triptych() -> Template {
    let rocket = |id, size, crop| {
        let art = trimmed(picture("art", id, (0, 0), size), crop);
        up_to(framed(art, "I.  Lift off", ColorRole::Text), size.0)
    };
    let water = |id, at, size, crop| {
        let art = trimmed(picture("art-2", id, at, size), crop);
        up_to(framed(art, "II.  Falling water", ColorRole::Text), size.0)
    };
    let mill = |at, size, crop| {
        let art = trimmed(picture("art-3", "mars-windmill", at, size), crop);
        // The three stay of one size in a wider window.
        up_to(framed(art, "III.  Red wind", ColorRole::Text), size.0)
    };
    // A caption is its first lines in the text colour and the rest, right under them, dim.
    let caption = |id: &str, at: (u16, u16), width, first: &[&str], rest: &[&str]| {
        let text = |text| aligned(TextAlign::Center, text);
        let below = (at.0, at.1 + first.len() as u16);
        let after = format!("{id}-more");
        [
            text_at(id, at, width, text(accented("", plain_lines(first)))),
            text_at(&after, below, width, text(dim(rest))),
        ]
    };
    let reading = |id: &str, at, width, lines| {
        text_at(
            id,
            at,
            width,
            aligned(TextAlign::Center, accented("", lines)),
        )
    };
    let date = || vec![line("", Field::Date)];
    let memory = || vec![line("Memory", Field::Memory)];
    let uptime = || vec![line("Uptime", Field::Uptime)];
    let with = |art: Vec<Piece>, captions: Vec<[Piece; 2]>, readings: Vec<Piece>| {
        let mut pieces = art;
        pieces.extend(captions.into_iter().flatten());
        pieces.extend(readings);
        pieces
    };
    sized(
        "gallery-triptych",
        "Gallery triptych",
        "Three tall pictures side by side, a short caption under each.",
        with(
            vec![
                rocket("rocket-liftoff-large", (33, 24), crop(23, 0, 20, 0)),
                water("waterfall-large", (37, 0), (34, 24), crop(23, 0, 19, 0)),
                mill((75, 0), (33, 24), crop(12, 0, 31, 0)),
            ],
            vec![
                caption(
                    "lift",
                    (0, 25),
                    37,
                    &["Every build starts on the ground."],
                    &["Check once, count down,", "then press Enter."],
                ),
                caption(
                    "fall",
                    (38, 25),
                    32,
                    &["Long output keeps falling."],
                    &["Send it through less", "and take your time."],
                ),
                caption(
                    "wind",
                    (75, 25),
                    34,
                    &["Two moons, one steady turbine."],
                    &["cd - takes you back", "to where you were."],
                ),
            ],
            vec![
                reading("today", (0, 29), 37, date()),
                reading("memory", (38, 29), 34, memory()),
                reading("uptime", (75, 29), 33, uptime()),
            ],
        ),
        placed(with(
            vec![
                shrinks(rocket("rocket-liftoff-large", (22, 24), crop(35, 0, 19, 0))),
                shrinks(water(
                    "waterfall-large",
                    (23, 0),
                    (25, 24),
                    crop(27, 0, 24, 0),
                )),
                shrinks(mill((49, 0), (27, 24), crop(18, 0, 31, 0))),
            ],
            vec![
                caption(
                    "lift",
                    (0, 25),
                    22,
                    &["Every build starts", "on the ground."],
                    &["Check, count down,", "then press Enter."],
                ),
                caption(
                    "fall",
                    (23, 25),
                    25,
                    &["Long output keeps", "falling."],
                    &["Send it through less", "and take your time."],
                ),
                caption(
                    "wind",
                    (49, 25),
                    27,
                    &["Two moons, one steady", "turbine."],
                    &["cd - takes you back", "to where you were."],
                ),
            ],
            vec![text_at(
                "today",
                (0, 30),
                76,
                aligned(
                    TextAlign::Center,
                    accented("", [date(), memory(), uptime()].concat()),
                ),
            )],
        )),
        // Two panels: the windmill gives way.
        placed(with(
            vec![
                rocket("rocket-liftoff-small", (21, 14), crop(8, 0, 9, 0)),
                water("waterfall-small", (21, 0), (23, 14), crop(10, 0, 5, 0)),
            ],
            vec![
                caption(
                    "lift",
                    (0, 15),
                    21,
                    &["Every build starts", "on the ground."],
                    &["Check, count down,", "then press Enter."],
                ),
                caption(
                    "fall",
                    (22, 15),
                    22,
                    &["Long output keeps", "falling."],
                    &["Send it through less", "and take your time."],
                ),
            ],
            vec![text_at(
                "today",
                (0, 20),
                44,
                aligned(
                    TextAlign::Center,
                    accented("", [date(), memory(), uptime()].concat()),
                ),
            )],
        )),
    )
}

/// Large lettering over a column of text, beside a cabin, a rocket and a lighthouse.
pub(super) fn night_shift() -> Template {
    // The lettering without the blank columns after it.
    let headline = || {
        let art = picture("art", "headline-night-shift", (0, 0), (32, 11));
        trimmed(art, crop(0, 0, 4, 0))
    };
    let cabin = |id, at, size, crop| {
        let art = trimmed(picture("art-2", id, at, size), crop);
        framed(art, "Cabin in the pines", ColorRole::Dim)
    };
    // The last line is dim, in a box of its own right under the others.
    let after = |x: u16, y: u16, width| {
        let lines = plain_lines(&[
            "The cabin light is on, the kettle",
            "is warm, and somewhere a rocket",
            "is leaving the pad. The prompt",
            "below is waiting for you.",
        ]);
        [
            text_at("after", (x, y), width, accented("After dark", lines)),
            text_at(
                "after-more",
                (x, y + 5),
                width,
                dim(&["Start small. Press Tab often."]),
            ),
        ]
    };
    let worth = |at, width| {
        let lines = text_lines(&[
            ("Tab", "finish a name"),
            ("Ctrl+R", "search your history"),
            ("Ctrl+A", "jump to the line start"),
            ("cd -", "the last folder"),
            ("ls -la", "every file"),
        ]);
        text_at("worth", at, width, accented("Worth knowing", lines))
    };
    let now = |at, width| {
        let lines = vec![
            line("", Field::Date),
            line("Memory", Field::Memory),
            line("Disk", Field::Disk),
            line("Uptime", Field::Uptime),
            line("Shell", Field::Shell),
        ];
        text_at("now", at, width, accented("Right now", lines))
    };
    let with = |art: Vec<Piece>, after: [Piece; 2], rest: Vec<Piece>| {
        let mut pieces = art;
        pieces.extend(after);
        pieces.extend(rest);
        pieces
    };
    sized(
        "gallery-night-shift",
        "Gallery night shift",
        "Large lettering and a text column beside a cabin, a rocket and a lighthouse.",
        with(
            vec![
                headline(),
                cabin(
                    "forest-pines-cabin-large",
                    (43, 0),
                    (65, 17),
                    crop(6, 5, 5, 2),
                ),
                framed(
                    trimmed(
                        picture("art-3", "rocket-liftoff-small", (43, 18), (30, 14)),
                        crop(3, 0, 5, 0),
                    ),
                    "Lift off",
                    ColorRole::Dim,
                ),
                up_to(
                    framed(
                        trimmed(
                            picture("art-4", "lighthouse-small", (76, 18), (32, 14)),
                            crop(6, 0, 0, 0),
                        ),
                        "Lighthouse",
                        ColorRole::Dim,
                    ),
                    32,
                ),
            ],
            after(0, 12, 37),
            vec![worth((0, 19), 37), now((0, 26), 37)],
        ),
        // The rocket and the lighthouse give way.
        placed(with(
            vec![
                headline(),
                cabin(
                    "forest-pines-cabin-large",
                    (0, 12),
                    (76, 16),
                    crop(0, 7, 0, 1),
                ),
            ],
            after(34, 0, 42),
            vec![now((34, 6), 42), worth((0, 28), 76)],
        )),
        // The smaller cabin, and no list of keys.
        placed(with(
            vec![
                headline(),
                cabin(
                    "forest-cabin-night-small",
                    (0, 12),
                    (38, 14),
                    Crop::default(),
                ),
            ],
            after(0, 27, 44),
            vec![now((0, 34), 44)],
        )),
    )
}

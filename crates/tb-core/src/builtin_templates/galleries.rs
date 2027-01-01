//! The Galleries: framed pictures with a little text. The wide sizes are hung as drawn; the large
//! ones take the same pictures larger, the medium and small ones fewer or closer cut.
//!
//! A framed picture's rectangle counts the frame: the picture starts two columns and one row in, and
//! is four columns and two rows smaller. A window from 100 to 111 columns brings the places of the
//! wide size closer together: pictures that `shrinks` get smaller with them, the others stay as
//! large and have gaps to take that up.

use crate::color::ColorRole;
use crate::template::{
    ArtFrame, BoxLine, Crop, Field, Piece, PieceKind, Template, TextAlign, TextBox,
};

use super::{
    aligned, crop, drawn, headed, large, line, picture, placed, shrinks, sized, text_at,
    text_lines, trimmed, up_to,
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

/// [`framed`] for a picture of a large size, whose piece is as large as what shows of it.
fn hung(mut piece: Piece, title: &str, title_color: ColorRole) -> Piece {
    piece.width += 4;
    piece.height += 2;
    framed(piece, title, title_color)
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
    let template = sized(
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
    );
    let lake = drawn("art", "temple-lake", (0, 0), (204, 52), crop(4, 14, 4, 13));
    let below = |piece, id, at, size, cut, title| {
        let art = hung(drawn(piece, id, at, size, cut), title, ColorRole::Dim);
        up_to(art, 66)
    };
    let today = {
        let mut lines = vec![line("", Field::Greeting)];
        lines.extend(day());
        lines
    };
    let system = {
        let mut lines = system();
        lines.push(line("Kernel", Field::Kernel));
        lines
    };
    let room = {
        let mut lines = room();
        lines.push(line("Uptime", Field::Uptime));
        lines
    };
    large(
        template,
        placed(vec![
            hung(lake, "01  Temple lake", ColorRole::Text),
            below(
                "art-2",
                "night-train-small",
                (0, 28),
                (78, 24),
                crop(9, 8, 7, 0),
                "02  Night train",
            ),
            below(
                "art-3",
                "ringed-planet-small",
                (67, 28),
                (78, 24),
                crop(9, 3, 7, 5),
                "03  Ringed planet",
            ),
            below(
                "art-4",
                "mars-windmill-small",
                (134, 28),
                (74, 20),
                crop(5, 4, 7, 0),
                "04  Mars windmill",
            ),
            centred("today", (0, 47), 66, today),
            centred("system", (67, 47), 66, system),
            centred("load", (134, 47), 66, room),
        ]),
    )
}

/// A rocket at full height beside a temple and a night train, with the story of the evening between
/// A rocket and a temple as two equal frames beside a column of text.
pub(super) fn launch_night() -> Template {
    let rocket = |at, size, crop| {
        let art = trimmed(picture("art", "rocket-liftoff-small", at, size), crop);
        framed(art, "Lift off", ColorRole::Text)
    };
    let lake = |at, size, crop| {
        let art = trimmed(picture("art-2", "temple-lake-small", at, size), crop);
        framed(art, "Temple lake", ColorRole::Dim)
    };
    // The second part stands right under the first, in the dim colour.
    let story = |x: u16, y: u16, width| {
        let opening = plain_lines(&["The pad is lit, the lake still."]);
        [
            text_at("story", (x, y), width, accented("Launch night", opening)),
            text_at(
                "train",
                (x, y + 2),
                width,
                dim(&["The last train is heading home."]),
            ),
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
    let keys = |at, width| {
        let lines = text_lines(&[
            ("Tab", "finish a name"),
            ("Ctrl+R", "find an old command"),
            ("Ctrl+A", "jump to the line start"),
            ("cd -", "the last folder"),
        ]);
        text_at("keys", at, width, accented("Worth knowing", lines))
    };
    let with = |art: Vec<Piece>, story: [Piece; 2], rest: [Piece; 2]| {
        let mut pieces = art;
        pieces.extend(story);
        pieces.extend(rest);
        pieces
    };
    let template = sized(
        "gallery-launch-night",
        "Gallery launch night",
        "A rocket and a temple in two equal frames beside a column of text.",
        // The two frames share the width of the window.
        with(
            vec![
                shrinks(rocket((37, 0), (35, 14), crop(2, 0, 1, 0))),
                shrinks(lake((73, 0), (35, 14), crop(2, 0, 1, 0))),
            ],
            story(0, 0, 36),
            [now((0, 4), 36), keys((0, 9), 36)],
        ),
        placed(with(
            vec![
                up_to(rocket((0, 0), (37, 14), crop(1, 0, 0, 0)), 37),
                up_to(lake((39, 0), (37, 14), crop(1, 0, 0, 0)), 37),
            ]
            .into_iter()
            .map(shrinks)
            .collect(),
            story(0, 15, 37),
            [now((0, 19), 37), keys((39, 15), 37)],
        )),
        // The temple gives way.
        placed(with(
            vec![rocket((0, 0), (38, 14), Crop::default())],
            story(0, 15, 44),
            [now((0, 19), 44), keys((0, 24), 44)],
        )),
    );
    let opening = plain_lines(&[
        "The pad is lit, the lake still.",
        "The count is on, the tea is hot,",
        "and nothing needs you yet.",
    ]);
    let closing = [
        "The last train is heading home.",
        "Good night to the rails.",
    ];
    let readings = vec![
        line("", Field::Date),
        line("OS", Field::Os),
        line("Host", Field::Host),
        line("Shell", Field::Shell),
        line("Window", Field::TerminalSize),
        line("Memory", Field::Memory),
        line("Disk", Field::Disk),
        line("Load", Field::Load),
        line("Processes", Field::Processes),
        line("Uptime", Field::Uptime),
    ];
    let more_keys = text_lines(&[
        ("Tab", "finish a name"),
        ("Ctrl+R", "find an old command"),
        ("Ctrl+A", "jump to the line start"),
        ("Ctrl+E", "jump to the line end"),
        ("Ctrl+U", "erase to the start"),
        ("Ctrl+W", "erase a word"),
        ("Ctrl+L", "clear the screen"),
        ("Ctrl+C", "stop a program"),
        ("cd -", "the last folder"),
        ("ls -la", "every file"),
        ("du -sh *", "folder sizes"),
        ("grep -rn", "search files"),
    ]);
    let frame = |piece, id, at, size, cut, title, color| {
        hung(drawn(piece, id, at, size, cut), title, color)
    };
    large(
        template,
        placed(vec![
            frame(
                "art",
                "rocket-liftoff-small",
                (58, 0),
                (104, 30),
                crop(19, 0, 19, 0),
                "Lift off",
                ColorRole::Text,
            ),
            frame(
                "art-2",
                "temple-lake-small",
                (130, 0),
                (112, 30),
                crop(34, 0, 12, 0),
                "Temple lake",
                ColorRole::Dim,
            ),
            text_at("story", (0, 0), 56, accented("Launch night", opening)),
            text_at("train", (0, 4), 56, dim(&closing)),
            text_at("now", (0, 7), 56, accented("Right now", readings)),
            text_at("keys", (0, 19), 56, accented("Worth knowing", more_keys)),
        ]),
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
    let template = sized(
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
    );
    let tall = |piece, id, at, size, cut, title: &str, width| {
        let art = hung(drawn(piece, id, at, size, cut), title, ColorRole::Text);
        up_to(art, width)
    };
    large(
        template,
        placed(with(
            vec![
                tall(
                    "art",
                    "rocket-liftoff-large",
                    (0, 0),
                    (124, 38),
                    crop(35, 0, 28, 0),
                    "I.  Lift off",
                    65,
                ),
                tall(
                    "art-2",
                    "waterfall-large",
                    (67, 0),
                    (124, 38),
                    crop(34, 0, 28, 0),
                    "II.  Falling water",
                    66,
                ),
                tall(
                    "art-3",
                    "mars-windmill",
                    (135, 0),
                    (124, 38),
                    crop(21, 0, 42, 0),
                    "III.  Red wind",
                    65,
                ),
            ],
            vec![
                caption(
                    "lift",
                    (0, 41),
                    65,
                    &["Every build starts on the ground."],
                    &[
                        "Read the command once, count down,",
                        "then press Enter and watch it go.",
                    ],
                ),
                caption(
                    "fall",
                    (67, 41),
                    66,
                    &["Long output keeps falling."],
                    &[
                        "Send it through less and take your time,",
                        "or follow a log with tail -f.",
                    ],
                ),
                caption(
                    "wind",
                    (135, 41),
                    65,
                    &["Two moons, one steady turbine."],
                    &[
                        "cd - takes you back to where you were,",
                        "and Ctrl+R finds what you did there.",
                    ],
                ),
            ],
            vec![
                reading(
                    "today",
                    (0, 45),
                    65,
                    [vec![line("", Field::Greeting)], date()].concat(),
                ),
                reading(
                    "memory",
                    (67, 45),
                    66,
                    [memory(), vec![line("Disk", Field::Disk)]].concat(),
                ),
                reading(
                    "uptime",
                    (135, 45),
                    65,
                    [uptime(), vec![line("Load", Field::Load)]].concat(),
                ),
            ],
        )),
    )
}

/// Large lettering over a column of text, beside four night scenes.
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
    let scene = |piece, id, title, at| {
        let art = trimmed(picture(piece, id, at, (34, 14)), crop(2, 0, 2, 0));
        shrinks(framed(art, title, ColorRole::Dim))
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
    let template = sized(
        "gallery-night-shift",
        "Gallery night shift",
        "Large lettering and a text column beside four equal night scenes.",
        // Two rows of two frames, which share the window.
        with(
            vec![
                headline(),
                scene("art-2", "forest-cabin-night-small", "Cabin", (39, 0)),
                scene("art-3", "rocket-liftoff-small", "Lift off", (74, 0)),
                scene("art-4", "lighthouse-small", "Lighthouse", (39, 15)),
                scene("art-5", "rainy-city-small", "Rain in town", (74, 15)),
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
    );
    let keys = text_lines(&[
        ("Tab", "finish a name"),
        ("Ctrl+R", "search your history"),
        ("Ctrl+A", "jump to the line start"),
        ("Ctrl+E", "jump to the line end"),
        ("Ctrl+L", "clear the screen"),
        ("Ctrl+C", "stop a program"),
        ("cd -", "the last folder"),
        ("ls -la", "every file"),
    ]);
    let readings = vec![
        line("", Field::Date),
        line("OS", Field::Os),
        line("Shell", Field::Shell),
        line("Memory", Field::Memory),
        line("Disk", Field::Disk),
        line("Load", Field::Load),
        line("Uptime", Field::Uptime),
        line("Window", Field::TerminalSize),
    ];
    let quarter = |piece, id, size, cut, title, at| {
        hung(drawn(piece, id, at, size, cut), title, ColorRole::Dim)
    };
    let mut pieces = vec![
        drawn(
            "art",
            "headline-night-shift",
            (0, 0),
            (63, 18),
            crop(0, 0, 7, 0),
        ),
        quarter(
            "art-2",
            "forest-cabin-night-small",
            (74, 22),
            crop(4, 0, 4, 0),
            "Cabin",
            (58, 0),
        ),
        quarter(
            "art-3",
            "rocket-liftoff-small",
            (74, 22),
            crop(4, 0, 4, 0),
            "Lift off",
            (130, 0),
        ),
        quarter(
            "art-4",
            "lighthouse-small",
            (74, 22),
            crop(4, 0, 4, 0),
            "Lighthouse",
            (58, 25),
        ),
        quarter(
            "art-5",
            "rainy-city-small",
            (74, 22),
            crop(4, 0, 4, 0),
            "Rain in town",
            (130, 25),
        ),
    ];
    // Its last line starts above the second row of frames, so that it does not move down with it.
    pieces.extend(after(0, 19, 56));
    pieces.push(text_at(
        "worth",
        (0, 29),
        56,
        accented("Worth knowing", keys),
    ));
    pieces.push(text_at("now", (0, 40), 56, accented("Right now", readings)));
    large(template, placed(pieces))
}

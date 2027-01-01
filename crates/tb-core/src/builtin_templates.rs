//! The twenty-eight built-in templates, each placed by hand for the wide, medium and small sizes, the
//! bigger ones for the large size too. `x` and `width` count in the columns of their size: 112, 76,
//! 44 and 200. All of them start at the left edge of the window and stay there, however wide it is.

use crate::art;
use crate::color::ColorRole;
use crate::id::{ArtId, PieceId, TemplateId};
use crate::template::{
    Arrangement, ArtColor, ArtSize, ArtSource, BoxLine, Charset, Crop, Field, Layout, LineStyle,
    LineValue, Piece, PieceKind, Template, TextAlign, TextBox, WideArt,
};

#[path = "builtin_templates/basics.rs"]
mod basics;
#[path = "builtin_templates/galleries.rs"]
mod galleries;
#[path = "builtin_templates/scenes.rs"]
mod scenes;

/// The size of the small library pieces that the themes use.
const ART: (u16, u16) = (34, 12);

/// The order is the order in Settings: big scenes first, the basic templates last (BH-start-17).
pub(super) fn build() -> Vec<Template> {
    let templates = vec![
        panorama(),
        control_room(),
        galleries::filmstrip(),
        galleries::launch_night(),
        galleries::triptych(),
        galleries::night_shift(),
        moon_valley(),
        big_temple(),
        big_wordmark(),
        dashboard(),
        magazine(),
    ];
    let scenes = scenes::build().into_iter();
    scenes.chain(templates).chain(basics::build()).collect()
}

/// Four boxes of everything the start screen can tell, with the picture.
fn dashboard() -> Template {
    let tile = |id: &str, title: &str, at, width, lines| Piece {
        // Four lines and the border, so that the rows of boxes are level.
        height: 6,
        ..text_at(id, at, width, card(title, LineStyle::Thin, lines))
    };
    let system = |at, width| {
        let lines = vec![
            line("OS", Field::Os),
            line("Kernel", Field::Kernel),
            line("Shell", Field::Shell),
            line("Theme", Field::ThemeName),
        ];
        tile("system", "System", at, width, lines)
    };
    let hardware = |at, width| {
        let lines = vec![
            line("Host", Field::Host),
            line("CPU", Field::Cpu),
            line("GPU", Field::Gpu),
            line("Memory", Field::Memory),
        ];
        tile("hardware", "Hardware", at, width, lines)
    };
    let session = |at, width| {
        let lines = vec![
            line("Uptime", Field::Uptime),
            line("Load", Field::Load),
            line("Processes", Field::Processes),
            line("Window", Field::TerminalSize),
        ];
        tile("session", "Session", at, width, lines)
    };
    let today = |at, width| {
        let lines = vec![
            line("", Field::Date),
            line("Disk", Field::Disk),
            line("", Field::Tip),
            line("", Field::ColorDots),
        ];
        tile("today", "Today", at, width, lines)
    };
    // The same four boxes with more to tell, as tall together as the picture.
    let large_boxes = {
        let tile = |id, title, at, fields: Vec<BoxLine>, hints: &[(&str, &str)]| {
            let mut lines = fields;
            lines.extend(text_lines(hints));
            self::tile(id, title, at, 59, 12, lines)
        };
        let system = vec![
            line("OS", Field::Os),
            line("Kernel", Field::Kernel),
            line("Shell", Field::Shell),
            line("Window", Field::TerminalSize),
            line("Theme", Field::ThemeName),
            line("App", Field::App),
            line("Colors", Field::ColorDots),
        ];
        let hardware = vec![
            line("Host", Field::Host),
            line("CPU", Field::Cpu),
            line("GPU", Field::Gpu),
            line("Memory", Field::Memory),
            line("Disk", Field::Disk),
            line("Load", Field::Load),
            line("Processes", Field::Processes),
        ];
        let session = vec![line("User", Field::User), line("Uptime", Field::Uptime)];
        vec![
            tile(
                "system",
                "System",
                (80, 0),
                system,
                &[
                    ("uname -a", "the whole system"),
                    ("env", "your settings"),
                    ("alias", "your shortcuts"),
                ],
            ),
            tile(
                "hardware",
                "Hardware",
                (141, 0),
                hardware,
                &[
                    ("free -h", "memory in use"),
                    ("df -h", "room on disks"),
                    ("lscpu", "the processor"),
                ],
            ),
            tile(
                "session",
                "Session",
                (80, 12),
                session,
                &[
                    ("Tab", "finish a name"),
                    ("Ctrl+R", "find in history"),
                    ("Ctrl+A", "start of line"),
                    ("Ctrl+E", "end of line"),
                    ("Ctrl+L", "clear the screen"),
                    ("Ctrl+C", "stop a program"),
                    ("history", "what you ran"),
                    ("exit", "end the session"),
                ],
            ),
            tile(
                "today",
                "Today",
                (141, 12),
                today_lines(),
                &[
                    ("ls -la", "all files"),
                    ("cd -", "last folder"),
                    ("du -sh *", "folder sizes"),
                    ("grep -rn", "search files"),
                    ("tail -f", "follow a log"),
                    ("find .", "files below"),
                    ("mkdir -p", "make folders"),
                ],
            ),
        ]
    };
    let mut large_pieces = vec![Piece {
        width: 62,
        height: 24,
        ..resized(art_at(0, 0), (62, 24))
    }];
    large_pieces.extend(large_boxes);
    let template = sized(
        "dashboard",
        "Dashboard",
        "Four boxes of everything the start screen can tell.",
        vec![
            art_at(0, 0),
            system((40, 0), 35),
            hardware((77, 0), 35),
            session((40, 6), 35),
            today((77, 6), 35),
        ],
        placed(vec![
            art_at(0, 0),
            system((0, 13), 37),
            hardware((39, 13), 37),
            session((0, 19), 37),
            today((39, 19), 37),
        ]),
        placed(vec![
            art_at(0, 0),
            system((0, 13), 44),
            hardware((0, 19), 44),
            session((0, 25), 44),
            today((0, 31), 44),
        ]),
    );
    large(template, placed(large_pieces))
}

/// A box about the computer and one about this session, for the big pictures.
fn system_box(at: (u16, u16), width: u16) -> Piece {
    let lines = vec![
        line("OS", Field::Os),
        line("Shell", Field::Shell),
        line("Memory", Field::Memory),
    ];
    text_at("system", at, width, card("System", LineStyle::Thin, lines))
}

fn session_box(at: (u16, u16), width: u16) -> Piece {
    let lines = vec![
        line("Uptime", Field::Uptime),
        line("Window", Field::TerminalSize),
        line("Theme", Field::ThemeName),
    ];
    let text = card("Session", LineStyle::Thin, lines);
    text_at("session", at, width, text)
}

/// A library picture at `(0, 0)`, `size` large.
fn library_art(id: &str, size: (u16, u16)) -> Piece {
    let source = ArtSource::Piece(ArtId::new(id));
    art_piece(source, ArtColor::Theme, (0, 0), size)
}

/// The largest temple, as wide as the window, over two boxes. A lower window takes a smaller one and
/// the boxes move up with it.
fn big_temple() -> Template {
    let template = sized(
        "big-temple",
        "Big temple",
        "The largest temple over two boxes.",
        vec![
            library_art("temple-full", (104, 30)),
            system_box((0, 31), 51),
            session_box((53, 31), 51),
        ],
        placed(vec![
            library_art("temple-large", (72, 22)),
            system_box((0, 23), 37),
            session_box((39, 23), 37),
        ]),
        placed(vec![
            library_art("temple-small", ART),
            system_box((0, 13), 44),
            session_box((0, 18), 44),
        ]),
    );
    // The temple over the whole width, without the sky above its roof.
    let sky = Crop {
        top: 7,
        ..Crop::default()
    };
    let system = vec![
        line("OS", Field::Os),
        line("Kernel", Field::Kernel),
        line("Shell", Field::Shell),
        line("CPU", Field::Cpu),
        line("Memory", Field::Memory),
        line("Disk", Field::Disk),
    ];
    let session = vec![
        line("Uptime", Field::Uptime),
        line("Load", Field::Load),
        line("Processes", Field::Processes),
        line("Window", Field::TerminalSize),
        line("Theme", Field::ThemeName),
        line("", Field::Date),
    ];
    // Boxes this wide under a symmetric picture keep their lines in the middle.
    let centred = |mut piece: Piece| {
        if let PieceKind::Text(text) = &mut piece.kind {
            text.align = TextAlign::Center;
        }
        piece
    };
    large(
        template,
        placed(vec![
            drawn("art", "temple-full", (0, 0), (200, 48), sky),
            centred(tile("system", "System", (0, 42), 99, 8, system)),
            centred(tile("session", "Session", (101, 42), 99, 8, session)),
        ]),
    )
}

/// The large moon over mountains with the boxes beside it, so that it also fits a low window.
fn moon_valley() -> Template {
    let hello = |at, width| {
        let lines = vec![line("", Field::Greeting), line("", Field::Date)];
        text_at("hello", at, width, card("", LineStyle::Rounded, lines))
    };
    let template = sized(
        "moon-valley",
        "Moon valley",
        "A large moon over mountains with the boxes beside it.",
        vec![
            // Short of its last columns, so that the boxes stay beside it in any wide window.
            trimmed(
                library_art("midnight-moon-mountains-large", (68, 22)),
                Crop {
                    right: 4,
                    ..Crop::default()
                },
            ),
            // Wide enough for the longest date on one line.
            hello((73, 0), 39),
            system_box((73, 5), 39),
            session_box((73, 11), 39),
        ],
        placed(vec![
            library_art("midnight-moon-mountains-large", (72, 22)),
            system_box((0, 23), 37),
            session_box((39, 23), 37),
        ]),
        placed(vec![
            library_art("midnight-moon", ART),
            system_box((0, 13), 44),
            session_box((0, 18), 44),
        ]),
    );
    let greeting = vec![
        line("", Field::Greeting),
        line("", Field::Date),
        line("", Field::Tip),
        line("", Field::ColorDots),
    ];
    let mut system = vec![
        line("OS", Field::Os),
        line("Kernel", Field::Kernel),
        line("Shell", Field::Shell),
        line("Host", Field::Host),
        line("CPU", Field::Cpu),
        line("GPU", Field::Gpu),
        line("Memory", Field::Memory),
        line("Disk", Field::Disk),
        line("Load", Field::Load),
        line("Processes", Field::Processes),
    ];
    system.extend(text_lines(&[
        ("free -h", "memory in use"),
        ("df -h", "room on disks"),
        ("du -sh *", "folder sizes"),
        ("lscpu", "the processor"),
    ]));
    let mut session = vec![
        line("User", Field::User),
        line("Uptime", Field::Uptime),
        line("Window", Field::TerminalSize),
        line("Theme", Field::ThemeName),
        line("App", Field::App),
    ];
    session.extend(text_lines(&[
        ("Tab", "finish a name"),
        ("Ctrl+R", "find in history"),
        ("Ctrl+A", "start of line"),
        ("Ctrl+L", "clear the screen"),
        ("Ctrl+C", "stop a program"),
        ("cd -", "last folder"),
        ("ls -la", "all files"),
    ]));
    let moon = (124, 38);
    large(
        template,
        placed(vec![
            drawn(
                "art",
                "midnight-moon-mountains-large",
                (0, 0),
                moon,
                Crop::default(),
            ),
            Piece {
                height: 6,
                ..text_at(
                    "hello",
                    (127, 0),
                    73,
                    card("", LineStyle::Rounded, greeting),
                )
            },
            tile("system", "System", (127, 7), 73, 16, system),
            tile("session", "Session", (127, 24), 73, 14, session),
        ]),
    )
}

/// The program's name in large letters, cropped to the letters, over the facts.
fn big_wordmark() -> Template {
    let word = |id: &str, size: (u16, u16), crop: Crop| {
        let mut piece = library_art(id, size);
        if let PieceKind::Art { crop: cut, .. } = &mut piece.kind {
            *cut = crop;
        }
        piece
    };
    let facts = |at, width| {
        let lines = vec![
            line("OS", Field::Os),
            line("Shell", Field::Shell),
            line("Window", Field::TerminalSize),
        ];
        text_at("info", at, width, card("", LineStyle::Rounded, lines))
    };
    let letters = Crop {
        left: 14,
        top: 3,
        right: 19,
        bottom: 9,
    };
    let template = sized(
        "big-wordmark",
        "Big wordmark",
        "The name in large letters over the facts.",
        vec![
            word("templebash-wordmark-banner", (71, 18), letters),
            facts((79, 0), 33),
        ],
        placed(vec![
            library_art("templebash-wordmark-panel", (64, 18)),
            facts((0, 19), 64),
        ]),
        placed(vec![
            library_art("templebash-mark", ART),
            facts((0, 13), 44),
        ]),
    );
    let about = vec![
        line("OS", Field::Os),
        line("Kernel", Field::Kernel),
        line("Shell", Field::Shell),
        line("Host", Field::Host),
        line("CPU", Field::Cpu),
        line("GPU", Field::Gpu),
        line("Memory", Field::Memory),
        line("Disk", Field::Disk),
        line("Load", Field::Load),
        line("Processes", Field::Processes),
        line("Uptime", Field::Uptime),
        line("Window", Field::TerminalSize),
        line("Theme", Field::ThemeName),
        line("", Field::Date),
        line("", Field::Tip),
        line("", Field::ColorDots),
    ];
    // The banner larger, still cropped to the letters, with room for the box from 160 columns.
    let around = Crop {
        left: 24,
        top: 6,
        right: 34,
        bottom: 18,
    };
    large(
        template,
        placed(vec![
            drawn(
                "art",
                "templebash-wordmark-banner",
                (0, 0),
                (182, 60),
                around,
            ),
            // Shorter than the word: it stands beside its middle.
            text_at("info", (127, 9), 73, card("", LineStyle::Rounded, about)),
        ]),
    )
}

/// A picture across the window over a row of boxes and a strip with the day.
fn panorama() -> Template {
    // The cabin and its trees, without the sky above them.
    let sky = Crop {
        left: 2,
        top: 12,
        right: 2,
        bottom: 0,
    };
    // Enough of the sky is left for the smoke over the chimney.
    let roofs = Crop {
        top: 5,
        ..Crop::default()
    };
    let template = sized(
        "panorama",
        "Panorama",
        "A cabin across the window over boxes and a strip with the day.",
        vec![
            trimmed(picture("art", "forest-cabin-night", (0, 0), (100, 18)), sky),
            tile("system", "System", (0, 19), 36, 6, system_lines()),
            tile("load", "Load", (38, 19), 31, 6, load_lines()),
            tile("commands", "Commands", (71, 19), 29, 6, commands(4)),
            tile("today", "Today", (0, 26), 74, 4, day_lines()),
            tile("colours", "Colours", (76, 26), 24, 4, colour_lines()),
        ],
        placed(vec![
            trimmed(
                picture("art", "forest-cabin-night-large", (0, 0), (72, 17)),
                roofs,
            ),
            tile("system", "System", (0, 18), 37, 6, system_lines()),
            tile("load", "Load", (39, 18), 33, 6, load_lines()),
            tile("today", "Today", (0, 25), 49, 4, day_lines()),
            tile("colours", "Colours", (51, 25), 21, 4, colour_lines()),
            tile("commands", "Commands", (0, 30), 72, 4, commands(2)),
        ]),
        under_small(
            "forest-cabin-night-small",
            [
                ("system", "System", system_lines()),
                ("load", "Load", load_lines()),
                ("today", "Today", day_lines()),
                ("colours", "Colours", colour_lines()),
            ],
        ),
    );
    let machine = {
        let mut lines = system_lines();
        lines.push(line("Host", Field::Host));
        lines
    };
    let gauges = {
        let mut lines = load_lines();
        lines.push(line("Processes", Field::Processes));
        lines
    };
    let colours = {
        let mut lines = vec![line("", Field::App)];
        lines.extend(colour_lines());
        lines
    };
    // The wide crop, twice as large.
    let sides = Crop {
        left: 4,
        top: 24,
        right: 4,
        bottom: 0,
    };
    large(
        template,
        placed(vec![
            drawn("art", "forest-cabin-night", (0, 0), (208, 60), sides),
            tile("system", "System", (0, 37), 72, 7, machine),
            tile("load", "Load", (74, 37), 62, 7, gauges),
            tile("commands", "Commands", (138, 37), 62, 7, {
                let mut lines = commands(4);
                lines.push(text_lines(&[("tail -f", "follow a log")]).remove(0));
                lines
            }),
            tile("today", "Today", (0, 45), 148, 5, today_lines()),
            tile("colours", "Colours", (150, 45), 50, 5, colours),
        ]),
    )
}

/// Two columns: the base, with a truck driving past it, over three boxes, and a column of readings at
/// its side.
fn control_room() -> Template {
    let machine = || {
        vec![
            line("OS", Field::Os),
            line("Kernel", Field::Kernel),
            line("Shell", Field::Shell),
            line("Window", Field::TerminalSize),
            line("Host", Field::Host),
        ]
    };
    let gauges = || {
        let mut lines = load_lines();
        lines.insert(3, line("Processes", Field::Processes));
        lines
    };
    let chips = || vec![line("", Field::Cpu), line("", Field::Gpu)];
    let session = || {
        let mut lines = vec![line("User", Field::User)];
        lines.extend(colour_lines());
        lines
    };
    // Narrow enough for the readings to stay beside it in any wide window.
    let sides = Crop {
        left: 2,
        right: 2,
        ..Crop::default()
    };
    let template = sized(
        "control-room",
        "Control room",
        "The Mars base over three boxes, and readings at its side.",
        vec![
            trimmed(picture("art", "mars-base-truck", (0, 0), (68, 22)), sides),
            tile("system", "System", (70, 0), 42, 7, machine()),
            tile("load", "Load", (70, 8), 42, 7, gauges()),
            tile("chips", "Chips", (70, 16), 42, 6, chips()),
            tile("commands", "Commands", (0, 23), 28, 5, commands(3)),
            tile("today", "Today", (29, 23), 39, 5, today_lines()),
            tile("session", "Session", (70, 23), 42, 5, session()),
        ],
        // The truck is wider than half the window, so the boxes go under it, and only as many as
        // leave it on a window of 36 rows.
        placed(vec![
            trimmed(
                picture("art", "mars-base-truck-large", (0, 0), (64, 19)),
                Crop {
                    top: 1,
                    ..Crop::default()
                },
            ),
            tile("system", "System", (0, 19), 37, 7, machine()),
            tile("load", "Load", (39, 19), 37, 7, gauges()),
            tile("chips", "Chips", (0, 26), 76, 4, chips()),
            tile("today", "Today", (0, 30), 53, 4, day_lines()),
            tile("colours", "Colours", (55, 30), 21, 4, colour_lines()),
        ]),
        under_small(
            "mars-planet",
            [
                ("system", "System", machine()),
                ("load", "Load", gauges()),
                ("chips", "Chips", chips()),
                ("session", "Session", session()),
            ],
        ),
    );
    // Commands that fit each box, so that the boxes are as tall as the picture beside them.
    let with = |mut lines: Vec<BoxLine>, hints: &[(&str, &str)]| {
        lines.extend(text_lines(hints));
        lines
    };
    let about = {
        let mut lines = machine();
        lines.push(line("App", Field::App));
        with(
            lines,
            &[
                ("uname -a", "the whole system"),
                ("hostnamectl", "this machine"),
                ("env", "your settings"),
                ("alias", "your shortcuts"),
                ("which bash", "where it lives"),
            ],
        )
    };
    let busy = with(
        gauges(),
        &[
            ("free -h", "memory in use"),
            ("df -h", "room on disks"),
            ("top", "watch it live"),
            ("ps aux", "what runs"),
            ("kill", "stop a process"),
        ],
    );
    let parts = with(
        vec![line("CPU", Field::Cpu), line("GPU", Field::Gpu)],
        &[
            ("lscpu", "the processor"),
            ("lspci", "the cards"),
            ("lsusb", "what is plugged in"),
        ],
    );
    let today = with(
        today_lines(),
        &[
            ("Tab", "finish a name"),
            ("Ctrl+R", "find in history"),
            ("Ctrl+A", "start of line"),
            ("Ctrl+L", "clear the screen"),
        ],
    );
    let here = with(
        session(),
        &[
            ("history", "what you ran"),
            ("who", "who is on"),
            ("clear", "a clean screen"),
            ("exit", "end the session"),
        ],
    );
    let listing = with(
        commands(4),
        &[
            ("tail -f", "follow a log"),
            ("find .", "files below"),
            ("mkdir -p", "make folders"),
        ],
    );
    large(
        template,
        placed(vec![
            drawn(
                "art",
                "mars-base-truck",
                (0, 0),
                (126, 34),
                crop(2, 0, 2, 0),
            ),
            tile("system", "System", (124, 0), 76, 13, about),
            tile("load", "Load", (124, 14), 76, 12, busy),
            tile("chips", "Chips", (124, 27), 76, 7, parts),
            tile("commands", "Commands", (0, 35), 58, 9, listing),
            tile("today", "Today", (60, 35), 62, 9, today),
            tile("session", "Session", (124, 35), 76, 9, here),
        ]),
    )
}

/// Pictures and boxes change sides half way down.
fn magazine() -> Template {
    let about = || {
        let mut lines = system_lines();
        lines.extend([line("Theme", Field::ThemeName), line("", Field::ColorDots)]);
        lines
    };
    let session = || {
        let mut lines = load_lines();
        lines.extend([
            line("Processes", Field::Processes),
            line("Host", Field::Host),
        ]);
        lines
    };
    let train = Crop {
        top: 1,
        bottom: 7,
        ..Crop::default()
    };
    // One of four pictures of one size, which share the window beside the column of boxes.
    let quarter = |piece, id, at| shrinks(picture(piece, id, at, (34, 12)));
    let keys = || {
        text_lines(&[
            ("Tab", "finish a name"),
            ("Ctrl+R", "find in history"),
            ("Ctrl+A", "start of line"),
            ("Ctrl+C", "stop a program"),
        ])
    };
    let template = sized(
        "magazine",
        "Magazine",
        "Four pictures in a grid beside a column of boxes.",
        vec![
            // As wide as the boxes under it, in a window of any width.
            up_to(
                shrinks(picture("art", "ringed-planet-small", (0, 0), ART)),
                ART.0,
            ),
            // Two rows under the planet: in a narrow window the pictures beside it end that much
            // earlier, and the box moves up with them.
            tile("system", "System", (0, 14), 36, 8, about()),
            tile("load", "Load", (0, 23), 36, 8, session()),
            quarter("art-2", "night-train-small", (38, 0)),
            quarter("art-3", "windmill-small", (74, 0)),
            quarter("art-4", "waterfall-small", (38, 13)),
            quarter("art-5", "temple-lake-small", (74, 13)),
        ],
        placed(vec![
            trimmed(picture("art", "night-train", (0, 0), (72, 14)), train),
            picture("art-2", "ringed-planet-small", (0, 15), ART),
            tile("system", "System", (36, 15), 36, 6, system_lines()),
            tile("load", "Load", (36, 21), 36, 7, {
                let mut lines = load_lines();
                lines.push(line("Processes", Field::Processes));
                lines
            }),
            tile("today", "Today", (0, 29), 49, 4, {
                vec![line("", Field::Date), line("Host", Field::Host)]
            }),
            tile("colours", "Colours", (51, 29), 21, 4, colour_lines()),
        ]),
        under_small(
            "night-train-small",
            [
                ("system", "System", about()),
                ("load", "Load", session()),
                ("today", "Today", today_lines()),
                ("keys", "Keys", keys()),
            ],
        ),
    );
    let more_about = {
        let mut lines = system_lines();
        lines.extend([
            line("User", Field::User),
            line("Theme", Field::ThemeName),
            line("App", Field::App),
            line("", Field::Date),
            line("", Field::ColorDots),
        ]);
        lines
    };
    let more_session = {
        let mut lines = load_lines();
        lines.extend([
            line("Processes", Field::Processes),
            line("Host", Field::Host),
            line("CPU", Field::Cpu),
            line("GPU", Field::Gpu),
        ]);
        lines
    };
    // Four pictures of 70 by 22 beside the planet and the boxes, which end in the same row.
    let quarter = |piece, id, at| drawn(piece, id, at, (70, 22), Crop::default());
    large(
        template,
        placed(vec![
            up_to(
                drawn(
                    "art",
                    "ringed-planet-small",
                    (0, 0),
                    (56, 21),
                    Crop::default(),
                ),
                56,
            ),
            tile("system", "System", (0, 22), 56, 11, more_about),
            tile("load", "Load", (0, 34), 56, 11, more_session),
            quarter("art-2", "night-train-small", (58, 0)),
            quarter("art-3", "windmill-small", (130, 0)),
            quarter("art-4", "waterfall-small", (58, 23)),
            quarter("art-5", "temple-lake-small", (130, 23)),
        ]),
    )
}

/// One of the library's pictures at its own place. Every picture of a template needs its own id.
fn picture(piece: &str, id: &str, at: (u16, u16), size: (u16, u16)) -> Piece {
    Piece {
        id: PieceId::new(piece),
        x: at.0,
        y: at.1,
        ..library_art(id, size)
    }
}

/// The cells cut off a picture at each of its edges.
fn crop(left: u16, top: u16, right: u16, bottom: u16) -> Crop {
    Crop {
        left,
        top,
        right,
        bottom,
    }
}

fn trimmed(mut piece: Piece, cut: Crop) -> Piece {
    if let PieceKind::Art { crop, .. } = &mut piece.kind {
        *crop = cut;
    }
    piece
}

/// `piece` as a picture of its drawing's size, which shrinks in proportion where the window is too
/// narrow for it: the wide sizes are drawn for 112
/// columns and serve from 100, the medium ones for 76 and from 60.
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

/// A picture that grows to `columns` at most in a wide window, its frame counted.
fn up_to(mut piece: Piece, columns: u16) -> Piece {
    if let PieceKind::Art { widest, .. } = &mut piece.kind {
        *widest = Some(columns);
    }
    piece
}

/// A template whose pictures stop growing where they would get too tall, at every size.
fn uncropped(mut template: Template) -> Template {
    let own = [
        &mut template.large,
        &mut template.medium,
        &mut template.small,
    ];
    for arrangement in own.into_iter().flatten() {
        arrangement.layout.wide_art = WideArt::Whole;
    }
    template.layout.wide_art = WideArt::Whole;
    template
}

/// A card of a set height, so that the boxes of a row stay level when a value is missing.
fn tile(
    id: &str,
    title: &str,
    at: (u16, u16),
    width: u16,
    height: u16,
    lines: Vec<BoxLine>,
) -> Piece {
    Piece {
        height,
        ..text_at(id, at, width, card(title, LineStyle::Thin, lines))
    }
}

/// The small size of a filled template: a small picture over its boxes, each on the next.
fn under_small(art: &str, boxes: [(&str, &str, Vec<BoxLine>); 4]) -> Arrangement {
    let mut pieces = vec![picture("art", art, (0, 0), ART)];
    let mut row = ART.1 + 1;
    for (id, title, lines) in boxes {
        let height = lines.len() as u16 + 2;
        pieces.push(tile(id, title, (0, row), 44, height, lines));
        row += height;
    }
    placed(pieces)
}

fn system_lines() -> Vec<BoxLine> {
    vec![
        line("OS", Field::Os),
        line("Kernel", Field::Kernel),
        line("Shell", Field::Shell),
        line("Window", Field::TerminalSize),
    ]
}

fn load_lines() -> Vec<BoxLine> {
    vec![
        line("Memory", Field::Memory),
        line("Disk", Field::Disk),
        line("Load", Field::Load),
        line("Uptime", Field::Uptime),
    ]
}

fn day_lines() -> Vec<BoxLine> {
    vec![line("", Field::Greeting), line("", Field::Date)]
}

fn today_lines() -> Vec<BoxLine> {
    let mut lines = day_lines();
    lines.push(line("", Field::Tip));
    lines
}

fn colour_lines() -> Vec<BoxLine> {
    vec![line("", Field::ThemeName), line("", Field::ColorDots)]
}

/// The first `count` of a few commands worth knowing.
fn commands(count: usize) -> Vec<BoxLine> {
    let mut lines = text_lines(&[
        ("ls -la", "all files"),
        ("cd -", "last folder"),
        ("du -sh *", "folder sizes"),
        ("grep -rn", "search files"),
    ]);
    lines.truncate(count);
    lines
}

fn text_lines(all: &[(&str, &str)]) -> Vec<BoxLine> {
    let line = |&(label, text): &(&str, &str)| BoxLine {
        label: label.into(),
        value: LineValue::Text(text.into()),
    };
    all.iter().map(line).collect()
}

/// A template with its wide pieces and its own medium and small sizes. `note` says in one line what
/// it shows.
fn sized(
    id: &str,
    name: &str,
    note: &str,
    wide: Vec<Piece>,
    medium: Arrangement,
    small: Arrangement,
) -> Template {
    Template {
        note: note.into(),
        medium: Some(medium),
        small: Some(small),
        ..Template::new(TemplateId::new(id), name, Layout::default(), wide)
    }
}

/// `template` with a large size made by hand: `large(sized(..), placed(vec![..]))`. Its pieces
/// count in 200 columns, for a window of 56 rows.
fn large(template: Template, large: Arrangement) -> Template {
    Template {
        large: Some(large),
        ..template
    }
}

/// One of the library's pictures for a large size: drawn at `size` with `cut` off its edges. The
/// piece is as large as what shows, and shrinks in proportion in a narrower window.
fn drawn(piece: &str, id: &str, at: (u16, u16), size: (u16, u16), cut: Crop) -> Piece {
    let shown = (size.0 - cut.left - cut.right, size.1 - cut.top - cut.bottom);
    resized(trimmed(picture(piece, id, at, shown), cut), size)
}

fn resized(mut piece: Piece, to: (u16, u16)) -> Piece {
    if let PieceKind::Art { size, .. } = &mut piece.kind {
        *size = Some(ArtSize::new(to.0, to.1));
    }
    piece
}

/// An own size whose pieces stand where they are put, at any width of the size.
fn placed(pieces: Vec<Piece>) -> Arrangement {
    let layout = Layout {
        stack_when_small: false,
        ..Layout::default()
    };
    Arrangement { layout, pieces }
}

/// The theme's own art, at the size of its small piece.
fn art_at(x: u16, y: u16) -> Piece {
    art_piece(ArtSource::Theme, ArtColor::Theme, (x, y), ART)
}

fn art_piece(source: ArtSource, color: ArtColor, at: (u16, u16), size: (u16, u16)) -> Piece {
    Piece {
        id: PieceId::new("art"),
        visible: true,
        x: at.0,
        y: at.1,
        width: size.0,
        height: size.1,
        kind: PieceKind::Art {
            source,
            charset: Charset::Ascii,
            color,
            crop: Crop::default(),
            size: None,
            frame: None,
            widest: None,
        },
    }
}

fn text_at(id: &str, at: (u16, u16), width: u16, text: TextBox) -> Piece {
    Piece {
        id: PieceId::new(id),
        visible: true,
        x: at.0,
        y: at.1,
        width,
        height: 0,
        kind: PieceKind::Text(text),
    }
}

fn line(label: &str, field: Field) -> BoxLine {
    BoxLine {
        label: label.into(),
        value: LineValue::Field(field),
    }
}

fn aligned(align: TextAlign, text: TextBox) -> TextBox {
    TextBox { align, ..text }
}

/// Text without a border, under a heading if it has one.
fn headed(title: &str, color: ColorRole, lines: Vec<BoxLine>) -> TextBox {
    TextBox {
        title: title.into(),
        title_color: color,
        lines,
        ..TextBox::default()
    }
}

/// A quiet box: a faint border, and the accent only in its title.
fn card(title: &str, border: LineStyle, lines: Vec<BoxLine>) -> TextBox {
    TextBox {
        title: title.into(),
        border,
        title_color: ColorRole::Accent,
        lines,
        ..TextBox::default()
    }
}

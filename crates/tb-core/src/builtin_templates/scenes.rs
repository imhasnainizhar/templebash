//! The six big scenes at the head of the list. The wide sizes are placed as drawn; the medium and
//! small ones take the same parts with the small pictures.

use crate::color::ColorRole;
use crate::template::{
    ArtSize, BoxLine, Crop, Field, Fill, LineStyle, Piece, PieceKind, Template, TextAlign, TextBox,
};

use super::{
    ART, aligned, card, crop, headed, large, line, picture, placed, sized, text_at, text_lines,
    trimmed, uncropped, up_to,
};

pub(super) fn build() -> Vec<Template> {
    vec![
        new_year(),
        departures(),
        launch_pad(),
        neon_street(),
        waterfall(),
        lighthouse_watch(),
    ]
}

/// A picture drawn at `drawn` from its largest drawing, less what `cut` takes off it.
fn enlarged(piece: &str, id: &str, at: (u16, u16), drawn: (u16, u16), cut: Crop) -> Piece {
    let shown = (
        drawn.0 - cut.left - cut.right,
        drawn.1 - cut.top - cut.bottom,
    );
    let mut piece = trimmed(picture(piece, id, at, shown), cut);
    if let PieceKind::Art { size, .. } = &mut piece.kind {
        *size = Some(ArtSize::new(drawn.0, drawn.1));
    }
    piece
}

/// `piece` with `more` lines under its own, for the large size.
fn with(mut piece: Piece, more: Vec<BoxLine>) -> Piece {
    if let PieceKind::Text(text) = &mut piece.kind {
        text.lines.extend(more);
    }
    piece
}

/// The drone show on top, over boxes about the system, the machine and the day.
fn new_year() -> Template {
    let part = |id: &str, title: &str, at, width, lines| {
        text_at(id, at, width, card(title, LineStyle::Rounded, lines))
    };
    // Of one height, so that the two boxes stay level when a value is missing.
    let level = |piece| Piece { height: 6, ..piece };
    let system = |at, width| {
        let lines = vec![
            line("OS", Field::Os),
            line("Kernel", Field::Kernel),
            line("Shell", Field::Shell),
            line("Host", Field::Host),
        ];
        level(part("system", "System", at, width, lines))
    };
    let machine = |at, width| {
        let lines = vec![
            line("CPU", Field::Cpu),
            line("GPU", Field::Gpu),
            line("Memory", Field::Memory),
            line("Disk", Field::Disk),
        ];
        level(part("machine", "Machine", at, width, lines))
    };
    let today = |at, width| {
        let lines = vec![
            line("", Field::Greeting),
            line("", Field::Date),
            line("", Field::ColorDots),
        ];
        part("today", "Today", at, width, lines)
    };
    let wide = sized(
        "new-year",
        "New Year",
        "Drones write 2027 over a city, above boxes about this computer and the day.",
        vec![
            picture("art", "new-year", (0, 0), (100, 26)),
            system((0, 26), 31),
            machine((32, 26), 31),
            today((64, 26), 37),
        ],
        placed(vec![
            picture("art", "new-year-large", (0, 0), (72, 20)),
            system((0, 21), 37),
            machine((39, 21), 37),
            today((0, 27), 76),
        ]),
        placed(vec![
            picture("art", "new-year-small", (4, 0), ART),
            today((0, 13), 44),
            system((0, 18), 44),
        ]),
    );
    // Of one height again, each with two lines more.
    let tall = |piece, more| Piece {
        height: 8,
        ..with(piece, more)
    };
    let template = large(
        wide,
        placed(vec![
            // Across all the columns: the city is wider than its height asks for.
            enlarged("art", "new-year", (0, 0), (200, 42), Crop::default()),
            tall(
                system((0, 42), 64),
                vec![
                    line("Window", Field::TerminalSize),
                    line("Theme", Field::ThemeName),
                ],
            ),
            tall(
                machine((66, 42), 66),
                vec![
                    line("Load", Field::Load),
                    line("Processes", Field::Processes),
                ],
            ),
            tall(
                today((134, 42), 66),
                vec![line("Up", Field::Uptime), line("", Field::Tip)],
            ),
        ]),
    );
    // The homes at its foot stay in view in a low window.
    uncropped(template)
}

/// A flip board over a timetable of readings.
fn departures() -> Template {
    let section = |id: &str, title: &str, at, width, lines| {
        text_at(id, at, width, headed(title, ColorRole::Yellow, lines))
    };
    let machine = |at, width| {
        let lines = vec![
            line("Host     ", Field::Host),
            line("CPU      ", Field::Cpu),
            line("GPU      ", Field::Gpu),
            line("Memory   ", Field::Memory),
        ];
        section("machine", "A  MACHINE", at, width, lines)
    };
    let system = |at, width| {
        let lines = vec![
            line("OS       ", Field::Os),
            line("Kernel   ", Field::Kernel),
            line("Shell    ", Field::Shell),
            line("Window   ", Field::TerminalSize),
        ];
        section("system", "B  SYSTEM", at, width, lines)
    };
    let session = |at, width| {
        let lines = vec![
            line("User     ", Field::User),
            line("Uptime   ", Field::Uptime),
            line("Processes", Field::Processes),
            line("Load     ", Field::Load),
        ];
        section("session", "C  SESSION", at, width, lines)
    };
    // A title is cut at the window's edge; a line of text would go on to a second row.
    let rule = |at, width: u16| {
        let title = "═".repeat(usize::from(width));
        Piece {
            height: 2,
            ..text_at(
                "rule",
                at,
                width,
                headed(&title, ColorRole::Faint, Vec::new()),
            )
        }
    };
    let announcements = |at, width| {
        let lines = vec![
            line("", Field::Greeting),
            line("", Field::Date),
            line("", Field::Tip),
        ];
        section("now", "ANNOUNCEMENTS", at, width, lines)
    };
    let baggage = |at, width| {
        let lines = vec![
            line("Disk ", Field::Disk),
            line("Theme", Field::ThemeName),
            line("", Field::ColorDots),
        ];
        section("store", "BAGGAGE", at, width, lines)
    };
    let connections = |at, width| {
        let lines = text_lines(&[
            ("Tab      ", "finish a name"),
            ("Ctrl+R   ", "find in history"),
            ("Ctrl+C   ", "stop a program"),
        ]);
        section("keys", "CONNECTIONS", at, width, lines)
    };
    // The small board without the blank cells round it.
    let board = || {
        let crop = Crop {
            left: 2,
            top: 1,
            right: 3,
            bottom: 2,
        };
        trimmed(picture("art", "split-flap-small", (0, 0), (29, 9)), crop)
    };
    let wide = sized(
        "departures",
        "Departures",
        "A flip board with the readings set out like a timetable.",
        vec![
            trimmed(
                picture("art", "split-flap-large", (0, 0), (62, 22)),
                crop(5, 0, 5, 0),
            ),
            machine((65, 1), 47),
            system((65, 8), 47),
            session((65, 15), 47),
            rule((0, 22), 112),
            announcements((0, 24), 38),
            baggage((40, 24), 23),
            connections((65, 24), 47),
        ],
        placed(vec![
            board(),
            machine((32, 0), 44),
            system((32, 6), 44),
            rule((0, 11), 76),
            session((0, 13), 30),
            announcements((32, 13), 44),
            baggage((0, 19), 30),
            connections((32, 19), 44),
        ]),
        placed(vec![
            board(),
            machine((0, 10), 44),
            system((0, 16), 44),
            session((0, 22), 44),
            rule((0, 28), 44),
            announcements((0, 30), 44),
            baggage((0, 35), 44),
        ]),
    );
    // One key more than the wide size has room for.
    let more_keys = text_lines(&[("Ctrl+L   ", "clear the screen")]);
    // Low enough for a window of 45 rows, so that the words are not cut there, and narrow enough
    // for the readings to stay beside it in any large window.
    let template = large(
        wide,
        placed(vec![
            enlarged(
                "art",
                "split-flap-large",
                (0, 0),
                (144, 36),
                crop(10, 0, 10, 0),
            ),
            // Each level with a row of flaps.
            machine((136, 2), 64),
            with(system((136, 14), 64), vec![line("Terminal ", Field::App)]),
            session((136, 26), 64),
            rule((0, 36), 200),
            announcements((0, 38), 68),
            baggage((82, 38), 44),
            with(connections((136, 38), 64), more_keys),
        ]),
    );
    // All three words stay on the board.
    uncropped(template)
}

/// A checklist at the left of a rocket on its pad.
fn launch_pad() -> Template {
    let checked = |id: &str, title: &str, at, width, lines| {
        let text = TextBox {
            label_color: ColorRole::Green,
            ..headed(title, ColorRole::Accent, lines)
        };
        text_at(id, at, width, text)
    };
    let preflight = |at, width| {
        let lines = vec![
            line("[x] OS        ", Field::Os),
            line("[x] Kernel    ", Field::Kernel),
            line("[x] Shell     ", Field::Shell),
            line("[x] CPU       ", Field::Cpu),
            line("[x] GPU       ", Field::Gpu),
            line("[x] Window    ", Field::TerminalSize),
        ];
        checked("preflight", "PRE-FLIGHT CHECKLIST", at, width, lines)
    };
    let fuel = |at, width| {
        let lines = vec![
            line("[x] Memory    ", Field::Memory),
            line("[x] Disk      ", Field::Disk),
            line("[x] Load      ", Field::Load),
        ];
        checked("fuel", "FUEL", at, width, lines)
    };
    let crew = |at, width| {
        let lines = vec![
            line("[x] User      ", Field::User),
            line("[x] Host      ", Field::Host),
            line("[x] Uptime    ", Field::Uptime),
            line("[x] Processes ", Field::Processes),
        ];
        checked("crew", "CREW", at, width, lines)
    };
    let controls = |at, width| {
        let lines = text_lines(&[
            ("[ ] Tab       ", "finish a name"),
            ("[ ] Ctrl+R    ", "find in history"),
            ("[ ] Ctrl+C    ", "stop a program"),
        ]);
        let text = TextBox {
            value_color: ColorRole::Dim,
            ..headed("CONTROLS", ColorRole::Accent, lines)
        };
        text_at("keys", at, width, text)
    };
    let mission = |at, width| {
        let text = TextBox {
            border: LineStyle::Heavy,
            border_color: ColorRole::Dim,
            align: TextAlign::Center,
            ..headed(
                "Mission control",
                ColorRole::Accent,
                vec![line("", Field::Greeting), line("", Field::Date)],
            )
        };
        text_at("mission", at, width, text)
    };
    let rocket = |at| picture("art", "rocket-launch-small", at, ART);
    let wide = sized(
        "launch-pad",
        "Launch pad",
        "A pre-flight checklist beside a rocket about to leave.",
        vec![
            preflight((0, 1), 37),
            fuel((0, 10), 37),
            crew((0, 16), 37),
            controls((0, 23), 37),
            // Short of the empty ends of its ground, so that the checklist fits beside it in
            // any wide window.
            trimmed(
                picture("art", "rocket-launch-large", (43, 0), (66, 22)),
                crop(3, 0, 3, 0),
            ),
            mission((40, 23), 72),
        ],
        placed(vec![
            preflight((0, 1), 40),
            fuel((0, 9), 40),
            crew((0, 14), 40),
            rocket((42, 0)),
            mission((42, 13), 34),
            controls((42, 18), 34),
        ]),
        placed(vec![
            rocket((0, 0)),
            mission((0, 13), 34),
            preflight((0, 18), 44),
            fuel((0, 26), 44),
            crew((0, 31), 44),
        ]),
    );
    let more_checks = vec![
        line("[x] Theme     ", Field::ThemeName),
        line("[x] Terminal  ", Field::App),
    ];
    let more_keys = text_lines(&[
        ("[ ] Ctrl+L    ", "clear the screen"),
        ("[ ] Ctrl+A    ", "start of line"),
    ]);
    large(
        wide,
        placed(vec![
            // The checklist is spread down the height of the rocket and its strip, the keys level with
            // the strip. The rocket is narrow enough for it to stay beside it in any large window.
            with(preflight((0, 1), 56), more_checks),
            fuel((0, 17), 56),
            crew((0, 29), 56),
            with(controls((0, 42), 56), more_keys),
            // It grows to the edge of a window of 223 columns, and no further from its strip.
            up_to(
                enlarged(
                    "art",
                    "rocket-launch-large",
                    (72, 0),
                    (132, 40),
                    crop(7, 0, 7, 0),
                ),
                151,
            ),
            // As tall as the keys beside it.
            Piece {
                height: 6,
                ..with(mission((62, 42), 136), vec![line("", Field::Tip)])
            },
        ]),
    )
}

fn bare(lines: Vec<BoxLine>) -> TextBox {
    headed("", ColorRole::Accent, lines)
}

/// A neon sign and a rainy street over one strip of facts.
fn neon_street() -> Template {
    let strip = |id: &str, at, width, lines| {
        let text = TextBox {
            fill: Fill::Solid,
            label_color: ColorRole::Accent,
            ..bare(lines)
        };
        text_at(id, at, width, text)
    };
    let system = |at, width| {
        let lines = vec![
            line(" OS    ", Field::Os),
            line(" Kernel", Field::Kernel),
            line(" Shell ", Field::Shell),
        ];
        strip("system", at, width, lines)
    };
    let machine = |at, width| {
        let lines = vec![
            line(" Memory", Field::Memory),
            line(" Disk  ", Field::Disk),
            line(" Load  ", Field::Load),
        ];
        strip("machine", at, width, lines)
    };
    let session = |at, width| {
        let lines = vec![
            line(" User  ", Field::User),
            line(" Host  ", Field::Host),
            line(" Uptime", Field::Uptime),
        ];
        strip("session", at, width, lines)
    };
    let today = |at, width| {
        let lines = vec![
            line(" Theme    ", Field::ThemeName),
            line(" Window   ", Field::TerminalSize),
            line(" Processes", Field::Processes),
        ];
        strip("today", at, width, lines)
    };
    // The small sign without the blank cells beside it.
    let sign = || {
        trimmed(
            picture("art", "neon-sign-small", (0, 0), (30, 12)),
            crop(2, 0, 2, 0),
        )
    };
    let street = |at, size| picture("art-2", "rainy-city-small", at, size);
    // Without the rain high above the roofs, so that the street stands close under the sign.
    let near = Crop {
        top: 3,
        ..Crop::default()
    };
    // In one column every label is as long as the longest, so that the values line up.
    let level = |mut piece: Piece| {
        if let PieceKind::Text(text) = &mut piece.kind {
            for line in &mut text.lines {
                line.label = format!("{:<10}", line.label);
            }
        }
        piece
    };
    // One blank column is left at each side: cropped closer, the small sign of a low window would
    // lose its frame.
    let wide_sign = Crop {
        bottom: 1,
        ..crop(5, 0, 5, 0)
    };
    let wide = sized(
        "neon-street",
        "Neon street",
        "A neon sign and a rainy street over one strip of facts.",
        vec![
            trimmed(
                picture("art", "neon-sign-large", (0, 1), (62, 21)),
                wide_sign,
            ),
            // Twice as wide at most in a wider window, so that whole houses are left of it.
            up_to(
                trimmed(
                    picture("art-2", "rainy-city", (74, 0), (38, 22)),
                    crop(21, 0, 13, 0),
                ),
                76,
            ),
            // A column is free in the middle of the strip, so that rounding in a narrower
            // window does not run one box into the next.
            system((0, 23), 31),
            machine((31, 23), 25),
            session((57, 23), 29),
            today((86, 23), 26),
        ],
        placed(vec![
            sign(),
            street((42, 0), ART),
            system((0, 13), 38),
            machine((38, 13), 38),
            session((0, 16), 38),
            today((38, 16), 38),
        ]),
        placed(vec![
            sign(),
            trimmed(street((0, 12), (34, 9)), near),
            level(system((0, 22), 44)),
            level(machine((0, 25), 44)),
            level(session((0, 28), 44)),
            today((0, 31), 44),
        ]),
    );
    large(
        wide,
        placed(vec![
            enlarged(
                "art",
                "neon-sign-large",
                (0, 1),
                (132, 44),
                crop(10, 0, 10, 2),
            ),
            // No wider than here: a taller city would push the strip away from under the sign.
            up_to(
                enlarged(
                    "art-2",
                    "rainy-city",
                    (126, 0),
                    (144, 44),
                    crop(43, 0, 27, 0),
                ),
                74,
            ),
            with(system((0, 45), 55), vec![line(" App   ", Field::App)]),
            with(machine((55, 45), 50), vec![line(" CPU   ", Field::Cpu)]),
            with(session((105, 45), 48), vec![line(" GPU   ", Field::Gpu)]),
            with(today((153, 45), 47), vec![line(" Date     ", Field::Date)]),
        ]),
    )
}

/// The labels without the padding after them, for a box that has no column to spare.
fn tight(mut piece: Piece) -> Piece {
    if let PieceKind::Text(text) = &mut piece.kind {
        for line in &mut text.lines {
            line.label.truncate(line.label.trim_end().len());
        }
    }
    piece
}

/// Falling water in the middle, readings on both banks.
fn waterfall() -> Template {
    let heading = |id: &str, at, width, rule: &str, align| {
        let text = TextBox {
            value_color: ColorRole::Cyan,
            ..bare(text_lines(&[("", rule)]))
        };
        text_at(id, at, width, aligned(align, text))
    };
    let machine = |at, width| {
        let lines = vec![
            line("Host   ", Field::Host),
            line("CPU    ", Field::Cpu),
            line("GPU    ", Field::Gpu),
            line("Memory ", Field::Memory),
            line("Disk   ", Field::Disk),
        ];
        text_at("machine", at, width, bare(lines))
    };
    let system = |at, width| {
        let lines = vec![
            line("OS     ", Field::Os),
            line("Kernel ", Field::Kernel),
            line("Shell  ", Field::Shell),
            line("Theme  ", Field::ThemeName),
        ];
        text_at("system", at, width, bare(lines))
    };
    let session = |at, width| {
        let lines = vec![
            line("User     ", Field::User),
            line("Uptime   ", Field::Uptime),
            line("Load     ", Field::Load),
            line("Processes", Field::Processes),
            line("Window   ", Field::TerminalSize),
        ];
        text_at("session", at, width, bare(lines))
    };
    let keys = |at, width| {
        let lines = text_lines(&[
            ("Tab      ", "finish a name"),
            ("Ctrl+R   ", "find in history"),
            ("Ctrl+L   ", "clear the screen"),
            ("Ctrl+C   ", "stop a program"),
        ]);
        text_at("keys", at, width, bare(lines))
    };
    let hello = |at, width| {
        let lines = vec![
            line("", Field::Greeting),
            line("", Field::Date),
            line("", Field::Tip),
        ];
        text_at("hello", at, width, aligned(TextAlign::Center, bare(lines)))
    };
    let left = TextAlign::Left;
    // At the right edge, so that a heading too long for its box still ends there.
    let right = TextAlign::Right;
    // The small falls, without the empty sides and the empty row over them.
    let falls = Crop {
        top: 1,
        ..crop(5, 0, 5, 0)
    };
    let top = Crop {
        top: 1,
        ..Crop::default()
    };
    let wide = sized(
        "waterfall",
        "Waterfall",
        "Falling water in the middle, readings on both banks.",
        vec![
            trimmed(
                picture("art", "waterfall-large", (33, 0), (44, 22)),
                crop(14, 0, 14, 0),
            ),
            heading("h-machine", (0, 3), 29, "MACHINE ──────────────────", left),
            machine((0, 5), 27),
            heading("h-system", (0, 13), 29, "SYSTEM ───────────────────", left),
            system((0, 15), 27),
            heading(
                "h-session",
                (83, 3),
                29,
                "────────────────── SESSION",
                right,
            ),
            session((83, 5), 29),
            heading("h-keys", (83, 13), 29, "───────────────────── KEYS", right),
            keys((83, 15), 29),
            hello((30, 23), 52),
        ],
        placed(vec![
            trimmed(picture("art", "waterfall-small", (27, 0), (24, 11)), falls),
            heading("h-machine", (0, 1), 26, "MACHINE ──────────────────", left),
            tight(machine((0, 3), 26)),
            heading("h-system", (0, 10), 26, "SYSTEM ───────────────────", left),
            tight(system((0, 12), 26)),
            heading("h-session", (52, 1), 24, "──────────────── SESSION", right),
            tight(session((52, 3), 24)),
            heading("h-keys", (52, 10), 24, "─────────────────── KEYS", right),
            tight(keys((52, 12), 24)),
            hello((27, 12), 24),
        ]),
        placed(vec![
            trimmed(picture("art", "waterfall-small", (0, 0), (34, 11)), top),
            hello((0, 12), 34),
            heading(
                "h-machine",
                (0, 16),
                34,
                "MACHINE ──────────────────────────",
                left,
            ),
            machine((0, 18), 44),
            heading(
                "h-system",
                (0, 24),
                34,
                "SYSTEM ───────────────────────────",
                left,
            ),
            system((0, 26), 44),
            heading(
                "h-session",
                (0, 31),
                34,
                "SESSION ──────────────────────────",
                left,
            ),
            session((0, 33), 44),
        ]),
    );
    let more_keys = text_lines(&[("Ctrl+A   ", "start of line")]);
    // The right column is set in, so that the readings stay beside the falls in any large window
    // and its headings end at the edge.
    let machine_rule = "MACHINE ──────────────────";
    let system_rule = "SYSTEM ───────────────────";
    let session_rule = "────────────────── SESSION";
    let keys_rule = "───────────────────── KEYS";
    large(
        wide,
        placed(vec![
            enlarged(
                "art",
                "waterfall-large",
                (58, 0),
                (152, 42),
                crop(34, 0, 34, 0),
            ),
            heading("h-machine", (0, 8), 32, machine_rule, left),
            machine((0, 10), 40),
            heading("h-system", (0, 27), 32, system_rule, left),
            with(system((0, 29), 40), vec![line("Terminal ", Field::App)]),
            heading("h-session", (168, 8), 32, session_rule, right),
            session((168, 10), 32),
            heading("h-keys", (168, 27), 32, keys_rule, right),
            with(keys((168, 29), 32), more_keys),
            hello((58, 43), 84),
        ]),
    )
}

/// A turning light over a sea as wide as the window, with the readings under it.
fn lighthouse_watch() -> Template {
    let head = || vec![line("", Field::Greeting), line("", Field::Date)];
    let facts = || {
        vec![
            line("Host    ", Field::Host),
            line("OS      ", Field::Os),
            line("Kernel  ", Field::Kernel),
            line("Shell   ", Field::Shell),
        ]
    };
    let gauges = || {
        vec![
            line("CPU     ", Field::Cpu),
            line("Memory  ", Field::Memory),
            line("Disk    ", Field::Disk),
            line("Load    ", Field::Load),
            line("Uptime  ", Field::Uptime),
        ]
    };
    let part = |id: &str, title: &str, at, width, lines| {
        text_at(id, at, width, headed(title, ColorRole::Yellow, lines))
    };
    // One box for the medium and small sizes, a dot between its groups.
    let watch = |at, width| {
        let dot = || text_lines(&[("", "·")]);
        let lines = [head(), dot(), facts(), dot(), gauges()].concat();
        part("watch", "THE WATCH", at, width, lines)
    };
    let tip = |at, width| text_at("tip", at, width, bare(vec![line("", Field::Tip)]));
    let dots = |at, width| text_at("dots", at, width, bare(vec![line("", Field::ColorDots)]));
    // From edge to edge, so that the sea ends nowhere in the window. Only empty sky and the deepest
    // water are cut: the lamp stays, and the two rows of sea that the boat dips into.
    let light = |id, drawn, cut| enlarged("art", id, (0, 0), drawn, cut);
    let wide = sized(
        "lighthouse-watch",
        "Lighthouse watch",
        "A turning light over a sea as wide as the window, the readings under it.",
        vec![
            light("lighthouse", (112, 34), crop(0, 5, 0, 6)),
            part(
                "watch",
                "THE WATCH",
                (0, 24),
                36,
                [
                    head(),
                    vec![line("", Field::Tip), line("", Field::ColorDots)],
                ]
                .concat(),
            ),
            part("facts", "THE STATION", (38, 24), 36, facts()),
            part("gauges", "THE GAUGES", (76, 24), 36, gauges()[1..].to_vec()),
        ],
        placed(vec![
            light("lighthouse", (76, 23), crop(0, 3, 0, 2)),
            part(
                "watch",
                "THE WATCH",
                (0, 19),
                37,
                [head(), facts()].concat(),
            ),
            part("gauges", "THE GAUGES", (39, 19), 37, gauges()),
            dots((39, 26), 37),
        ]),
        placed(vec![
            light("lighthouse-small", (44, 17), crop(0, 2, 0, 0)),
            watch((0, 16), 44),
            tip((0, 31), 44),
            dots((0, 33), 44),
        ]),
    );
    let station = vec![
        line("Theme   ", Field::ThemeName),
        line("Window  ", Field::TerminalSize),
    ];
    let watched = vec![line("", Field::Tip), line("", Field::ColorDots)];
    let counted = vec![line("Procs   ", Field::Processes)];
    large(
        wide,
        placed(vec![
            light("lighthouse", (200, 61), crop(0, 9, 0, 11)),
            part(
                "watch",
                "THE WATCH",
                (0, 42),
                64,
                [head(), watched].concat(),
            ),
            part(
                "facts",
                "THE STATION",
                (68, 42),
                64,
                [facts(), station].concat(),
            ),
            part(
                "gauges",
                "THE GAUGES",
                (136, 42),
                64,
                [gauges(), counted].concat(),
            ),
        ]),
    )
}

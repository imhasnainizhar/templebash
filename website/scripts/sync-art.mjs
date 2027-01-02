// Refreshes public/art and the icon from the design library, and the start-screen templates from the
// app's own code (needs cargo): pnpm sync-art
import { execFileSync } from 'node:child_process';
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { GALLERY_PIECES, SMALL_PIECES, WIDE_PIECES } from '../lib/pieces.ts';

const site = new URL('../', import.meta.url);
const library = new URL('../docs/design-system/art/', site);
const out = new URL('public/art/', site);

rmSync(out, { recursive: true, force: true });
mkdirSync(new URL('pieces/', out), { recursive: true });
copyFileSync(new URL('palettes.json', library), new URL('palettes.json', out));

const gallery = GALLERY_PIECES.flatMap((piece) => [piece.wide, piece.small]);

for (const id of new Set([...WIDE_PIECES, ...SMALL_PIECES, ...gallery])) {
  const { name, columns, rows, frame_ms, lines, roles, frames } = JSON.parse(
    readFileSync(new URL(`pieces/${id}.json`, library), 'utf8'),
  );
  const piece = { name, columns, rows, frame_ms, lines, roles, frames };
  writeFileSync(new URL(`pieces/${id}.json`, out), JSON.stringify(piece));
}

copyFileSync(new URL('../packaging/icon/templebash.svg', site), new URL('app/icon.svg', site));

// Every built-in template, drawn by tb-core's own start screen code at its four sizes, in each theme,
// with sample values. Nothing about a template is written by hand here.
const DUMP = String.raw`
use std::collections::HashMap;
use serde_json::{Map, json};
use tb_core::builtin;
use tb_core::color::ColorRole;
use tb_core::start::{Screen, WIDE_REST, compose, pace};
use tb_core::template::{Field, Fill, LARGE_COLUMNS, LARGE_ROWS, PieceKind};

fn code(role: ColorRole) -> char {
    use ColorRole::*;
    match role {
        Text => 't', Dim => 'd', Faint => 'f', Accent => 'a', Red => 'r',
        Green => 'g', Yellow => 'y', Blue => 'b', Magenta => 'm', Cyan => 'c',
    }
}

fn main() {
    let mut out = Vec::new();
    for template in builtin::templates() {
        let mut views = Map::new();
        for theme in builtin::themes() {
            let mut values: HashMap<Field, String> = [
                (Field::App, env!("APP_VERSION")),
                (Field::Greeting, "Good morning, visitor"),
                (Field::User, "visitor"),
                (Field::Host, "templebash"),
                (Field::Os, "Arch Linux x86_64"),
                (Field::Kernel, "6.18.2"),
                (Field::Shell, "bash 5.2"),
                (Field::Cpu, "Sample CPU, 8 cores"),
                (Field::Gpu, "Sample GPU"),
                (Field::Memory, "6.1 / 15.4 GiB"),
                (Field::Disk, "214 / 931 GiB"),
                (Field::Uptime, "2h 14m"),
                (Field::Load, "0.20 0.15 0.10"),
                (Field::Processes, "184"),
                (Field::Date, "Friday 1 January 2027 · 09:41"),
                (Field::Tip, "Type / for commands"),
            ]
            .map(|(field, value)| (field, value.to_owned()))
            .into();
            values.insert(Field::ThemeName, theme.name.clone());
            let mut sizes = Map::new();
            // The large size in the window it is designed for, whose rows say how far pictures grow.
            // The others with rows to spare, so that nothing gives way.
            for (size, columns, rows, room) in [
                ("large", LARGE_COLUMNS, LARGE_ROWS, LARGE_ROWS),
                ("wide", 112, 35, 200),
                ("medium", 76, 35, 200),
                ("small", 44, 40, 200),
            ] {
                values.insert(Field::TerminalSize, format!("{columns}\u{d7}{rows}"));
                let canvas = compose(&Screen {
                    template,
                    columns,
                    rows: room,
                    cell_width: 8.4,
                    theme_art: &theme.art,
                    own_art: &[],
                    values: &values,
                    time_ms: 0,
                });
                let (mut lines, mut roles, mut fills) = (Vec::new(), Vec::new(), Vec::new());
                for (row, cells) in canvas.rows().iter().enumerate() {
                    let chars = cells.iter().map(|c| if c.ch == WIDE_REST { ' ' } else { c.ch });
                    lines.push(chars.collect::<String>().trim_end().to_owned());
                    let used = lines[row].chars().count();
                    roles.push(cells.iter().take(used).map(|c| code(c.role)).collect::<String>());
                    let mut col = 0;
                    while col < cells.len() {
                        let from = col;
                        while col < cells.len() && cells[col].fill != Fill::None {
                            col += 1;
                        }
                        if col > from {
                            fills.push([from, row, col - from]);
                        }
                        col += 1;
                    }
                }
                while lines.last().is_some_and(String::is_empty) {
                    lines.pop();
                    roles.pop();
                }
                sizes.insert(size.into(), json!({ "columns": columns, "lines": lines, "roles": roles, "fills": fills }));
            }
            views.insert(theme.id.as_str().into(), sizes.into());
        }
        let boxes: Vec<&str> = template
            .pieces
            .iter()
            .filter_map(|piece| match &piece.kind {
                PieceKind::Text(text) => Some(text.title.as_str()),
                PieceKind::Art { frame, .. } => frame.as_ref().map(|f| f.title.as_str()),
            })
            .filter(|title| title.chars().any(char::is_alphabetic))
            .collect();
        let moves = builtin::themes().iter().any(|theme| pace(template, &theme.art, &[]).is_some());
        out.push(json!({
            "id": template.id.as_str(),
            "name": template.name,
            "note": template.note,
            "moves": moves,
            "boxes": boxes,
            "views": views,
        }));
    }
    println!("{}", serde_json::to_string(&out).expect("json"));
}
`;

function dumpTemplates() {
  const repo = new URL('../', site);
  const dir = mkdtempSync(join(tmpdir(), 'tb-templates-'));
  try {
    const manifest = readFileSync(new URL('Cargo.toml', repo), 'utf8');
    const version = /^version = "([^"]+)"/m.exec(manifest)?.[1];
    mkdirSync(join(dir, 'src'));
    writeFileSync(join(dir, 'src/main.rs'), DUMP);
    writeFileSync(
      join(dir, 'Cargo.toml'),
      `[workspace]
[package]
name = "dump-templates"
version = "0.0.0"
edition = "2024"
[dependencies]
serde_json = "1.0"
tb-core = { path = ${JSON.stringify(fileURLToPath(new URL('crates/tb-core', repo)))} }
`,
    );
    // The app's own locked versions, so nothing new is fetched.
    copyFileSync(new URL('Cargo.lock', repo), join(dir, 'Cargo.lock'));
    const env = { ...process.env, APP_VERSION: version, CARGO_TARGET_DIR: join(dir, 'target') };
    const json = execFileSync('cargo', ['run', '--quiet', '--offline'], { cwd: dir, env, maxBuffer: 64 << 20 });
    return JSON.parse(json);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

// One file per template: its rows once, then which rows make each theme's four sizes.
const templates = dumpTemplates();
mkdirSync(new URL('templates/', out), { recursive: true });
for (const { id, views } of templates) {
  const rows = new Map();
  const index = (line, roles) => {
    const key = JSON.stringify([line, roles]);
    if (!rows.has(key)) rows.set(key, rows.size);
    return rows.get(key);
  };
  for (const sizes of Object.values(views)) {
    for (const view of Object.values(sizes)) {
      view.rows = view.lines.map((line, row) => index(line, view.roles[row]));
      delete view.lines;
      delete view.roles;
    }
  }
  const table = [...rows.keys()].map((key) => JSON.parse(key));
  writeFileSync(new URL(`templates/${id}.json`, out), JSON.stringify({ table, views }));
}

const list = templates
  .map(({ id, name, note, moves, boxes }) => {
    const entry = JSON.stringify({ id, name, note, moves, boxes });
    return `  ${entry},\n`;
  })
  .join('');
writeFileSync(
  new URL('lib/templates.ts', site),
  `// Written by scripts/sync-art.mjs from crates/tb-core/src/builtin_templates*. Do not edit by hand.
export const TEMPLATES = [
${list}] as const;

export type TemplateId = (typeof TEMPLATES)[number]['id'];
`,
);

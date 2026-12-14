//! Rendering interface with ratatui.

use std::time::Duration;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::{
    Block, BorderType, Borders, Cell, Clear, Paragraph, Row, Table, TableState, Wrap,
};

use crate::app::{App, Focus, SortDir, SortKey};
use crate::audio::PlaybackState;
use crate::radio::Station;
use crate::world;
use ratatui::widgets::canvas::Canvas;

/// Height of the audio visualizer section.
const VISUALIZER_HEIGHT: u16 = 12;

/// Maximum height of the artwork in the station panel.
const MAX_ART_HEIGHT: usize = 8;

/// Maximum width of the artwork in the station panel.
const MAX_ART_WIDTH: usize = 16;

/// Startup banner: 7 glyphs (M Y R A D I O), 5 rows × 5 columns each.
const SPLASH_LETTERS: [[&str; 5]; 7] = [
    ["█    █", "██  ██", "█ ██ █", "█  █ █", "█    █"],
    ["█   █", " █ █ ", "  █  ", "  █  ", "  █  "],
    ["████ ", "█  █ ", "███  ", "█ █  ", "█  █ "],
    [" ██  ", "█  █ ", "████ ", "█  █ ", "█  █ "],
    ["███  ", "█  █ ", "█  █ ", "█  █ ", "███  "],
    [" ██  ", " █   ", " █   ", " █   ", " ██  "],
    [" ██  ", "█  █ ", "█  █ ", "█  █ ", " ██  "],
];

/// Total banner width: 7 letters × 5 + 6 separator spaces × 2.
const SPLASH_WIDTH: usize = 7 * 5 + 6 * 2;

/// Interval between banner letter appearances.
const SPLASH_REVEAL_STEP: Duration = Duration::from_millis(90);

/// Duration of the rainbow color cycle on the banner.
const SPLASH_COLOR_CYCLE: Duration = Duration::from_secs(3);

/// Width of the FM tuner graphic (scale columns).
const TUNER_WIDTH: usize = 44;

/// Period of the automatic scan sweep of the tuner probe.
const TUNER_SWEEP: Duration = Duration::from_millis(2500);

/// Dummy stations (scale fraction, MHz label) where the probe stops.
const TUNER_STATIONS: &[(f32, &str)] = &[(0.30, "96.3"), (0.55, "106.5"), (0.80, "102.7")];

/// Draw the entire interface in the current frame.
pub fn render(frame: &mut Frame<'_>, app: &mut App) {
    if app.splash {
        render_splash(frame, frame.area(), app);
        return;
    }

    let area = frame.area();
    let viz_height = if app.visualizer && app.playback.is_active() {
        VISUALIZER_HEIGHT
    } else {
        0
    };

    let chunks = Layout::vertical([
        Constraint::Length(3),
        Constraint::Length(10),
        Constraint::Min(8),
        Constraint::Length(viz_height),
        Constraint::Length(3),
        Constraint::Length(1),
    ])
    .split(area);

    render_header(frame, chunks[0], app);
    render_search(frame, chunks[1], app);
    render_body(frame, chunks[2], app);
    if viz_height > 0 {
        render_visualizer(frame, chunks[3], app);
    }
    render_status(frame, chunks[4], app);
    render_help(frame, chunks[5]);

    if app.menu_open {
        render_menu(frame, area);
    }
    if app.world_expanded {
        render_world_popup(frame, area, app);
    }
}

/// A menu command column: title and list of (key, description) pairs.
struct MenuColumn {
    title: &'static str,
    items: &'static [(&'static str, &'static str)],
}

/// Menu command sections grouped by category.
const MENU_COLUMNS: &[MenuColumn] = &[
    MenuColumn {
        title: " Navigation ",
        items: &[
            ("↑/↓ or j/k", "move selection"),
            ("PgUp/PgDn", "prev/next page"),
            ("</>", "prev/next page"),
            ("Tab", "next field"),
            ("Esc", "back to results"),
            ("/ or i", "focus name"),
            ("t", "focus tag"),
            ("o", "focus filters"),
        ],
    },
    MenuColumn {
        title: " Playback ",
        items: &[
            ("Enter", "play"),
            ("p/Space", "pause/resume"),
            ("s", "stop"),
            ("+/-", "volume"),
            ("v", "visualizer"),
        ],
    },
    MenuColumn {
        title: " Favorites ",
        items: &[
            ("f", "add favorite"),
            ("F", "favorites list"),
            ("h", "history list"),
            ("S", "save favorites"),
            ("n", "sort by name"),
            ("c", "sort by country"),
        ],
    },
    MenuColumn {
        title: " Other ",
        items: &[
            ("r", "repeat search"),
            ("w", "world map"),
            ("m", "open/close menu"),
            ("q/Ctrl-C", "quit"),
            ("mouse", "click and scroll"),
        ],
    },
];

/// Shows the command popup centered over the interface.
fn render_menu(frame: &mut Frame<'_>, area: Rect) {
    let popup = centered_rect(area, 110, 15);
    frame.render_widget(Clear, popup);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .title(" Commands ");
    let inner = block.inner(popup);
    frame.render_widget(block, popup);

    let columns = Layout::horizontal([Constraint::Percentage(25); 4]).split(inner);
    for (column, column_area) in MENU_COLUMNS.iter().zip(columns.iter()) {
        let lines: Vec<Line> = column
            .items
            .iter()
            .map(|(key, description)| {
                Line::from(vec![
                    Span::styled(
                        *key,
                        Style::new().fg(Color::Cyan).add_modifier(Modifier::BOLD),
                    ),
                    Span::raw("  "),
                    Span::styled(*description, Style::new().dim()),
                ])
            })
            .collect();
        frame.render_widget(
            Paragraph::new(Text::from(lines)).block(Block::default().title(column.title)),
            *column_area,
        );
    }
}

/// Calculates a rect centered in the given area, within terminal limits.
fn centered_rect(area: Rect, width: u16, height: u16) -> Rect {
    let width = width.min(area.width);
    let height = height.min(area.height);
    let x = area.x + (area.width.saturating_sub(width)) / 2;
    let y = area.y + (area.height.saturating_sub(height)) / 2;
    Rect {
        x,
        y,
        width,
        height,
    }
}

/// Animated startup banner: letters appear one by one, then a color wave
/// rotates over time. It closes on the first key or after the timeout.
fn render_splash(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .title(" 📻 myradio ");
    let inner = block.inner(area);

    let width = usize::from(inner.width);
    let elapsed = app.splash_started.elapsed();

    // banner + version + empty line + tuner + empty line + hint
    let total = 5 + 1 + 3 + 1 + 1;
    let top = usize::from(inner.height).saturating_sub(total) / 2;
    let base_pad = width.saturating_sub(SPLASH_WIDTH) / 2;

    let mut lines = vec![Line::default(); top];
    let cycle_ms = SPLASH_COLOR_CYCLE.as_millis();
    let shift = ((elapsed.as_millis() % cycle_ms) * 360 / cycle_ms) as u16 % 360;

    for row in 0..5 {
        let mut spans = vec![Span::raw(" ".repeat(base_pad))];
        for (index, glyph) in SPLASH_LETTERS.iter().enumerate() {
            if index > 0 {
                spans.push(Span::raw("  "));
            }
            let revealed = elapsed >= SPLASH_REVEAL_STEP * index as u32;
            if revealed {
                let hue = (index as u16 * 51 + shift) % 360;
                let color = hsv_to_rgb(hue, 0.85, 0.95);
                spans.push(Span::styled(
                    glyph[row],
                    Style::new().fg(color).add_modifier(Modifier::BOLD),
                ));
            } else {
                spans.push(Span::raw("     "));
            }
        }
        lines.push(Line::from(spans));
    }

    lines.push(Line::default());
    lines.push(centered(
        &format!("v{}", app_version()),
        width,
        Style::new().fg(Color::Yellow).add_modifier(Modifier::BOLD),
    ));
    lines.extend(render_tuner(width, elapsed));
    lines.push(Line::default());
    lines.push(centered(
        "Press any key to continue…",
        width,
        Style::new().dim(),
    ));

    frame.render_widget(Paragraph::new(Text::from(lines)).block(block), area);
}

/// Converte un colore HSV (0..360, 0..1, 0..1) in RGB ratatui.
#[must_use]
fn hsv_to_rgb(hue: u16, saturation: f32, value: f32) -> Color {
    let chroma = value * saturation;
    let muted = chroma * (1.0 - (((hue as f32 / 60.0) % 2.0) - 1.0).abs());
    let offset = value - chroma;
    let (red, green, blue) = match hue / 60 {
        0 => (chroma, muted, 0.0),
        1 => (muted, chroma, 0.0),
        2 => (0.0, chroma, muted),
        3 => (0.0, muted, chroma),
        4 => (muted, 0.0, chroma),
        _ => (chroma, 0.0, muted),
    };
    let to_byte = |component: f32| ((component + offset) * 255.0).round() as u8;
    Color::Rgb(to_byte(red), to_byte(green), to_byte(blue))
}

/// Scala FM animata con sonda che scorre e si ferma su stazioni.
fn render_tuner(width: usize, elapsed: Duration) -> Vec<Line<'static>> {
    let band = width.min(TUNER_WIDTH);
    if band == 0 {
        return Vec::new();
    }
    let needle = tuner_needle(elapsed, band);
    let (locked_label, needle_color) = tuner_lock(elapsed);

    // scala con etichette.
    let mut scale = vec![' '; band];
    put_label(&mut scale, "88.0", 0, band);
    put_label(&mut scale, "107.9 MHz", band - 1, band);
    for (frac, label) in TUNER_STATIONS {
        let col = ((frac * (band as f32 - 1.0)).round() as usize).min(band - 1);
        put_label(&mut scale, label, col, band);
    }
    let scale_text: String = scale.iter().collect();
    let scale_line = centered_line(&scale_text, width, Style::new().dim());

    // binario con sonda.
    let mut rail = vec!['─'; band];
    for (frac, _label) in TUNER_STATIONS {
        let col = ((frac * (band as f32 - 1.0)).round() as usize).min(band - 1);
        rail[col] = '|';
    }
    rail[needle] = '▲';
    let mut spans = Vec::with_capacity(band);
    let pad = width.saturating_sub(band) / 2;
    spans.push(Span::raw(" ".repeat(pad)));
    for (col, ch) in rail.iter().enumerate() {
        let style = if col == needle {
            Style::new().fg(needle_color)
        } else {
            Style::new().dim()
        };
        spans.push(Span::styled(ch.to_string(), style));
    }
    let rail_line = Line::from(spans);

    let status = if let Some(label) = locked_label {
        format!("▶ {label} MHz")
    } else {
        "looking for a station…".to_string()
    };
    let status_style = if locked_label.is_some() {
        Style::new().fg(Color::Green).add_modifier(Modifier::BOLD)
    } else {
        Style::new().dim()
    };
    let status_line = centered_line(&status, width, status_style);

    vec![scale_line, rail_line, status_line]
}

/// Posizione della sonda in colonne (sweep unidirezionale che si resetta).
fn tuner_needle(elapsed: Duration, band_width: usize) -> usize {
    let frac =
        (elapsed.as_millis() % TUNER_SWEEP.as_millis()) as f32 / TUNER_SWEEP.as_millis() as f32;
    let col = (frac * (band_width as f32 - 1.0)).round() as usize;
    col.clamp(0, band_width.saturating_sub(1))
}

/// Eventualo "blocco" della sonda su una stazione (finestra attorno alla posizione).
fn tuner_lock(elapsed: Duration) -> (Option<&'static str>, Color) {
    let frac =
        (elapsed.as_millis() % TUNER_SWEEP.as_millis()) as f32 / TUNER_SWEEP.as_millis() as f32;
    let within = |station: f32| (frac - station).abs() < 0.05;
    for (frac_s, label) in TUNER_STATIONS {
        if within(*frac_s) {
            return (Some(label), Color::Green);
        }
    }
    (None, Color::Yellow)
}

/// Inserisce un testo centrato sulla colonna `at` (con accorgimenti di bordo).
fn put_label(buf: &mut [char], text: &str, at: usize, band: usize) {
    let center = at.min(band.saturating_sub(1));
    let start = center.saturating_sub(text.chars().count() / 2);
    for (i, ch) in text.chars().enumerate() {
        let idx = start + i;
        if idx < buf.len() {
            buf[idx] = ch;
        }
    }
}

/// Righe di testo centrata (singola stringa + stile).
fn centered_line(text: &str, width: usize, style: Style) -> Line<'static> {
    let text_len = text.chars().count();
    let pad = width.saturating_sub(text_len) / 2;
    Line::from(vec![
        Span::raw(" ".repeat(pad)),
        Span::styled(text.to_string(), style),
    ])
}

/// Crea una riga di testo centrata orizzontalmente su `width`.
fn centered(text: &str, width: usize, style: Style) -> Line<'static> {
    let text_len = text.chars().count();
    let pad = width.saturating_sub(text_len) / 2;
    Line::from(vec![
        Span::raw(" ".repeat(pad)),
        Span::styled(text.to_string(), style),
    ])
}

fn render_header(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let now_playing_label = app.now_playing.as_ref().map_or_else(
        || "myradio".to_string(),
        |station| format!("now playing {}", station.name),
    );
    let live_indicator = if app.playback.is_active() {
        " ▶️ Live".to_string()
    } else {
        String::new()
    };
    let title = format!(
        " 📻 myradio v{} By Gennaro Riccio  — {} {} ",
        app_version(),
        now_playing_label,
        live_indicator
    );
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .title(title)
        .title_style(Style::new().add_modifier(Modifier::BOLD).fg(Color::Cyan));
    let line = Line::from(Span::styled(
        "Internet radio client — search, select, and stream",
        Style::new().dim(),
    ));
    frame.render_widget(Paragraph::new(line).block(block), area);
}

/// Versione dell'applicazione (da `Cargo.toml`), es. `1.0.0`.
#[must_use]
fn app_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Etichetta (prefisso, testo di default) per il campo in base al focus.
fn focus_label(focused: bool, label: &'static str, fallback: &'static str) -> (String, bool) {
    let text = if focused {
        format!("[{label}] ")
    } else {
        format!("{fallback} ")
    };
    (text, focused)
}

fn render_search(frame: &mut Frame<'_>, area: Rect, app: &mut App) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .title(" Search ");

    let inner = block.inner(area);
    app.areas.query = Rect::new(inner.x, inner.y, inner.width, 1);
    app.areas.tag = Rect::new(inner.x, inner.y.saturating_add(1), inner.width, 1);
    app.areas.filter_country = Rect::new(inner.x, inner.y.saturating_add(2), inner.width, 1);
    app.areas.filter_language = Rect::new(inner.x, inner.y.saturating_add(3), inner.width, 1);
    app.areas.filter_codec = Rect::new(inner.x, inner.y.saturating_add(4), inner.width, 1);
    app.areas.filter_bitrate = Rect::new(inner.x, inner.y.saturating_add(5), inner.width, 1);

    let cursor = "▊";

    let query_focused = app.focus == Focus::Query;
    let tag_focused = app.focus == Focus::Tag;
    let country_focused = app.focus == Focus::FilterCountry;
    let lang_focused = app.focus == Focus::FilterLanguage;
    let codec_focused = app.focus == Focus::FilterCodec;
    let bitrate_focused = app.focus == Focus::FilterBitrate;

    let (query_label, _) = focus_label(query_focused, "Nome", "Nome ");
    let (tag_label, _) = focus_label(tag_focused, "Tag", "Tag  ");
    let (country_label, _) = focus_label(country_focused, "Paese", "Paese");
    let (lang_label, _) = focus_label(lang_focused, "Lingua", "Lingua");
    let (codec_label, _) = focus_label(codec_focused, "Codec", "Codec");
    let (bitrate_label, _) = focus_label(bitrate_focused, "Bitrate", "Bitrate");

    let field_value = |focused: bool, value: &str| -> String {
        if focused {
            format!("{value}{cursor}")
        } else {
            value.to_string()
        }
    };
    let field_style = |focused: bool| -> Style {
        if focused {
            Style::new().fg(Color::Yellow).add_modifier(Modifier::BOLD)
        } else {
            Style::new()
        }
    };

    // Check if any filter is active for visual indicator
    let filters_active = !app.filter_country.is_empty()
        || !app.filter_language.is_empty()
        || !app.filter_codec.is_empty()
        || !app.filter_min_bitrate.is_empty();
    let filter_dot = if filters_active { "● " } else { "  " };

    let text = Text::from(vec![
        Line::from(vec![
            Span::styled(query_label, Style::new().fg(Color::Cyan)),
            Span::styled(
                field_value(query_focused, &app.query),
                field_style(query_focused),
            ),
        ]),
        Line::from(vec![
            Span::styled(tag_label, Style::new().fg(Color::Cyan)),
            Span::styled(field_value(tag_focused, &app.tag), field_style(tag_focused)),
        ]),
        Line::from(vec![
            Span::styled(
                format!("{filter_dot}{country_label}"),
                Style::new().fg(Color::Cyan),
            ),
            Span::styled(
                field_value(country_focused, &app.filter_country),
                field_style(country_focused),
            ),
            Span::raw("  "),
            Span::styled(lang_label, Style::new().fg(Color::Cyan)),
            Span::styled(
                field_value(lang_focused, &app.filter_language),
                field_style(lang_focused),
            ),
        ]),
        Line::from(vec![
            Span::styled("  ", Style::new().fg(Color::Cyan)),
            Span::styled(codec_label, Style::new().fg(Color::Cyan)),
            Span::styled(
                field_value(codec_focused, &app.filter_codec),
                field_style(codec_focused),
            ),
            Span::raw("  "),
            Span::styled(bitrate_label, Style::new().fg(Color::Cyan)),
            Span::styled(
                field_value(bitrate_focused, &app.filter_min_bitrate),
                field_style(bitrate_focused),
            ),
            Span::styled(" kbps", Style::new().dim()),
        ]),
        Line::from(Span::styled(
            "Enter: search · Tab: next field · Esc: results · o: filters · r: repeat",
            Style::new().dim(),
        )),
    ]);

    frame.render_widget(Paragraph::new(text).block(block), area);
}

fn render_body(frame: &mut Frame<'_>, area: Rect, app: &mut App) {
    let chunks =
        Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)]).split(area);

    render_results(frame, chunks[0], app);
    // Right column split vertically: station info on top (25%), world globe at bottom (75%)
    // Maximized world size for detailed globe
    let right =
        Layout::vertical([Constraint::Percentage(25), Constraint::Percentage(75)]).split(chunks[1]);
    render_info(frame, right[0], app);
    render_world(frame, right[1], app);
}

fn render_results(frame: &mut Frame<'_>, area: Rect, app: &mut App) {
    let title = if app.loading {
        " Results — searching… ".to_string()
    } else if app.showing_favorites {
        format!(" Favorites ({}) ", app.stations.len())
    } else if app.showing_history {
        format!(" History ({}) ", app.stations.len())
    } else if app.stations.is_empty() {
        " Results (0) ".to_string()
    } else {
        let start = app.search_offset + 1;
        let end = app.search_offset + app.stations.len();
        format!(" Results {start}-{end} [Page {}] ", app.current_page())
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .title(title);

    app.areas.results = block.inner(area);

    if app.stations.is_empty() {
        let hint = if app.loading {
            "Loading…"
        } else if app.showing_favorites {
            "No favorites. Press f on a station to add it."
        } else if app.showing_history {
            "No history. Play a station to start recording."
        } else {
            "No stations. Enter a name in the search and press Enter."
        };
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(hint, Style::new().dim()))).block(block),
            area,
        );
        return;
    }

    let header = Row::new([
        Cell::from(Span::styled(
            "Fav",
            Style::new().add_modifier(Modifier::BOLD),
        )),
        Cell::from(Span::styled(
            sort_header(app, SortKey::Name, "Nome"),
            Style::new().add_modifier(Modifier::BOLD),
        )),
        Cell::from(Span::styled(
            sort_header(app, SortKey::Country, "Paese"),
            Style::new().add_modifier(Modifier::BOLD),
        )),
        Cell::from(Span::styled(
            "Codec",
            Style::new().add_modifier(Modifier::BOLD),
        )),
        Cell::from(Span::styled(
            "Bitrate",
            Style::new().add_modifier(Modifier::BOLD),
        )),
    ]);

    let rows: Vec<Row> = app
        .stations
        .iter()
        .map(|station| {
            let fav = if app.is_favorite(station) { "★" } else { "" };
            Row::new(vec![
                Cell::from(fav),
                Cell::from(station.name.as_str()),
                Cell::from(station.country.as_str()),
                Cell::from(station.codec.as_str()),
                Cell::from(station.bitrate_label()),
            ])
        })
        .collect();

    let widths = [
        Constraint::Length(3),
        Constraint::Min(18),
        Constraint::Length(14),
        Constraint::Length(7),
        Constraint::Length(10),
    ];

    let table = Table::new(rows, widths)
        .header(header.bottom_margin(0))
        .block(block)
        .row_highlight_style(Style::new().add_modifier(Modifier::REVERSED))
        .highlight_symbol("▶ ");

    let mut state = TableState::new().with_selected(Some(app.selected));
    frame.render_stateful_widget(table, area, &mut state);
    app.results_offset = state.offset();
}

/// Restituisce l'etichetta della colonna con eventuale indicatore di ordinamento.
fn sort_header(app: &App, key: SortKey, label: &str) -> String {
    match app.sort_key {
        Some(k) if k == key => match app.sort_dir {
            SortDir::Asc => format!("{label} ▲"),
            SortDir::Desc => format!("{label} ▼"),
        },
        _ => label.to_string(),
    }
}

fn render_info(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .title(" Station ");

    let text = match app.selected_station() {
        Some(station) => {
            let inner = block.inner(area);
            let mut lines = Vec::new();
            if let Some(image) = app.artworks.get(station) {
                let inner_w = usize::from(inner.width);
                let (art_width, art_height) =
                    art_size_for(image, inner_w, usize::from(inner.height));
                let art = crate::artwork::art_lines(image, art_width, art_height);
                let pad = inner_w.saturating_sub(art_width) / 2;
                for line in art {
                    let mut spans = vec![Span::raw(" ".repeat(pad))];
                    spans.extend(line.spans);
                    lines.push(Line::from(spans));
                }
            }
            if app.is_favorite(station) {
                lines.push(Line::from(Span::styled(
                    "★ Favorite",
                    Style::new().fg(Color::Yellow),
                )));
            }
            lines.extend(detail_lines(station));
            Text::from(lines)
        }
        None => Text::from(Line::from(Span::styled(
            "No station selected",
            Style::new().dim(),
        ))),
    };

    frame.render_widget(
        Paragraph::new(text).block(block).wrap(Wrap { trim: true }),
        area,
    );
}

/// Station detail lines shown below the optional artwork.
fn detail_lines(station: &Station) -> Vec<Line<'static>> {
    vec![
        Line::from(format!("Name:      {}", station.name)),
        Line::from(format!("Country:   {}", station.country)),
        Line::from(format!("State:     {}", station.state)),
        Line::from(format!("Language:  {}", station.language)),
        Line::from(format!("Codec:     {}", station.codec)),
        Line::from(format!("Bitrate:   {} kbps", station.bitrate)),
        Line::from(format!("Tags:      {}", station.tags.join(", "))),
        Line::from(format!("Votes:     {}", station.votes)),
        Line::from(format!("Homepage:  {}", station.homepage)),
        Line::from(format!("URL:       {}", station.url_resolved)),
    ]
}

fn render_world(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let selected = app.selected_station();
    let title = if let Some(station) = selected {
        let label = if !station.country.is_empty() {
            station.country.as_str()
        } else if !station.countrycode.is_empty() {
            station.countrycode.as_str()
        } else {
            "World"
        };
        format!(" World — {label} [w: enlarge] ")
    } else {
        " World [w: enlarge] ".to_string()
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .title(title);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.width < 10 || inner.height < 5 {
        return;
    }
    let coords = selected.and_then(world::station_coords);
    let rot = crate::globe::rotation_for(app.splash_started.elapsed());
    let canvas = Canvas::default()
        .x_bounds([-90.0, 90.0])
        .y_bounds([-90.0, 90.0])
        .paint(|ctx| {
            crate::globe::draw_globe(ctx, rot, coords);
        });
    frame.render_widget(canvas, inner);
}

fn render_world_popup(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let popup = centered_rect(area, 100, 32);
    frame.render_widget(Clear, popup);
    let selected = app.selected_station();
    let title = if let Some(station) = selected {
        format!(" World — {} [w/Esc: close] ", station.country)
    } else {
        " World [w/Esc: close] ".to_string()
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .title(title);
    let inner = block.inner(popup);
    frame.render_widget(block, popup);
    if inner.width < 10 || inner.height < 5 {
        return;
    }
    let coords = selected.and_then(world::station_coords);
    let rot = crate::globe::rotation_for(app.splash_started.elapsed());
    let canvas = Canvas::default()
        .x_bounds([-90.0, 90.0])
        .y_bounds([-90.0, 90.0])
        .paint(|ctx| {
            crate::globe::draw_globe(ctx, rot, coords);
        });
    frame.render_widget(canvas, inner);
}

/// Thumbnail size for artwork: width limited to [`MAX_ART_WIDTH`]
/// and height proportional to the image aspect ratio, within available space.
fn art_size_for(
    image: &image::RgbaImage,
    inner_width: usize,
    inner_height: usize,
) -> (usize, usize) {
    let art_width = inner_width.min(MAX_ART_WIDTH);
    let (iw, ih) = image.dimensions();
    let pixels_height = if iw == 0 {
        0.0
    } else {
        art_width as f32 * (ih as f32 / iw as f32)
    };
    let rows = (pixels_height / 2.0).round() as usize;
    let rows = rows.min(MAX_ART_HEIGHT).min(art_height_for(inner_height));
    (art_width, rows)
}

/// Height to dedicate to artwork, always leaving space for details.
fn art_height_for(inner_height: usize) -> usize {
    let height = inner_height.saturating_sub(12).min(MAX_ART_HEIGHT);
    if height >= 4 { height } else { 0 }
}

fn render_visualizer(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let chunks = Layout::vertical([Constraint::Length(3), Constraint::Min(3)]).split(area);

    let (current, history) = app.levels.snapshot();
    render_meter(frame, chunks[0], current);
    render_history(
        frame,
        chunks[1],
        &history,
        app.visualizer_started.elapsed(),
        app.playback,
    );
}

/// Color for a level percentage (0..100): a blue→cyan→green→yellow→red
/// gradient using explicit RGB so it looks the same on any terminal theme.
fn level_color(value: u64) -> Color {
    let steps: &[(u64, (u8, u8, u8))] = &[
        (15, (0, 110, 255)),  // blue
        (35, (0, 200, 255)),  // cyan
        (55, (0, 230, 90)),   // green
        (75, (255, 200, 0)),  // yellow
        (100, (255, 70, 70)), // red
    ];
    for &(threshold, (r, g, b)) in steps {
        if value < threshold {
            return Color::Rgb(r, g, b);
        }
    }
    Color::Rgb(255, 70, 70)
}

fn render_meter(frame: &mut Frame<'_>, area: Rect, pcent: f64) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .title(" Signal level ");

    let label = format!("{pcent:3.0}% ");
    let cols = area.width.checked_sub(8).unwrap_or(1);
    let bar_width = usize::from(cols);
    let filled = ((pcent / 100.0) * bar_width as f64).round() as usize;
    let filled = filled.min(bar_width);

    let color = level_color(pcent.round().clamp(0.0, 100.0) as u64);

    let bar = format!("{}{}", "█".repeat(filled), "░".repeat(bar_width - filled));
    let line = Line::from(vec![Span::raw(label), Span::styled(bar, color)]);

    frame.render_widget(Paragraph::new(line).block(block), area);
}

fn render_history(
    frame: &mut Frame<'_>,
    area: Rect,
    history: &[u64],
    elapsed: Duration,
    playback: PlaybackState,
) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .title(" Record level ");
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let height = usize::from(inner.height);
    let width = usize::from(inner.width);
    if height == 0 || width == 0 {
        return;
    }

    // Discrete bars: each bar is 2 cells wide with a 1-cell gap, so adjacent
    // bars stay visually separated. Each terminal row holds two half-block
    // pixels, giving bars 2*height discrete levels. Bars are drawn bottom-up;
    // the topmost cell of each bar (the peak) is always red and bold, the rest
    // is colored by the sample level.
    let bar_width = 2usize;
    let bar_gap = 1usize;
    let step = bar_width + bar_gap;
    let bars = width / step;
    if bars == 0 {
        return;
    }
    let start = history.len().saturating_sub(bars);

    let pixel_h = height * 2;

    // A slow, low-frequency ASCII highlight travels along the bottom row.
    // It is intentionally independent of the sampled bars and uses elapsed
    // playback time so it pauses/restarts with playback state.
    let travel_width = width.max(1);
    let phase = elapsed.as_millis() / 180;
    let highlight = if matches!(playback, PlaybackState::Playing) {
        (phase as usize * 2) % (travel_width * 2)
    } else {
        0
    };
    let highlight_col = if highlight < travel_width {
        highlight
    } else {
        travel_width.saturating_sub((highlight - travel_width) + 1)
    };

    let mut lines = Vec::with_capacity(height);
    for r in 0..height {
        let upper = pixel_h - 2 * r;
        let lower = upper - 1;
        let mut spans = Vec::with_capacity(width);
        for b in 0..bars {
            let value = history.get(start + b).copied().unwrap_or(0);
            let pixels = (value * u64::try_from(pixel_h).unwrap_or(0) / 100) as usize;
            let is_peak = pixels == upper || pixels == lower;
            let ch = if pixels >= upper {
                '█'
            } else if pixels == lower {
                '▄'
            } else {
                ' '
            };
            let color = level_color(value);
            let style = if is_peak {
                Style::new()
                    .fg(Color::Rgb(255, 90, 90))
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::new().fg(color)
            };
            for _ in 0..bar_width {
                spans.push(Span::styled(ch.to_string(), style));
            }
            for _ in 0..bar_gap {
                spans.push(Span::raw(" "));
            }
        }

        if r + 1 == height {
            let wave = ['~', '≈', '-', '≈', '~'];
            let start_col = highlight_col.saturating_sub(wave.len() / 2);
            let mut bottom = vec![' '; width];
            for (offset, ch) in wave.iter().enumerate() {
                let col = start_col + offset;
                if col < width {
                    bottom[col] = *ch;
                }
            }
            let bottom_spans = bottom
                .iter()
                .map(|ch| {
                    if *ch == ' ' {
                        Span::raw(" ")
                    } else {
                        Span::styled(
                            ch.to_string(),
                            Style::new().fg(Color::Cyan).add_modifier(Modifier::BOLD),
                        )
                    }
                })
                .collect::<Vec<_>>();
            lines.push(Line::from(bottom_spans));
        } else {
            lines.push(Line::from(spans));
        }
    }
    frame.render_widget(Paragraph::new(Text::from(lines)), inner);
}

fn render_status(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let (label, color) = match app.playback {
        PlaybackState::Playing => (" ▶ PLAYING ", Color::Green),
        PlaybackState::Paused => (" ⏸ PAUSED ", Color::Yellow),
        PlaybackState::Connecting => (" ⏳ CONNECTING… ", Color::Cyan),
        PlaybackState::Error => (" ✖ ERROR ", Color::Red),
        PlaybackState::Stopped => (" ■ STOPPED ", Color::Gray),
    };

    let mut spans = vec![Span::styled(
        label,
        Style::new().fg(color).add_modifier(Modifier::BOLD),
    )];
    spans.push(Span::raw(format!(" Volume: {:>3.0}% ", app.volume * 100.0)));

    if app.favorites_dirty {
        spans.push(Span::styled(
            " ● unsaved ",
            Style::new().fg(Color::Yellow).add_modifier(Modifier::BOLD),
        ));
    }

    if let Some(station) = &app.now_playing {
        spans.push(Span::styled(
            format!("→ {}", station.name),
            Style::new().fg(Color::Cyan),
        ));
    }

    if let Some(message) = &app.status {
        spans.push(Span::styled(
            format!(" [{message}]"),
            Style::new().fg(Color::Red).italic(),
        ));
    }

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded);
    frame.render_widget(Paragraph::new(Line::from(spans)).block(block), area);
}

fn render_help(frame: &mut Frame<'_>, area: Rect) {
    let text = Line::from(Span::styled(
        " m: menu · S: save · w: world · h: history · o: filters · PgUp/PgDn: page · q: quit",
        Style::new().dim(),
    ));
    frame.render_widget(Paragraph::new(text), area);
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use crate::radio::Station;
    use image::{Rgba, RgbaImage};
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    use super::render;
    use crate::app::App;
    use crate::audio::EngineHandle;

    fn test_app() -> App {
        let (tx, rx) = mpsc::channel();
        let mut app = App::new(tx, rx, EngineHandle::broken());
        app.dismiss_splash();
        app
    }

    fn render_once(app: &mut App) -> String {
        let mut terminal = Terminal::new(TestBackend::new(120, 40)).unwrap();
        terminal
            .draw(|frame| render(frame, app))
            .expect("render non deve fallire");
        terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(ratatui::buffer::Cell::symbol)
            .collect::<String>()
    }

    #[test]
    fn renders_without_breaking() {
        let output = render_once(&mut test_app());
        assert!(output.contains("myradio"));
    }

    #[test]
    fn renders_splash_banner() {
        let (tx, rx) = mpsc::channel();
        let mut app = App::new(tx, rx, EngineHandle::broken());
        let output = render_once(&mut app);
        assert!(output.contains(&format!("v{}", super::app_version())));
        assert!(output.contains("Press any key to continue"));
        assert!(output.contains('█'), "l'ASCII art deve essere disegnata");
    }

    #[test]
    fn splash_animates_over_time() {
        let render_at = |elapsed_ms: u64| {
            let (tx, rx) = mpsc::channel();
            let mut app = App::new(tx, rx, EngineHandle::broken());
            let now = std::time::Instant::now();
            app.splash_started = now
                .checked_sub(std::time::Duration::from_millis(elapsed_ms))
                .unwrap_or(now);
            render_once(&mut app)
        };
        let revealing = render_at(0);
        let complete = render_at(700);
        assert_eq!(revealing.contains('█'), complete.contains('█'));
        assert_ne!(revealing.len(), complete.len(), "il banner deve animarsi");
    }

    #[test]
    fn renders_menu_popup() {
        let mut app = test_app();
        app.menu_open = true;
        let output = render_once(&mut app);
        assert!(output.contains("Commands"));
        assert!(output.contains("add favorite"));
        assert!(output.contains("move selection"));
        assert!(output.contains("pause/resume"));
    }

    #[test]
    fn renders_playing_state() {
        let mut app = test_app();
        app.playback = crate::audio::PlaybackState::Playing;
        let output = render_once(&mut app);
        assert!(output.contains("PLAYING"));
    }

    #[test]
    fn renders_station_with_artwork() {
        let mut app = test_app();
        let station = Station {
            id: "s-art".to_string(),
            name: "Art Station".to_string(),
            url_resolved: "http://example/art.mp3".to_string(),
            url: "http://example/art.mp3".to_string(),
            favicon: "http://example/art.png".to_string(),
            homepage: String::new(),
            country: "IT".to_string(),
            countrycode: "IT".to_string(),
            geo_lat: None,
            geo_long: None,
            state: String::new(),
            language: String::new(),
            codec: "MP3".to_string(),
            bitrate: 96,
            tags: Vec::new(),
            votes: 1,
            hls: false,
        };
        app.stations = vec![station.clone()];
        app.selected = 0;

        let mut img = RgbaImage::new(4, 4);
        for px in img.pixels_mut() {
            *px = Rgba([0, 0, 255, 255]);
        }
        app.artworks.store(station.id, Some(img));

        let output = render_once(&mut app);
        assert!(output.contains("Art Station"));
    }
}

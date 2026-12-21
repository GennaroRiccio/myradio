//! Terminal spectrum displays, sharing a single set of measured bands.
use crate::spectrum::{BANDS, Spectrum};
use ratatui::{
    Frame,
    buffer::Buffer,
    layout::Rect,
    prelude::Stylize,
    style::Color,
    symbols::Marker,
    widgets::{
        Block, BorderType,
        canvas::{Canvas, Circle, Line},
    },
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    Neon,
    Mirror,
    Reactor,
    Aurora,
    Retro,
}

impl Mode {
    pub fn next(self) -> Self {
        match self {
            Self::Neon => Self::Mirror,
            Self::Mirror => Self::Reactor,
            Self::Reactor => Self::Aurora,
            Self::Aurora => Self::Retro,
            Self::Retro => Self::Neon,
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Neon => "Neon Spectrum",
            Self::Mirror => "Mirror Spectrum",
            Self::Reactor => "Reactor Core",
            Self::Aurora => "Aurora Waves",
            Self::Retro => "Retro LED Analyzer",
        }
    }
}

const CYAN: Color = Color::Rgb(45, 235, 255);
const PINK: Color = Color::Rgb(255, 60, 205);
const GOLD: Color = Color::Rgb(255, 195, 44);

pub(crate) fn draw(frame: &mut Frame<'_>, area: Rect, mode: Mode, s: &Spectrum) {
    let accent = match mode {
        Mode::Mirror | Mode::Aurora => PINK,
        Mode::Retro => GOLD,
        _ => CYAN,
    };
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(accent)
        .bg(Color::Rgb(6, 9, 24))
        .title(format!(" {} ", mode.title()))
        .title_bottom(" V: style · v: hide ");
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.is_empty() {
        return;
    }
    match mode {
        Mode::Reactor | Mode::Aurora => curves(frame, inner, mode, s),
        _ => bars(frame.buffer_mut(), inner, mode, s),
    }
}

fn gradient(t: f32) -> Color {
    let colors = [
        [55., 85., 255.],
        [0., 226., 255.],
        [44., 255., 147.],
        [255., 220., 48.],
        [255., 48., 93.],
    ];
    let p = t.clamp(0., 1.) * 4.;
    let i = (p as usize).min(3);
    let channel =
        |k: usize| (colors[i][k] + (colors[i + 1][k] - colors[i][k]) * (p - i as f32)) as u8;
    Color::Rgb(channel(0), channel(1), channel(2))
}

fn bars(buf: &mut Buffer, mut area: Rect, mode: Mode, s: &Spectrum) {
    let retro = mode == Mode::Retro;
    let mirror = mode == Mode::Mirror;
    if retro && area.width >= 46 && area.height >= 5 {
        for i in 0..=4 {
            let y = area.y + i * (area.height - 1 - u16::from(area.height >= 6)) / 4;
            buf.set_string(area.x, y, format!("{:>3}dB", -18 * i32::from(i)), GOLD);
        }
        area.x += 6;
        area.width -= 6;
    }
    if !mirror && area.height >= 6 && area.width >= 36 {
        area.height -= 1;
        for (i, label) in ["20", "63", "200", "630", "2k", "6k", "20k"]
            .iter()
            .enumerate()
        {
            buf.set_string(
                area.x + (usize::from(area.width - 3) * i / 6) as u16,
                area.bottom(),
                label,
                Color::Rgb(121, 147, 192),
            );
        }
    }
    let reflection = if mode == Mode::Neon {
        area.height / 5
    } else {
        0
    };
    let height = if mirror {
        (area.height - 1) / 2
    } else {
        area.height - reflection
    };
    let base = area.y + height;
    if mirror {
        let axis = Color::Rgb(100 + (155. * s.pulse) as u8, 160, 255);
        for x in area.left()..area.right() {
            buf[(x, base)].set_char('━').set_fg(axis);
        }
    }
    let count = (area.width / if retro { 5 } else { 3 }).clamp(1, BANDS as u16);
    for i in 0..count {
        // Pool all 64 bands, even when only a few columns fit.
        let edge = |n: u16| usize::from(n) * BANDS / usize::from(count);
        let max = |data: &[f32]| {
            data[edge(i)..edge(i + 1)]
                .iter()
                .copied()
                .fold(0., f32::max)
        };
        let level = max(&s.bars);
        let peak = (max(&s.peaks) * f32::from(height)).round() as u16;
        let col =
            |n: u16| area.x + (u32::from(n) * u32::from(area.width) / u32::from(count)) as u16;
        for x in col(i)..col(i + 1).saturating_sub(u16::from(area.width > 1)) {
            for j in 0..height {
                let t = f32::from(j) / f32::from(height.saturating_sub(1).max(1));
                let fill = level * f32::from(height) - f32::from(j);
                let cell = &mut buf[(x, base - 1 - j)];
                if fill > 0. {
                    if mirror {
                        cell.set_char('█')
                            .set_fg(Color::Rgb(34, 235 - (135. * t) as u8, 255));
                        buf[(x, base + 1 + j)].set_char('█').set_fg(Color::Rgb(
                            155 + (100. * t) as u8,
                            52,
                            240,
                        ));
                    } else if retro {
                        let led = if t > 0.85 {
                            Color::LightRed
                        } else if t > 0.6 {
                            GOLD
                        } else {
                            Color::LightGreen
                        };
                        cell.set_char('▬').set_fg(led);
                    } else {
                        let block = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█']
                            [(fill * 8.).ceil().clamp(1., 8.) as usize - 1];
                        cell.set_char(block).set_fg(gradient(t));
                    }
                } else if !mirror && peak == j + 1 {
                    cell.set_char('▔').set_fg(Color::White);
                } else if retro {
                    cell.set_char('▬').set_fg(Color::Rgb(32, 43, 48));
                }
            }
            for j in 0..reflection {
                let depth = (f32::from(j) + 0.25) / f32::from(reflection);
                if level > depth {
                    buf[(x, base + j)].set_char('░').set_fg(Color::Rgb(
                        34,
                        (130. * (1. - depth)) as u8,
                        (198. * (1. - depth)) as u8,
                    ));
                }
            }
        }
    }
}

fn curves(frame: &mut Frame<'_>, area: Rect, mode: Mode, s: &Spectrum) {
    // Two horizontal terminal cells are roughly as wide as one is tall.
    let aspect = f64::from(area.width) / (2. * f64::from(area.height));
    let width = aspect.max(1.);
    let height = (1. / aspect).max(1.);
    let time = f64::from(s.time);
    let canvas = Canvas::default()
        .marker(Marker::Braille)
        .x_bounds([-width, width])
        .y_bounds([-height, height])
        .paint(|ctx| {
            if mode == Mode::Reactor {
                let radius = 0.32 + 0.09 * f64::from(s.pulse);
                ctx.draw(&Circle {
                    x: 0.,
                    y: 0.,
                    radius,
                    color: CYAN,
                });
                ctx.layer();
                for (i, &level) in s.bars.iter().enumerate() {
                    let angle = std::f64::consts::TAU * i as f64 / BANDS as f64 + time * 0.19;
                    let (y, x) = angle.sin_cos();
                    let end = radius + 0.04 + 0.53 * f64::from(level);
                    ctx.draw(&Line::new(
                        x * radius,
                        y * radius,
                        x * end,
                        y * end,
                        gradient(level),
                    ));
                }
                if area.width >= 12 && area.height >= 10 {
                    ctx.print(-6. * width / f64::from(area.width), 0., "MYRADIO");
                }
            } else {
                for (k, (range, color)) in [(0..18, CYAN), (18..44, PINK), (44..64, GOLD)]
                    .into_iter()
                    .enumerate()
                {
                    let amp = f64::from(s.bars[range].iter().copied().fold(0., f32::max));
                    let wave = |u: f64| {
                        let phase = (u * (4. + 4. * k as f64) + time * (1.4 + k as f64)).sin();
                        (u * width, phase * amp * height * (1. - 0.65 * u * u))
                    };
                    let steps = 2 * usize::from(area.width);
                    let mut prev = wave(-1.);
                    for i in 1..=steps {
                        let pt = wave(2. * i as f64 / steps as f64 - 1.);
                        ctx.draw(&Line::new(prev.0, prev.1, pt.0, pt.1, color));
                        prev = pt;
                    }
                    ctx.layer();
                }
            }
        });
    frame.render_widget(canvas, area);
}

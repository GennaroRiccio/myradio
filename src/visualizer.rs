//! Audio visualizer: grid of cubes driven by frequency-band amplitudes.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Color;
use ratatui::widgets::{
    Block, BorderType, Borders,
    canvas::{Canvas, Rectangle},
};

/// Draw an 8×8 grid of cubes whose heights reflect `freq_data` amplitudes.
/// Each amplitude is in `[0.0, 1.0]`; values are wrapped if fewer than 64.
pub fn draw_cubes(frame: &mut Frame, area: Rect, time: f64, freq_data: &[f32]) {
    if freq_data.is_empty() {
        return;
    }

    let canvas = Canvas::default()
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .title(" 🧊 Visualizer — Cube Grid "),
        )
        .x_bounds([0.0, 100.0])
        .y_bounds([0.0, 50.0])
        .paint(move |ctx| {
            let grid_size: usize = 8;
            let cell_w = 100.0 / grid_size as f64;
            let cell_h = 50.0 / grid_size as f64;

            // Subtle time-based phase offset so idle bands still shimmer.
            let phase = (time * 0.5).sin() * 0.05;

            for row in 0..grid_size {
                for col in 0..grid_size {
                    let idx = (row * grid_size + col) % freq_data.len();
                    let amplitude = (freq_data[idx] + phase as f32).clamp(0.0, 1.0);

                    let x = col as f64 * cell_w;
                    let y = row as f64 * cell_h;
                    let height = (amplitude as f64 * cell_h * 0.9).max(0.5);

                    let color = if amplitude > 0.7 {
                        Color::Red
                    } else if amplitude > 0.4 {
                        Color::Yellow
                    } else {
                        Color::Blue
                    };

                    ctx.draw(&Rectangle {
                        x: x + cell_w * 0.05,
                        y: y + (cell_h - height),
                        width: cell_w * 0.85,
                        height,
                        color,
                    });
                }
            }
        });

    frame.render_widget(canvas, area);
}

/// Split `area` vertically: 3 lines for the signal meter, the rest for the
/// cube grid.  Returns `(meter_area, grid_area)`.
pub fn split_visualizer_area(area: Rect) -> (Rect, Rect) {
    let chunks = Layout::vertical([Constraint::Length(3), Constraint::Min(3)]).split(area);
    (chunks[0], chunks[1])
}

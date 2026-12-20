//! Audio visualizer: sleek vertical frequency bars (classic equalizer style).

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Color;
use ratatui::widgets::{
    Block, BorderType, Borders,
    canvas::{Canvas, Rectangle},
};

/// Draw a modern equalizer with vertical bars and peaks.
pub fn draw_cubes(frame: &mut Frame, area: Rect, time: f64, freq_data: &[f32]) {
    if freq_data.is_empty() {
        return;
    }

    let canvas = Canvas::default()
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .title(" 🎛️ Equalizer "),
        )
        .x_bounds([0.0, 100.0])
        .y_bounds([0.0, 50.0])
        .paint(move |ctx| {
            let num_bars = freq_data.len().min(32); // 32 sleek vertical bars
            let bar_width = 100.0 / num_bars as f64;

            for (i, &amplitude) in freq_data.iter().take(num_bars).enumerate() {
                // Subtle organic shimmer
                let phase = (time * 1.5 + i as f64 * 0.2).sin() * 0.08;
                let amp = (amplitude as f64 + phase).clamp(0.0, 1.0);

                let x = i as f64 * bar_width;
                let height = amp * 45.0; // Max height in canvas units

                // Color gradient based on height (Cyan -> Green -> Yellow -> Red)
                let color = if amp > 0.75 {
                    Color::Red
                } else if amp > 0.5 {
                    Color::Yellow
                } else if amp > 0.25 {
                    Color::Green
                } else {
                    Color::Cyan
                };

                // Draw sleek vertical bar with a slight gap
                ctx.draw(&Rectangle {
                    x: x + bar_width * 0.15,
                    y: 0.0,
                    width: bar_width * 0.7,
                    height: height.max(1.0),
                    color,
                });
            }
        });

    frame.render_widget(canvas, area);
}

/// Split `area` vertically: 3 lines for the signal meter, the rest for the equalizer.
pub fn split_visualizer_area(area: Rect) -> (Rect, Rect) {
    let chunks = Layout::vertical([Constraint::Length(3), Constraint::Min(3)]).split(area);
    (chunks[0], chunks[1])
}

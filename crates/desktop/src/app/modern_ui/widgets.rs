//! Shared presentation primitives for settings and feature windows.
use traffic_monitor_rs::localization::text as tr;
use windows_reactor::{
    Border, Grid, GridLength, HorizontalAlignment, StackPanel, TextBlock, TextWrapping, ThemeBrush,
    ToggleSwitch, VerticalAlignment, View,
};

pub(super) fn caption(value: &str) -> TextBlock {
    TextBlock::new()
        .text(value)
        .font_size(13.0)
        .opacity(0.65)
        .text_wrapping(TextWrapping::Wrap)
}

pub(super) fn card(content: impl Into<View>) -> Border {
    Border::new()
        .background(ThemeBrush::CardBackground)
        .border_brush(ThemeBrush::CardStroke)
        .border_thickness(1.0)
        .corner_radius(8.0)
        .padding(20.0)
        .content(content)
}

pub(super) fn compact_toggle() -> ToggleSwitch {
    ToggleSwitch::new()
        .min_width(0.0)
        .horizontal_alignment(HorizontalAlignment::Right)
}

pub(super) fn row(title: &'static str, description: &'static str, control: View) -> View {
    let mut labels: Vec<View> = vec![
        TextBlock::new()
            .text(tr(title))
            .text_wrapping(TextWrapping::Wrap)
            .into(),
    ];
    if !description.is_empty() {
        labels.push(caption(tr(description)).into());
    }
    Grid::new()
        .columns([GridLength::STAR, GridLength::Auto])
        .column_spacing(20.0)
        .children((
            StackPanel::new()
                .spacing(4.0)
                .vertical_alignment(VerticalAlignment::Center)
                .children(labels),
            Grid::new()
                .grid_column(1)
                .horizontal_alignment(HorizontalAlignment::Right)
                .vertical_alignment(VerticalAlignment::Center)
                .children([control]),
        ))
        .into()
}

//! Shared vertical budget for minimum sizing and native control placement.
#[derive(Clone, Copy)]
pub(super) struct VerticalMetrics {
    pub margin: i32,
    pub status_height: i32,
    pub buttons_top: i32,
    pub actions_top: i32,
    pub table_top: i32,
    pub information_height: i32,
    gap: i32,
    minimum_list_height: i32,
}

pub(super) struct PaneGeometry {
    pub process_height: i32,
    pub information_top: i32,
    pub connections_top: i32,
    pub connections_height: i32,
}

impl VerticalMetrics {
    pub fn new(dpi: i32, status_height: i32) -> Self {
        let scale = |value| value * dpi / 96;
        let growth = status_height - scale(52);
        Self {
            margin: scale(12),
            status_height,
            buttons_top: scale(68) + growth,
            actions_top: scale(100) + growth,
            table_top: scale(156) + growth,
            information_height: scale(64),
            gap: scale(4),
            minimum_list_height: scale(60),
        }
    }

    pub fn minimum_connection_height(self) -> i32 {
        self.table_top
            + self.margin
            + self.information_height
            + 2 * self.gap
            + 2 * self.minimum_list_height
    }

    pub fn panes(self, client_height: i32, connections: bool) -> PaneGeometry {
        let available = (client_height - self.table_top - self.margin).max(1);
        let process_height = if connections {
            ((available - self.information_height - 2 * self.gap) / 2).max(1)
        } else {
            available
        };
        let information_top = self.table_top + process_height + self.gap;
        let connections_top = information_top + self.information_height + self.gap;
        PaneGeometry {
            process_height,
            information_top,
            connections_top,
            connections_height: (client_height - self.margin - connections_top).max(1),
        }
    }
}

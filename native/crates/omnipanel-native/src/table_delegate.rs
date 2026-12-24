use gpui_kit::component::table::{Column, TableDelegate, TableState};
use gpui_kit::*;
use omnipanel_app_core::QueryResult;

use crate::theme;

pub struct QueryDelegate {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

impl QueryDelegate {
    pub fn new(result: QueryResult) -> Self {
        Self {
            columns: result.columns,
            rows: result.rows,
        }
    }

    pub fn empty() -> Self {
        Self {
            columns: Vec::new(),
            rows: Vec::new(),
        }
    }

    fn cell(&self, row_ix: usize, col_ix: usize) -> String {
        self.rows
            .get(row_ix)
            .and_then(|row| row.get(col_ix))
            .cloned()
            .unwrap_or_default()
    }
}

impl TableDelegate for QueryDelegate {
    fn columns_count(&self, _cx: &App) -> usize {
        self.columns.len().max(1)
    }

    fn rows_count(&self, _cx: &App) -> usize {
        self.rows.len()
    }

    fn column(&self, col_ix: usize, _cx: &App) -> Column {
        let name = self
            .columns
            .get(col_ix)
            .cloned()
            .unwrap_or_else(|| " ".into());
        let width = if col_ix == 0 { px(88.) } else { px(140.) };
        Column::new(name.clone(), name).width(width)
    }

    fn render_td(
        &mut self,
        row_ix: usize,
        col_ix: usize,
        _window: &mut Window,
        _cx: &mut Context<'_, TableState<Self>>,
    ) -> impl IntoElement {
        let text = self.cell(row_ix, col_ix);
        div()
            .px_2()
            .text_color(theme::fg())
            .text_size(px(theme::FONT_SIZE_SM))
            .child(text)
    }

    fn cell_label(&self, row_ix: usize, col_ix: usize, _cx: &App) -> Option<SharedString> {
        Some(self.cell(row_ix, col_ix).into())
    }
}

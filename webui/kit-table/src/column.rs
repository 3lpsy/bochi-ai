use dioxus::prelude::*;
use std::cmp::Ordering;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Align {
    #[default]
    Start,
    End,
}

/// One table column over a display row `T`. Build rows with everything a cell needs, such as a team name.
pub struct Column<T: 'static> {
    pub key: &'static str,
    pub label: &'static str,
    pub align: Align,
    pub cell: fn(&T) -> Element,
    /// Present when the column sorts; compares two rows in ascending order. Only for tables that
    /// hold every row: a server-paged table would sort just its visible page.
    pub order: Option<fn(&T, &T) -> Ordering>,
    /// A low-priority column, hidden on phones so the name and status stay readable.
    pub low: bool,
}

impl<T: 'static> Column<T> {
    pub const fn new(key: &'static str, label: &'static str, cell: fn(&T) -> Element) -> Self {
        Self {
            key,
            label,
            align: Align::Start,
            cell,
            order: None,
            low: false,
        }
    }
    pub const fn sorted(mut self, order: fn(&T, &T) -> Ordering) -> Self {
        self.order = Some(order);
        self
    }
    pub const fn end(mut self) -> Self {
        self.align = Align::End;
        self
    }
    pub const fn low(mut self) -> Self {
        self.low = true;
        self
    }
    /// The class of the column's header and cells.
    pub const fn class(&self) -> &'static str {
        match (self.align, self.low) {
            (Align::End, true) => "end low",
            (Align::End, false) => "end",
            (Align::Start, true) => "low",
            (Align::Start, false) => "",
        }
    }
}

impl<T: 'static> Clone for Column<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T: 'static> Copy for Column<T> {}

// Columns are static per page; the key identifies one, and comparing fn pointers is unreliable.
impl<T: 'static> PartialEq for Column<T> {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key && self.label == other.label
    }
}

/// A display row of a `DataTable`. `key` must be unique within the table, usually the record ID.
pub trait TableRow: Clone + PartialEq + 'static {
    fn key(&self) -> String;
}

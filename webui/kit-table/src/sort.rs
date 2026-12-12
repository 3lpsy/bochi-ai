#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Ascending,
    Descending,
}

/// The column a table is sorted by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sort {
    pub key: &'static str,
    pub direction: Direction,
}

impl Sort {
    /// Clicking the sorted column flips it; another column starts ascending.
    pub fn toggled(current: Option<Sort>, key: &'static str) -> Sort {
        match current {
            Some(sort) if sort.key == key && sort.direction == Direction::Ascending => Sort {
                key,
                direction: Direction::Descending,
            },
            _ => Sort {
                key,
                direction: Direction::Ascending,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Direction, Sort};

    #[test]
    fn same_column_flips_and_another_restarts() {
        let first = Sort::toggled(None, "alias");
        assert_eq!(first.direction, Direction::Ascending);
        assert_eq!(
            Sort::toggled(Some(first), "alias").direction,
            Direction::Descending
        );
        assert_eq!(
            Sort::toggled(Some(Sort::toggled(Some(first), "alias")), "team"),
            Sort {
                key: "team",
                direction: Direction::Ascending
            }
        );
    }
}

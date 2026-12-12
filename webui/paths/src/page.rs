use std::fmt;

/// Which page of a resource a route shows. `New` is the reserved `/new` segment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Page {
    List,
    New,
    Detail(String),
    Edit(String),
}

impl Page {
    pub fn id(&self) -> Option<&str> {
        match self {
            Self::Detail(id) | Self::Edit(id) => Some(id),
            Self::List | Self::New => None,
        }
    }
}

impl fmt::Display for Page {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::List => f.write_str("list"),
            Self::New => f.write_str("new"),
            Self::Detail(id) => write!(f, "detail:{id}"),
            Self::Edit(id) => write!(f, "edit:{id}"),
        }
    }
}

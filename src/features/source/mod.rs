#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RegionKind {
    Literal,
    Comment,
}

mod index;
mod recovery;

pub(crate) use index::*;
pub(crate) use recovery::*;

#[cfg(test)]
mod shared_source_tests;

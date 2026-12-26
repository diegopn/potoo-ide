pub(crate) mod audio;
pub(crate) mod examples;

pub(super) const GRAPHICS_METHODS: &[&str] = &[
    "setColor",
    "getColor",
    "drawLine",
    "drawRect",
    "fillRect",
    "drawOval",
    "fillOval",
    "drawString",
    "drawImage",
];

#[cfg(test)]
mod runtime_tests;

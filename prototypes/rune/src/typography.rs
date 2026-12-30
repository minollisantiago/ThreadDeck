//! Shared by the main window, auxiliary windows and headless layout checks.
pub const FONTS: &[&[u8]] = &[
    include_bytes!("../../../public/fonts/Inter-Variable.woff2"),
    include_bytes!("../../../public/fonts/JetBrainsMono-Regular.woff2"),
];
pub const FAMILIES: (&str, &str) = ("Inter", "JetBrains Mono");

use clap::builder::{
    StyledStr,
    styling::{AnsiColor, Effects, Style, Styles},
};

pub(super) fn styles() -> Styles {
    Styles::styled()
        .header(Effects::BOLD.into())
        .usage(Effects::BOLD.into())
        .literal(AnsiColor::Cyan.on_default())
}

pub(super) fn about() -> StyledStr {
    let title = AnsiColor::Magenta.on_default().bold();
    let dimmed = Style::new().dimmed();
    let version = env!("CARGO_PKG_VERSION");

    StyledStr::from(format!(
        "{title}Phex{title:#} is a Phaser 3 asset packer and unpacker. {dimmed}({version}){dimmed:#}"
    ))
}

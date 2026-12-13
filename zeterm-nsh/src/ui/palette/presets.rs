/// Fixed terminal scheme data, independent of the desktop appearance.
pub(super) struct Preset {
    pub name: &'static str,
    pub foreground: u32,
    pub background: u32,
    pub ansi: [u32; 16],
}

pub(super) static BUILTINS: [Preset; 4] = [
    Preset {
        name: "Dracula",
        foreground: 0xf8f8f2,
        background: 0x282a36,
        ansi: [
            0x21222c, 0xff5555, 0x50fa7b, 0xf1fa8c, 0xbd93f9, 0xff79c6, 0x8be9fd, 0xf8f8f2,
            0x6272a4, 0xff6e6e, 0x69ff94, 0xffffa5, 0xd6acff, 0xff92df, 0xa4ffff, 0xffffff,
        ],
    },
    Preset {
        name: "Nord",
        foreground: 0xd8dee9,
        background: 0x2e3440,
        ansi: [
            0x3b4252, 0xbf616a, 0xa3be8c, 0xebcb8b, 0x81a1c1, 0xb48ead, 0x88c0d0, 0xe5e9f0,
            0x4c566a, 0xbf616a, 0xa3be8c, 0xebcb8b, 0x81a1c1, 0xb48ead, 0x8fbcbb, 0xeceff4,
        ],
    },
    Preset {
        name: "Solarized Light",
        foreground: 0x657b83,
        background: 0xfdf6e3,
        ansi: [
            0x073642, 0xdc322f, 0x859900, 0xb58900, 0x268bd2, 0xd33682, 0x2aa198, 0xeee8d5,
            0x002b36, 0xcb4b16, 0x586e75, 0x657b83, 0x839496, 0x6c71c4, 0x93a1a1, 0xfdf6e3,
        ],
    },
    Preset {
        name: "Tokyo Night",
        foreground: 0xc0caf5,
        background: 0x1a1b26,
        ansi: [
            0x15161e, 0xf7768e, 0x9ece6a, 0xe0af68, 0x7aa2f7, 0xbb9af7, 0x7dcfff, 0xa9b1d6,
            0x414868, 0xff899d, 0x9fe044, 0xfaba4a, 0x8db0ff, 0xc7a9ff, 0xa4daff, 0xc0caf5,
        ],
    },
];

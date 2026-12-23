#![allow(dead_code,unused)]
mod layout;mod sprites;mod font;
type Rgb = [u8; 3];
/// A box on a canvas: x, y, width, height.
type Box = (i64, i64, i64, i64);

const WINDOW: Rgb=[0x0a,0x15,0x18];const PANEL: Rgb=[0x47,0x4f,0x60];const SURFACE: Rgb=[0x52,0x5b,0x6d];
const SURFACE_HOVER: Rgb=[0x24,0x43,0x4a];const SURFACE_ACTIVE: Rgb=[0x2a,0x2f,0x3a];const OUTLINE: Rgb=[0x1b,0x1f,0x28];
const EDGE: Rgb=[0x98,0xa2,0xb6];const TEXT: Rgb=[0xf4,0xf7,0xfb];const SECONDARY: Rgb=[0xd3,0xda,0xe5];const DIM: Rgb=[0xb4,0xbd,0xcc];
const ACCENT: Rgb=[0xff,0x6b,0x2c];const ACCENT_DARK: Rgb=[0x8a,0x3c,0x18];const ON_ACCENT: Rgb=[0x1a,0x0a,0x02];
const LCD: Rgb=[0x8f,0xf0,0xe0];const LCD_MID: Rgb=[0x5a,0xa8,0x9f];const LCD_OFF: Rgb=[0x1f,0x47,0x48];
const KEY: Rgb=[0xb3,0xbb,0xca];const KEY_HI: Rgb=[0xf3,0xf6,0xfb];const KEY_LO: Rgb=[0x5a,0x63,0x76];const INK: Rgb=[0x16,0x1a,0x22];

/// The 5x6 bitmap font, drawn four pixels wide with a blank column after
/// (M, V, and W take the fifth). Rows are separated by `/`; `#` is a pixel.
const FONT: &[(char, &str)] = &[
    ('A', ".##./#..#/####/#..#/#..#"),
    ('B', "###./#..#/###./#..#/###."),
    ('C', ".###/#.../#.../#.../.###"),
    ('D', "###./#..#/#..#/#..#/###."),
    ('E', "####/#.../###./#.../####"),
    ('F', "####/#.../###./#.../#..."),
    ('G', ".###/#.../#.##/#..#/.###"),
    ('H', "#..#/#..#/####/#..#/#..#"),
    ('I', "###/.#./.#./.#./###"),
    ('J', "..##/...#/...#/#..#/.##."),
    ('K', "#..#/#.#./##../#.#./#..#"),
    ('L', "#.../#.../#.../#.../####"),
    ('M', "#...#/##.##/#.#.#/#...#/#...#"),
    ('N', "#..#/##.#/#.##/#..#/#..#"),
    ('O', ".##./#..#/#..#/#..#/.##."),
    ('P', "###./#..#/###./#.../#..."),
    ('Q', ".##./#..#/#..#/#.#./.#.#"),
    ('R', "###./#..#/###./#.#./#..#"),
    ('S', ".###/#.../.##./...#/###."),
    ('T', "###/.#./.#./.#./.#."),
    ('U', "#..#/#..#/#..#/#..#/.##."),
    ('V', "#...#/#...#/.#.#./.#.#./..#.."),
    ('W', "#...#/#...#/#.#.#/##.##/#...#"),
    ('X', "#..#/#..#/.##./#..#/#..#"),
    ('Y', "#..#/#..#/.##./.#../.#.."),
    ('Z', "####/...#/.##./#.../####"),
    ('"', ".#.#/.#.#"),
    ('@', ".###/#..#/#.##/#.../.###"),
    ('0', ".##./#..#/#..#/#..#/.##."),
    ('1', ".#../##../.#../.#../###."),
    ('2', "###./...#/.##./#.../####"),
    ('3', "###./...#/.##./...#/###."),
    ('4', "#..#/#..#/####/...#/...#"),
    ('5', "####/#.../###./...#/###."),
    ('6', ".##./#.../###./#..#/.##."),
    ('7', "####/...#/..#./.#../.#.."),
    ('8', ".##./#..#/.##./#..#/.##."),
    ('9', ".##./#..#/.###/...#/.##."),
    ('\u{2026}', "..../..../..../..../#.#.#"),
    ('.', "..../..../..../..../.#.."),
    (':', "..../.#../..../.#../...."),
    ('(', ".#./#../#../#../.#."),
    (')', "#../.#./.#./.#./#.."),
    ('-', "..../..../.###/..../...."),
    ('\'', ".#../.#../..../..../...."),
    ('!', ".#../.#../.#../..../.#.."),
    ('_', "..../..../..../..../..../####"),
    ('+', "..../.#../###./.#../...."),
    ('\\', "#.../.#../.#../..#./...#"),
    ('/', "...#/..#./.#../.#../#..."),
    ('[', "##./#../#../#../##."),
    (']', "##./.#./.#./.#./##."),
    ('^', ".#../#.#./..../..../...."),
    ('&', ".#../#.#./.#../#.#./.##."),
    ('%', "#..#/...#/..#./.#../#..#"),
    (',', "..../..../..../..../.#../#..."),
    ('=', "..../####/..../####/...."),
    ('$', ".###/##../.##./..##/###."),
    ('#', ".#.#/####/.#.#/####/.#.#"),
    ('\u{c5}', ".##./.##./#..#/####/#..#"),
    ('\u{d6}', "#..#/.##./#..#/#..#/.##."),
    ('\u{c4}', "#..#/.##./#..#/####/#..#"),
    ('?', "###./...#/.##./..../.#.."),
    ('*', "..../#.#./.#../#.#./...."),
];

fn art(character: char) -> &'static str {
    if character == ' ' {
        return "";
    }
    let character = character.to_ascii_uppercase();
    FONT.iter()
        .find(|(c, _)| *c == character)
        .or_else(|| FONT.iter().find(|(c, _)| *c == '?'))
        .map(|(_, rows)| *rows)
        .unwrap_or("")
}

const PREVIOUS: &str = "#....#/#...##/#..###/#.####/#..###/#...##/#....#";
const PLAY: &str = "##..../###.../####../#####./####../###.../##....";
const PAUSE: &str = "##.##/##.##/##.##/##.##/##.##/##.##/##.##";
const STOP: &str = "######/######/######/######/######/######";
const NEXT: &str = "#....#/##...#/###..#/####.#/###..#/##...#/#....#";
const EJECT: &str = "...#.../..###../.#####./#######/......./#######/#######";
const CLOSE: &str = "#...#/.#.#./..#../.#.#./#...#";
const MINIMIZE: &str = "...../...../...../...../#####";
const SHADE: &str = "#####/...../...../...../.....";
const UNSHADE: &str = "...../...../#####/...../.....";

struct Canvas {
    width: u32,
    height: u32,
    pixels: Vec<Rgb>,
}

impl Canvas {
    fn new(width: u32, height: u32, fill: Rgb) -> Self {
        Self {
            width,
            height,
            pixels: vec![fill; (width * height) as usize],
        }
    }

    fn set(&mut self, x: i64, y: i64, color: Rgb) {
        if x < 0 || y < 0 || x >= i64::from(self.width) || y >= i64::from(self.height) {
            return;
        }
        self.pixels[(y as u32 * self.width + x as u32) as usize] = color;
    }

    fn rect(&mut self, x: i64, y: i64, width: i64, height: i64, color: Rgb) {
        for py in y..y + height {
            for px in x..x + width {
                self.set(px, py, color);
            }
        }
    }

    /// A one pixel outline just inside the box.
    fn frame(&mut self, (x, y, width, height): Box, color: Rgb) {
        self.rect(x, y, width, 1, color);
        self.rect(x, y + height - 1, width, 1, color);
        self.rect(x, y, 1, height, color);
        self.rect(x + width - 1, y, 1, height, color);
    }

    /// A filled box lit from the top left.
    fn bevel(&mut self, (x, y, width, height): Box, fill: Rgb, light: Rgb, dark: Rgb) {
        self.rect(x, y, width, height, fill);
        self.rect(x, y, width, 1, light);
        self.rect(x, y, 1, height, light);
        self.rect(x, y + height - 1, width, 1, dark);
        self.rect(x + width - 1, y, 1, height, dark);
    }

    /// Pixel art from rows of `#` and `.`, its top left at (x, y).
    fn glyph(&mut self, x: i64, y: i64, rows: &str, color: Rgb) {
        for (dy, row) in rows.split('/').enumerate() {
            for (dx, cell) in row.chars().enumerate() {
                if cell == '#' {
                    self.set(x + dx as i64, y + dy as i64, color);
                }
            }
        }
    }

    /// Pixel art centred in a box, nudged down and right by `shift`.
    fn glyph_centred(&mut self, (x, y, width, height): Box, rows: &str, color: Rgb, shift: i64) {
        let glyph_width = rows
            .split('/')
            .map(|row| row.len() as i64)
            .max()
            .unwrap_or(0);
        let glyph_height = rows.split('/').count() as i64;
        self.glyph(
            x + (width - glyph_width) / 2 + shift,
            y + (height - glyph_height) / 2 + shift,
            rows,
            color,
        );
    }

    /// A line of the bitmap font, five pixels per character.
    fn text(&mut self, x: i64, y: i64, text: &str, color: Rgb) {
        for (index, character) in text.chars().enumerate() {
            self.glyph(x + 5 * index as i64, y, art(character), color);
        }
    }

    fn text_centred(&mut self, (x, y, width, height): Box, text: &str, color: Rgb) {
        let text_width = 5 * text.chars().count() as i64 - 1;
        self.text(
            x + (width - text_width) / 2,
            y + (height - 5) / 2,
            text,
            color,
        );
    }

    /// NullWave's mark: a speaker cone.
    fn logo(&mut self,cx:i64,cy:i64,r:i64,disc:Rgb,_g:Rgb){
        for y in -r..=r{for x in -r..=r{let d=x*x+y*y;if d>r*r+r/2{continue;}
            let q=(r-1)*(r-1)+(r-1)/2;let k=(r/2)*(r/2)+r/4;
            self.set(cx+x,cy+y,if d>q{OUTLINE}else if d>k{if x+y<0{KEY}else{KEY_LO}}else{disc});}}
    }

    /// The window's metal: a vertical gradient with a lit top left edge.
    fn metal(&mut self,(x,y,w,h):Box){
        let (a,b)=([0x64u8,0x6d,0x80],[0x3a,0x40,0x4e]);
        for r in 0..h{let m=|k:usize|(i64::from(a[k])+(i64::from(b[k])-i64::from(a[k]))*r/(h-1).max(1)) as u8;self.rect(x,y+r,w,1,[m(0),m(1),m(2)]);}
        self.rect(x,y,w,1,EDGE);self.rect(x,y,1,h,EDGE);self.rect(x,y+h-1,w,1,OUTLINE);self.rect(x+w-1,y,1,h,OUTLINE);
    }
    fn key(&mut self,(x,y,w,h):Box,fill:Rgb,hi:Rgb,lo:Rgb){
        self.rect(x,y,w,h,OUTLINE);self.bevel((x+1,y+1,w-2,h-2),fill,hi,lo);
    }
    fn bmp(&self)->Vec<u8>{
        let stride=(self.width as usize*3+3)/4*4;let size=stride*self.height as usize;let mut o=Vec::new();
        o.extend(b"BM");o.extend((54+size as u32).to_le_bytes());o.extend([0;4]);o.extend(54u32.to_le_bytes());o.extend(40u32.to_le_bytes());
        o.extend(self.width.to_le_bytes());o.extend(self.height.to_le_bytes());o.extend(1u16.to_le_bytes());o.extend(24u16.to_le_bytes());
        o.extend(0u32.to_le_bytes());o.extend((size as u32).to_le_bytes());o.extend([0;16]);
        for y in (0..self.height).rev(){let n=o.len();for x in 0..self.width{let p=self.pixels[(y*self.width+x) as usize];o.extend([p[2],p[1],p[0]]);}o.resize(n+stride,0);}
        o
    }
}

/// The pair of lines Winamp ran either side of a window's title.
fn title_lines(c: &mut Canvas, x0: i64, x1: i64, y: i64) {
    if x1 > x0 { for k in [-1i64,1,3] { c.rect(x0,y+k,x1-x0,1,EDGE); c.rect(x0,y+k+1,x1-x0,1,OUTLINE); } }
}

/// A raised button with pixel art on it.
fn button(canvas: &mut Canvas, area: Box, pressed: bool, rows: &str) {
    let play = rows==PLAY;
    let (f,h,l)=match (play,pressed){(true,false)=>(ACCENT,[0xff,0xb4,0x86],[0xb8,0x42,0x10]),(true,true)=>([0xd9,0x50,0x18],[0x8a,0x3c,0x18],[0xff,0x9a,0x5c]),(_,false)=>(KEY,KEY_HI,KEY_LO),_=>([0x8d,0x96,0xa8],KEY_LO,KEY)};
    canvas.key(area,f,h,l);canvas.glyph_centred(area,rows,INK,i64::from(pressed));
}

/// A raised button with a word on it, lit when on.
fn label_button(canvas: &mut Canvas, area: Box, pressed: bool, on: bool, label: &str) {
    let (x,y,w,h)=area;let p=i64::from(pressed);
    let (f,a,b)=if on{(ACCENT,[0xff,0xb4,0x86],[0xb8,0x42,0x10])}else{(KEY,KEY_HI,KEY_LO)};
    let (a,b)=if pressed{(b,a)}else{(a,b)};
    canvas.key(area,f,a,b);canvas.text_centred((x+p,y+p,w,h),label,INK);
}

/// A sunken display area.
fn display(canvas: &mut Canvas, area: Box) {
    let (x,y,w,h)=area;canvas.bevel(area,WINDOW,[4,8,10],[0x7d,0x87,0x9a]);let _=(x,y,w,h);
}

/// A slider's grip: a raised block with two grooves.
fn thumb(canvas: &mut Canvas, area: Box, pressed: bool) {
    let (x,y,w,h)=area;let (f,a,b)=if pressed{(ACCENT,[0xff,0xb4,0x86],[0xb8,0x42,0x10])}else{(KEY,KEY_HI,KEY_LO)};
    canvas.key(area,f,a,b);
    if w>h||w>9{canvas.rect(x+w/2-2,y+3,1,h-6,INK);canvas.rect(x+w/2+1,y+3,1,h-6,INK);}else{canvas.rect(x+3,y+h/2-1,w-6,1,INK);canvas.rect(x+3,y+h/2+1,w-6,1,INK);}
}

fn main_sheet() -> Canvas {
    let mut c = Canvas::new(layout::WINDOW_WIDTH, layout::WINDOW_HEIGHT, PANEL);
    c.metal((0, 0, 275, 116));
    // The display: time and visualiser on the left, the song and its
    // format on the right, with the sliders tucked under the right half.
    display(&mut c, (9, 21, 95, 46));
    display(&mut c, (106, 21, 165, 35));
    c.text(128, 43, "KBPS", LCD);
    c.text(168, 43, "KHZ", LCD);
    // The colon of the time display is part of the background.
    c.rect(72, 29, 2, 2, LCD);
    c.rect(72, 34, 2, 2, LCD);
    let about = layout::ABOUT;
    c.logo(
        i64::from(about.x + about.width / 2),
        i64::from(about.y + about.height / 2),
        6,
        ACCENT,
        ON_ACCENT,
    );
    c
}

fn title_bar(c: &mut Canvas, x: i64, y: i64, active: bool, shade: bool) {
    c.metal((x, y, 275, 14));
    let color = if active { TEXT } else { DIM };
    if shade {
        c.text(x + 20, y + 4, "NULLWAVE", color);
        // Shade mode's tiny transport lives in the bar itself.
        let glyphs: [(i64, i64, &str); 6] = [
            (169, 7, "#..#/#.##/####/#.##/#..#"),
            (176, 10, "#..../##.../###../##.../#...."),
            (186, 9, "#.#/#.#/#.#/#.#/#.#"),
            (195, 9, "###/###/###/###/###"),
            (204, 10, "#..#/##.#/####/##.#/#..#"),
            (215, 10, ".#./###/.../###/###"),
        ];
        for (gx, width, rows) in glyphs {
            c.glyph_centred((x + gx, y + 2, width, 10), rows, SECONDARY, 0);
        }
        // The time sits in a sunken box, as it does on the display.
        display(c, (x + 124, y + 2, 36, 10));
        display(c, (x + 226, y + 4, 17, 7));
    } else {
        c.text_centred((x, y + 1, 275, 12), "NULLWAVE", color);
        let width = 5 * 8 - 1;
        let start = x + (275 - width) / 2;
        title_lines(c, x + 18, start - 8, y + 5);
        title_lines(c, start + width + 8, x + 241, y + 5);
    }
}

fn titlebar_sheet() -> Canvas {
    let mut c = Canvas::new(344, 87, PANEL);
    title_bar(&mut c, 27, 0, true, false);
    title_bar(&mut c, 27, 15, false, false);
    title_bar(&mut c, 27, 29, true, true);
    title_bar(&mut c, 27, 42, false, true);
    // The bars Winamp swapped in for its easter egg: the same here.
    title_bar(&mut c, 27, 57, true, false);
    title_bar(&mut c, 27, 72, false, false);

    for (x, y, pressed) in [(0, 0, false), (0, 9, true)] {
        c.rect(x, y, 9, 9, SURFACE);
        let disc = if pressed { ACCENT_DARK } else { ACCENT };
        c.logo(x + 4, y + 4, 4, disc, ON_ACCENT);
    }
    let small: [(i64, i64, &str); 8] = [
        (9, 0, MINIMIZE),
        (9, 9, MINIMIZE),
        (0, 18, SHADE),
        (9, 18, SHADE),
        (18, 0, CLOSE),
        (18, 9, CLOSE),
        (0, 27, UNSHADE),
        (9, 27, UNSHADE),
    ];
    for (index, (x, y, rows)) in small.into_iter().enumerate() {
        let pressed = index % 2 == 1;
        let (fill, color) = if pressed {
            (SURFACE_ACTIVE, ACCENT)
        } else {
            (SURFACE, SECONDARY)
        };
        c.rect(x, y, 9, 9, fill);
        c.glyph_centred((x, y, 9, 9), rows, color, 0);
    }

    // Shade mode's seek bar and its thumb, at rest, left, and right.
    display(&mut c, (0, 36, 17, 7));
    c.rect(17, 36, 3, 7, SECONDARY);
    c.rect(20, 36, 3, 7, ACCENT);
    c.rect(23, 36, 3, 7, SECONDARY);

    // The clutter bar: O A I D V down the left of the display.
    let letters: [(char, i64); 5] = [('O', 3), ('A', 11), ('I', 18), ('D', 25), ('V', 33)];
    for (x, color) in [(304, [0x5f,0xa7,0x9c]), (312, LCD_OFF)] {
        c.rect(x, 0, 8, 43, WINDOW);
        for (letter, y) in letters {
            c.glyph_centred((x, y, 8, 7), art(letter), color, 0);
        }
    }
    let selected: [(i64, i64, i64); 5] = [
        (304, 47, 8),
        (312, 55, 7),
        (320, 62, 7),
        (328, 69, 8),
        (336, 77, 7),
    ];
    for ((letter, _), (x, y, height)) in letters.into_iter().zip(selected) {
        c.rect(x, y, 8, height, WINDOW);
        c.glyph_centred((x, y, 8, height), art(letter), ACCENT, 0);
    }
    c
}

fn cbuttons_sheet() -> Canvas {
    let mut c = Canvas::new(136, 36, PANEL);
    let buttons: [(i64, i64, i64, &str); 6] = [
        (0, 23, 18, PREVIOUS),
        (23, 23, 18, PLAY),
        (46, 23, 18, PAUSE),
        (69, 23, 18, STOP),
        (92, 22, 18, NEXT),
        (114, 22, 16, EJECT),
    ];
    for (x, width, height, rows) in buttons {
        button(&mut c, (x, 0, width, height), false, rows);
        button(&mut c, (x, height, width, height), true, rows);
    }
    c
}

fn shufrep_sheet() -> Canvas {
    let mut c = Canvas::new(92, 85, PANEL);
    let states = [(false, false), (true, false), (false, true), (true, true)];
    for (row, (pressed, on)) in states.into_iter().enumerate() {
        let y = 15 * row as i64;
        label_button(&mut c, (0, y, 28, 15), pressed, on, "REP");
        label_button(&mut c, (28, y, 47, 15), pressed, on, "SHUFFLE");
    }
    for (x, pressed) in [(0, false), (46, true)] {
        for (y, on) in [(61, false), (73, true)] {
            label_button(&mut c, (x, y, 23, 12), pressed, on, "EQ");
            label_button(&mut c, (x + 23, y, 23, 12), pressed, on, "PL");
        }
    }
    c
}

fn posbar_sheet() -> Canvas {
    let mut c = Canvas::new(307, 10, PANEL);
    display(&mut c, (0, 0, 248, 10));
    c.rect(2, 4, 244, 2, SURFACE_HOVER);
    thumb(&mut c, (248, 0, 29, 10), false);
    thumb(&mut c, (278, 0, 29, 10), true);
    c
}

fn slider_track(c: &mut Canvas, x: i64, y: i64, width: i64) {
    display(c, (x, y, width, 13));
    c.rect(x + 2, y + 5, width - 4, 3, SURFACE_HOVER);
}

fn volume_sheet() -> Canvas {
    let mut c = Canvas::new(68, 433, PANEL);
    for frame in 0..i64::from(sprites::SLIDER_FRAMES) {
        let y = 15 * frame;
        slider_track(&mut c, 0, y, 68);
        c.rect(2, y + 5, 64 * frame / 27, 3, ACCENT);
    }
    thumb(&mut c, (15, 422, 14, 11), false);
    thumb(&mut c, (0, 422, 14, 11), true);
    c
}

fn balance_sheet() -> Canvas {
    let mut c = Canvas::new(47, 433, PANEL);
    for frame in 0..i64::from(sprites::SLIDER_FRAMES) {
        let y = 15 * frame;
        slider_track(&mut c, 9, y, 38);
        let centre = 9 + 19;
        let half = 16 * frame / 27;
        c.rect(centre - half, y + 5, 2 * half + 1, 3, ACCENT);
        if frame == 0 {
            c.rect(centre, y + 4, 1, 5, DIM);
        }
    }
    thumb(&mut c, (15, 422, 14, 11), false);
    thumb(&mut c, (0, 422, 14, 11), true);
    c
}

fn monoster_sheet() -> Canvas {
    let mut c = Canvas::new(56, 24, WINDOW);
    for (y, color) in [(0, LCD), (12, LCD_OFF)] {
        c.text_centred((0, y, 29, 12), "STEREO", color);
        c.text_centred((29, y, 27, 12), "MONO", color);
    }
    c
}

fn playpaus_sheet() -> Canvas {
    let mut c = Canvas::new(42, 9, WINDOW);
    c.glyph(
        1,
        1,
        "#...../##..../###.../####../###.../##..../#.....",
        LCD,
    );
    c.glyph(10, 1, "##.##/##.##/##.##/##.##/##.##/##.##/##.##", LCD);
    c.rect(19, 1, 7, 7, LCD);
    c.rect(39, 3, 3, 3, LCD);
    c
}

/// A seven-segment digit, nine by thirteen: bit 0 is the top bar, the
/// bits go clockwise from there, and bit 6 is the middle bar.
fn led_digit(c: &mut Canvas, x: i64, y: i64, digit: usize) {
    const D: [&str;11]=[".###./#...#/#..##/#.#.#/##..#/#...#/.###.", "..#../.##../..#../..#../..#../..#../.###.", ".###./#...#/....#/...#./..#../.#.../#####", "#####/...#./..#../...#./....#/#...#/.###.", "...#./..##./.#.#./#..#./#####/...#./...#.", "#####/#..../####./....#/....#/#...#/.###.", "..##./.#.../#..../####./#...#/#...#/.###.", "#####/....#/...#./..#../.#.../.#.../.#...", ".###./#...#/#...#/.###./#...#/#...#/.###.", ".###./#...#/#...#/.####/....#/...#./.##..", "...../...../...../#####/...../...../....."];
    let g:Vec<Vec<bool>>=D[digit].split('/').map(|r|r.chars().map(|k|k=='#').collect()).collect();
    for r in 0..7usize{for k in 0..5usize{if !g[r][k]{continue;}let (px,py)=(x+2*k as i64,y+2*r as i64);c.set(px,py,LCD);
        if k<4&&g[r][k+1]{c.set(px+1,py,LCD_MID);}if r<6&&g[r+1][k]{c.set(px,py+1,LCD_MID);}}}
}



fn numbers_sheet(extended: bool) -> Canvas {
    let mut c = Canvas::new(if extended { 108 } else { 99 }, 13, WINDOW);
    for digit in 0..10usize {
        led_digit(&mut c, 9 * digit as i64, 0, digit);
    }
    if extended {
        led_digit(&mut c, 99, 0, 10);
    }
    c
}

fn text_sheet() -> Canvas {
    let mut c = Canvas::new(155, 18, WINDOW);
    for (character, rows) in FONT {
        let (row, column) = font::cell(*character);
        c.glyph(i64::from(5 * column), i64::from(6 * row), rows, LCD);
    }
    c
}

fn pledit_sheet() -> Canvas {
    let mut c = Canvas::new(280, 186, PANEL);
    // The title row, active above inactive: corner, title, tile, corner.
    for (y, color) in [(0, TEXT), (21, DIM)] {
        c.rect(0, y, 178, 20, SURFACE);
        c.frame((0, y, 178, 20), OUTLINE);
        c.text_centred((26, y, 100, 20), "PLAYLIST", color);
        let width = 5 * 8 - 1;
        let start = 26 + (100 - width) / 2;
        // Across the left corner, the tiles, and the title on both sides
        // of its word; the right corner keeps its buttons.
        title_lines(&mut c, 4, 25, y + 8);
        title_lines(&mut c, 26, start - 8, y + 8);
        title_lines(&mut c, start + width + 8, 126, y + 8);
        title_lines(&mut c, 127, 152, y + 8);
        c.glyph_centred((156, y + 3, 9, 9), SHADE, SECONDARY, 0);
        c.glyph_centred((166, y + 3, 9, 9), CLOSE, SECONDARY, 0);
    }
    // The sides: a plain left edge and a right edge with the scroll track.
    c.rect(0, 42, 1, 29, EDGE);
    c.rect(11, 42, 1, 29, OUTLINE);
    c.rect(31, 42, 1, 29, EDGE);
    c.rect(50, 42, 1, 29, OUTLINE);
    c.rect(36, 42, 8, 29, WINDOW);
    c.rect(35, 42, 1, 29, OUTLINE);
    c.rect(44, 42, 1, 29, OUTLINE);
    // Pressed title buttons and the scroll handles.
    for (x, rows) in [(52, CLOSE), (62, SHADE), (150, UNSHADE)] {
        c.rect(x, 42, 9, 9, SURFACE_ACTIVE);
        c.glyph_centred((x, 42, 9, 9), rows, ACCENT, 0);
    }
    thumb(&mut c, (52, 53, 8, 18), false);
    thumb(&mut c, (61, 53, 8, 18), true);
    // Shade mode's bar: left end, tile, right end (inactive, then active).
    // A sunken strip runs along it for the song and its time; the
    // buttons sit on the plain bar at the right.
    for (x, y, width) in [(72, 42, 25), (72, 57, 25), (99, 57, 50), (99, 42, 50)] {
        c.rect(x, y, width, 14, SURFACE);
        c.rect(x, y, width, 1, OUTLINE);
        c.rect(x, y + 13, width, 1, OUTLINE);
    }
    c.rect(72, 42, 1, 14, OUTLINE);
    c.rect(148, 42, 1, 29, OUTLINE);
    // The strip is one sunken box across the whole bar: the left end
    // starts it three pixels in with its own edge, the tile carries it
    // straight across with no edges of its own, and the right end closes
    // it short of the buttons.
    c.rect(75, 44, 22, 10, WINDOW);
    c.rect(75, 44, 22, 1, OUTLINE);
    c.rect(75, 53, 22, 1, OUTLINE);
    c.rect(75, 44, 1, 10, OUTLINE);
    c.rect(72, 59, 25, 10, WINDOW);
    c.rect(72, 59, 25, 1, OUTLINE);
    c.rect(72, 68, 25, 1, OUTLINE);
    for y in [42, 57] {
        c.rect(99, y + 2, 27, 10, WINDOW);
        c.rect(99, y + 2, 27, 1, OUTLINE);
        c.rect(99, y + 11, 27, 1, OUTLINE);
        c.rect(125, y + 2, 1, 10, OUTLINE);
    }
    for (y, color) in [(42, SECONDARY), (57, DIM)] {
        c.glyph_centred((126, y + 3, 9, 9), UNSHADE, color, 0);
        c.glyph_centred((137, y + 3, 9, 9), CLOSE, color, 0);
    }
    // The bottom: both corners, the tile between them, the visualiser's
    // well, and a grip in the corner for resizing.
    c.frame((0, 72, 276, 38), OUTLINE);
    // The left half's menus, painted and quiet: Spotifast has no files
    // to add, but a bottom without them looks unfinished.
    for (x, label) in [(14, "ADD"), (43, "REM"), (72, "SEL"), (101, "MISC")] {
        label_button(&mut c, (x, 80, 22, 18), false, false, label);
    }
    // The right half: the running time's box, the little transport, the
    // song's time, LIST OPTS, and the grip. The sheet's right half is a
    // pixel over from where it lands in the window.
    display(&mut c, (130, 78, 64, 12));
    let mini: [&str; 6] = [
        "#..#/#.##/####/#.##/#..#",
        "#..../##.../###../##.../#....",
        "#.#/#.#/#.#/#.#/#.#",
        "###/###/###/###/###",
        "#..#/##.#/####/##.#/#..#",
        ".#./###/.../###/###",
    ];
    for (index, rows) in mini.into_iter().enumerate() {
        c.glyph_centred((129 + 10 * index as i64, 94, 10, 10), rows, SECONDARY, 0);
    }
    display(&mut c, (189, 93, 27, 12));
    label_button(&mut c, (232, 80, 22, 18), false, false, "");
    c.text(234, 83, "LIST", INK);
    c.text(234, 90, "OPTS", INK);
    for dy in 0..9 {
        for dx in 0..9 {
            if dx + dy >= 8 && (dx + dy) % 3 == 2 {
                c.set(265 + dx, 99 + dy, DIM);
            }
        }
    }
    c.rect(179, 0, 25, 1, OUTLINE);
    c.rect(179, 37, 25, 1, OUTLINE);
    display(&mut c, (205, 0, 75, 38));
    c
}

/// The equalizer window and its parts: the sliders' 28 frames, the
/// thumbs, the buttons in their states, the graph and the colour the
/// curve takes at each of its rows, and the preamp's line.
fn eqmain_sheet() -> Canvas {
    let mut c = Canvas::new(275, 315, PANEL);
    c.metal((0, 0, 275, 116));
    c.text(43, 37, "+12 DB", DIM);
    c.text(48, 65, "+0 DB", DIM);
    c.text(43, 96, "-12 DB", DIM);
    c.text(9, 104, "PREAMP", DIM);
    let labels = [
        "60", "170", "310", "600", "1K", "3K", "6K", "12K", "14K", "16K",
    ];
    for (band, label) in labels.iter().enumerate() {
        let centre = 78 + 18 * band as i64 + 7;
        let width = 5 * label.len() as i64 - 1;
        c.text(centre - width / 2, 104, label, DIM);
    }
    for (y, color, button) in [(134, TEXT, SECONDARY), (149, DIM, DIM)] {
        c.metal((0, y, 275, 14));
        c.text_centred((0, y + 1, 275, 12), "EQUALIZER", color);
        let width = 5 * 9 - 1;
        let start = (275 - width) / 2;
        title_lines(&mut c, 18, start - 8, y + 5);
        title_lines(&mut c, start + width + 8, 241, y + 5);
        // The shade button rests in the bar itself; the X is a sprite.
        c.glyph_centred((254, y + 3, 9, 9), SHADE, button, 0);
    }
    c.rect(0, 116, 9, 9, SURFACE);
    c.glyph_centred((0, 116, 9, 9), CLOSE, SECONDARY, 0);
    c.rect(0, 125, 9, 9, SURFACE_ACTIVE);
    c.glyph_centred((0, 125, 9, 9), CLOSE, ACCENT, 0);
    // ON and AUTO: off, on, off pressed, on pressed, left to right.
    for (x, pressed, on) in [
        (10, false, false),
        (69, false, true),
        (128, true, false),
        (187, true, true),
    ] {
        label_button(&mut c, (x, 119, 26, 12), pressed, on, "ON");
        label_button(&mut c, (x + 26, 119, 32, 12), pressed, on, "AUTO");
    }
    // The sliders: a groove with the level filled from the centre.
    for frame in 0..28i64 {
        let x = 13 + (frame % 14) * 15;
        let y = 164 + (frame / 14) * 65;
        display(&mut c, (x, y, 14, 63));
        c.rect(x + 5, y + 31, 4, 1, DIM);
        let level = ((27 - frame) * 62 + 13) / 27;
        if level < 31 {
            c.rect(x + 5, y + level, 4, 31 - level + 1, ACCENT);
        } else if level > 31 {
            c.rect(x + 5, y + 31, 4, level - 31 + 1, ACCENT_DARK);
        }
    }
    thumb(&mut c, (0, 164, 11, 11), false);
    thumb(&mut c, (0, 176, 11, 11), true);
    label_button(&mut c, (224, 164, 44, 12), false, false, "PRESETS");
    label_button(&mut c, (224, 176, 44, 12), true, true, "PRESETS");
    display(&mut c, (0, 294, 113, 19));
    c.rect(1, 303, 111, 1, LCD_OFF);
    for row in 0..19i64 {
        let t = row as f32 / 18.0;
        let mix = |channel: usize| {
            let from = f32::from(ACCENT[channel]);
            let to = f32::from(LCD[channel]);
            (from + (to - from) * t).round() as u8
        };
        c.set(115, 294 + row, [mix(0), mix(1), mix(2)]);
    }
    c.rect(0, 314, 113, 1, DIM);
    c
}

/// The equalizer rolled up, as Winamp 2.9 added it: the bar active and
/// inactive with sunken strips for the volume and balance, the three looks
/// of each mini slider's thumb, and the shade, unshade, and close buttons.
fn eq_ex_sheet() -> Canvas {
    let mut c = Canvas::new(275, 56, PANEL);
    for (y, color, button) in [(0, TEXT, SECONDARY), (15, DIM, DIM)] {
        c.metal((0, y, 275, 14));
        c.text(8, y + 4, "EQUALIZER", color);
        for (x, width) in [(61, 97), (164, 43)] {
            display(&mut c, (x, y + 3, width, 9));
            c.rect(x + 2, y + 7, width - 4, 1, SURFACE_HOVER);
        }
        c.text(212, y + 4, "VOL", DIM);
        c.text(231, y + 4, "BAL", DIM);
        c.glyph_centred((254, y + 3, 9, 9), UNSHADE, button, 0);
    }
    // Six thumbs, three pixels wide: low, middle, high for the volume,
    // then left, middle, right for the balance. The high and outer looks
    // light up, the way Winamp's base skin coloured them.
    for (index, x) in [1, 4, 7, 11, 14, 17].into_iter().enumerate() {
        let lit = matches!(index, 2 | 3 | 5);
        let (fill, light) = if lit {
            (ACCENT, KEY_HI)
        } else {
            (KEY, KEY_HI)
        };
        c.bevel((x, 30, 3, 7), fill, light, WINDOW);
    }
    for (x, y, rows, pressed) in [
        (1, 38, SHADE, true),
        (1, 47, UNSHADE, true),
        (11, 38, CLOSE, false),
        (11, 47, CLOSE, true),
    ] {
        let (fill, color) = if pressed {
            (SURFACE_ACTIVE, ACCENT)
        } else {
            (SURFACE, SECONDARY)
        };
        c.rect(x, y, 9, 9, fill);
        c.glyph_centred((x, y, 9, 9), rows, color, 0);
    }
    c
}

/// Winamp's generic window frame, in its layout (`src/skin/generic.rs`).
fn gen_sheet() -> Canvas {
    // Nothing else in the skin wears this colour: it divides the letters.
    const DIVIDER: Rgb = [0x00, 0xc6, 0xff];
    let mut c = Canvas::new(194, 109, DIVIDER);
    for (row, active) in [(0, true), (21, false)] {
        let title = if active { TEXT } else { DIM };
        for tile in 0..6 {
            let x = 26 * tile;
            c.rect(x, row, 25, 20, PANEL);
            c.rect(x, row, 25, 14, SURFACE);
            c.rect(x, row, 25, 1, OUTLINE);
            c.rect(x, row + 13, 25, 1, OUTLINE);
            // Grooves on the fill, none under the title.
            match tile {
                2 => {}
                5 => title_lines(&mut c, x, x + 12, row + 5),
                _ => title_lines(&mut c, x, x + 25, row + 5),
            }
        }
        c.rect(0, row, 1, 20, OUTLINE);
        let right = 130;
        c.rect(right + 24, row, 1, 20, OUTLINE);
        c.rect(right + 12, row + 3, 11, 9, SURFACE);
        c.glyph_centred((right + 14, row + 3, 9, 9), CLOSE, title, 0);
    }
    // The ends of the bottom, the sides, and their feet.
    for (x, y, width, height) in [
        (0, 42, 125, 14),
        (0, 57, 125, 14),
        (127, 72, 25, 14),
        (127, 42, 11, 29),
        (139, 42, 8, 29),
        (158, 42, 11, 24),
        (170, 42, 8, 24),
    ] {
        c.rect(x, y, width, height, PANEL);
    }
    for (x, y, width) in [(0, 55, 125), (0, 70, 125), (127, 85, 25)] {
        c.rect(x, y, width, 1, OUTLINE);
    }
    for (x, y, height) in [(0, 42, 14), (124, 57, 14), (127, 42, 29), (146, 42, 29)] {
        c.rect(x, y, 1, height, OUTLINE);
    }
    for (x, height) in [(158, 24), (177, 24)] {
        c.rect(x, 42, 1, height, OUTLINE);
    }
    c.rect(148, 42, 9, 9, SURFACE_ACTIVE);
    c.glyph_centred((148, 42, 9, 9), CLOSE, TEXT, 0);
    // The corner that resizes.
    for step in 0..3 {
        c.rect(106 + 4 * step, 67 - 3 * step, 3 * (3 - step) + 1, 1, DIM);
    }
    // The letters, each on a cell of its own, focused then not.
    for (y, color) in [(88, TEXT), (96, DIM)] {
        for (index, letter) in ('A'..='Z').enumerate() {
            let x = 1 + 7 * index as i64;
            c.rect(x, y, 6, 7, SURFACE);
            c.glyph(x + 1, y + 1, art(letter), color);
        }
    }
    c
}

/// The generic windows' colours, in the top row where Winamp reads them.
fn genex_sheet() -> Canvas {
    let mut c = Canvas::new(130, 75, PANEL);
    for (index, color) in [
        WINDOW,  // item background
        TEXT,    // item foreground
        WINDOW,  // window background
        TEXT,    // button text
        TEXT,    // window text
        OUTLINE, // dividers
        ACCENT,  // selection
        SURFACE, // list header background
        TEXT,    // list header text
    ]
    .into_iter()
    .enumerate()
    {
        c.set(48 + 2 * index as i64, 0, color);
    }
    c
}

const PLEDIT_TXT: &str = "[Text]\r\nNormal=#D5F5EF\r\nCurrent=#FF8A4A\r\nNormalBG=#0A1518\r\nSelectedBG=#1F5A5C\r\nFont=Arial\r\n";

/// Background, grid, sixteen spectrum bands from the top down, the
/// oscilloscope's five shades, and the peak marks.
fn viscolor_txt() -> String {
    let line = |color: Rgb, note: &str| format!("{},{},{} // {note}", color[0], color[1], color[2]);
    let mut lines = vec![line(WINDOW, "background"), line([0x16,0x2c,0x30], "grid")];
    for band in 0..16u8 {
        let t = f32::from(band) / 15.0;
        let mix = |channel: usize| {
            let from = f32::from([0xffu8,0xb4,0x86][channel]);
            let to = f32::from([0xe8u8,0x50,0x18][channel]);
            (from + (to - from) * t).round() as u8
        };
        lines.push(line([mix(0), mix(1), mix(2)], &format!("band {band}")));
    }
    for shade in [LCD, LCD, LCD, LCD_MID, LCD_MID] {
        lines.push(line(shade, "oscilloscope"));
    }
    lines.push(line(LCD, "peaks"));
    lines.join("\r\n") + "\r\n"
}

fn main(){
    for (n,c) in [("main",main_sheet()),("cbuttons",cbuttons_sheet()),("titlebar",titlebar_sheet()),("shufrep",shufrep_sheet()),("posbar",posbar_sheet()),("volume",volume_sheet()),("balance",balance_sheet()),("monoster",monoster_sheet()),("playpaus",playpaus_sheet()),("numbers",numbers_sheet(false)),("nums_ex",numbers_sheet(true)),("text",text_sheet()),("pledit",pledit_sheet()),("eqmain",eqmain_sheet()),("eq_ex",eq_ex_sheet()),("gen",gen_sheet()),("genex",genex_sheet())]{std::fs::write(format!("skin/{n}.bmp"),c.bmp()).unwrap();}
    std::fs::write("skin/pledit.txt",PLEDIT_TXT).unwrap();std::fs::write("skin/viscolor.txt",viscolor_txt()).unwrap();
}

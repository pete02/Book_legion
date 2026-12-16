use font8x8::{UnicodeFonts, BASIC_FONTS};
use image::{DynamicImage, ImageError, Rgb, RgbImage};

use super::cover_image::{encode_png, CoverImage, PNG_MEDIA_TYPE};

const WIDTH: u32 = 600;
const HEIGHT: u32 = 900;
const MARGIN: u32 = 48;
const GLYPH_SIDE: u32 = 8;
const GLYPH_SCALE: u32 = 5;
const CELL: u32 = GLYPH_SIDE * GLYPH_SCALE;
const LINE_HEIGHT: u32 = CELL + 16;
const CHARS_PER_LINE: usize = ((WIDTH - 2 * MARGIN) / CELL) as usize;
const MAX_LINES: usize = ((HEIGHT - 2 * MARGIN) / LINE_HEIGHT) as usize;
const BACKGROUND: Rgb<u8> = Rgb([32, 44, 72]);
const FOREGROUND: Rgb<u8> = Rgb([240, 240, 240]);

pub fn render(title: &str) -> Result<CoverImage, ImageError> {
    let mut canvas = RgbImage::from_pixel(WIDTH, HEIGHT, BACKGROUND);
    let lines = visible_lines(title);
    let top = HEIGHT.saturating_sub(lines.len() as u32 * LINE_HEIGHT) / 2;

    for (row, line) in lines.iter().enumerate() {
        let left = WIDTH.saturating_sub(line.chars().count() as u32 * CELL) / 2;
        draw_line(&mut canvas, line, left, top + row as u32 * LINE_HEIGHT);
    }

    Ok(CoverImage {
        bytes: encode_png(&DynamicImage::ImageRgb8(canvas))?,
        media_type: PNG_MEDIA_TYPE,
        converted: true,
    })
}

fn visible_lines(title: &str) -> Vec<String> {
    let mut lines = wrap_words(title, CHARS_PER_LINE);
    if lines.len() > MAX_LINES {
        lines.truncate(MAX_LINES);
        if let Some(last) = lines.last_mut() {
            replace_ending_with_ellipsis(last);
        }
    }
    lines
}

fn wrap_words(text: &str, width: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace().flat_map(|word| split_into_chunks(word, width)) {
        match lines.last_mut() {
            Some(line) if line.chars().count() + 1 + word.chars().count() <= width => {
                line.push(' ');
                line.push_str(&word);
            }
            _ => lines.push(word),
        }
    }
    lines
}

fn split_into_chunks(word: &str, width: usize) -> Vec<String> {
    word.chars()
        .collect::<Vec<_>>()
        .chunks(width)
        .map(|chunk| chunk.iter().collect())
        .collect()
}

fn replace_ending_with_ellipsis(line: &mut String) {
    let kept = line.chars().count().saturating_sub(3);
    *line = line.chars().take(kept).collect::<String>() + "...";
}

fn draw_line(canvas: &mut RgbImage, text: &str, left: u32, top: u32) {
    for (index, character) in text.chars().enumerate() {
        let glyph = BASIC_FONTS
            .get(character)
            .or_else(|| BASIC_FONTS.get('?'))
            .unwrap_or_default();
        draw_glyph(canvas, glyph, left + index as u32 * CELL, top);
    }
}

fn draw_glyph(canvas: &mut RgbImage, glyph: [u8; 8], x: u32, y: u32) {
    for (row, bits) in glyph.iter().enumerate() {
        for column in 0..GLYPH_SIDE {
            if bits & (1u8 << column) != 0 {
                fill_block(canvas, x + column * GLYPH_SCALE, y + row as u32 * GLYPH_SCALE);
            }
        }
    }
}

fn fill_block(canvas: &mut RgbImage, x: u32, y: u32) {
    for dy in 0..GLYPH_SCALE {
        for dx in 0..GLYPH_SCALE {
            canvas.put_pixel(x + dx, y + dy, FOREGROUND);
        }
    }
}
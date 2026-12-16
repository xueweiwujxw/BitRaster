// Can also run on a non-Windows build host.
#![allow(dead_code)]
#[path = "../src/grid.rs"]
mod grid;
#[path = "../src/view.rs"]
mod view;
use bitraster::{Binary, BitFormat};
use grid::{Grid, GridSpec};
use std::io::Cursor;
use view::{HorizontalScroll, OffsetFormat as Unit, View};

fn spec(bits: u64, width: usize, cols: usize) -> GridSpec {
    GridSpec {
        base: 0,
        bit_len: bits,
        top: 0,
        width,
        stride: 1,
        column: 0,
        cols,
        rows: 1,
    }
}
#[test]
fn offset_formats() {
    assert_eq!(Unit::HexBytes.parse("0x11.3"), Some(139));
    assert_eq!(Unit::DecimalBytes.parse("17.3"), Some(139));
    assert_eq!(Unit::DecimalBits.parse("139"), Some(139));
    for u in Unit::ALL {
        for n in [0, 7, 8, 139, u64::MAX] {
            assert_eq!(u.parse(&u.format(n, false)), Some(n));
        }
    }
}
#[test]
fn invalid_offset_never_wraps() {
    assert_eq!(Unit::HexBytes.parse("FFFFFFFFFFFFFFFF.7"), None);
    assert_eq!(Unit::DecimalBytes.parse("9.8"), None);
    assert_eq!(Unit::DecimalBits.parse("-1"), None);
}
#[test]
fn text_header_matches_ascii_cells() {
    let mut data = Binary::new(Cursor::new(b"abcdefghijklmnopqrstuvwxyz")).unwrap();
    for u in Unit::ALL {
        let mut page = spec(208, 208, 128);
        page.column = 8;
        let heading = View::HexAscii.heading(page.cols, u, page.column);
        let txt = view::render(&mut data, page, View::HexAscii, BitFormat::default(), u).unwrap();
        assert_eq!(heading.find("ASCII"), txt.find("bcdef"));
        assert_eq!(heading.find("01 02"), txt.find("62 63"));
        assert!(heading.contains("0F 10"));
    }
}
#[test]
fn long_frame_text_and_pixels_at_end() {
    let width = 1 << 20;
    let mut bytes = vec![0u8; width / 8];
    bytes[width / 8 - 4..].copy_from_slice(&[0xde, 0xad, 0xbe, 0xef]);
    let mut data = Binary::new(Cursor::new(bytes)).unwrap();
    let mut page = spec(width as u64, width, 32);
    page.column = width - 32;
    let text = view::render(
        &mut data,
        page,
        View::HexAscii,
        BitFormat::default(),
        Unit::DecimalBits,
    )
    .unwrap();
    assert!(text.contains("DE AD BE EF"));
    let pixels = Grid::load(&mut data, page, BitFormat::default()).unwrap();
    assert_eq!(pixels.values.len(), 32);
    assert_eq!(&pixels.values[..8], &[1, 1, 0, 1, 1, 1, 1, 0]);
    assert_eq!(pixels.value(31, 0), Some((width as u64 - 1, 1)));
}
#[test]
fn scrollbar_full_range() {
    for q in [1, 8] {
        for width in [128, 65536, 1048576, 1usize << 40] {
            let s = HorizontalScroll::new(width, 128, q);
            assert_eq!(s.column(s.position(0)), 0);
            assert_eq!(s.column(s.position(s.last())), width - 128);
        }
    }
}
#[test]
fn grid_black_white_and_inverse() {
    let mut data = Binary::new(Cursor::new([0xa5])).unwrap();
    let mut pixels = vec![];
    for invert in [false, true] {
        let g = Grid::load(&mut data, spec(8, 8, 8), view::bit_format(false, invert)).unwrap();
        g.pixels(None, None, &[], &mut pixels);
        for (col, &pixel) in pixels.iter().enumerate() {
            assert_eq!(
                pixel,
                if (0xa5 & (128 >> col) != 0) ^ invert {
                    0xffffff
                } else {
                    0
                }
            );
        }
    }
}
#[test]
fn empty_tail_and_stride() {
    let mut data = Binary::new(Cursor::new([0xa5])).unwrap();
    let mut p = spec(8, 8, 8);
    p.stride = 2;
    let g = Grid::load(&mut data, p, BitFormat::default()).unwrap();
    assert_eq!(&g.values[..4], &[1, 1, 0, 0]);
    assert_eq!(g.value(4, 0), None);
}

#[test]
fn batched_stride_matches_reference_bits_across_chunks() {
    let bytes: Vec<u8> = (0..300_000).map(|i| ((i * 113) ^ (i >> 5)) as u8).collect();
    let mut source = Binary::new(Cursor::new(&bytes)).unwrap();
    for step in [2, 3, 9, 133, 513, 262_144, 270_001] {
        let mut s = spec(bytes.len() as u64 * 8 - 29, 2101, 2100);
        s.base = 11;
        s.top = 3;
        s.column = 2;
        s.rows = 4;
        s.stride = step;
        let got = Grid::load(&mut source, s, BitFormat::default()).unwrap();
        for i in 0..s.rows * s.cols {
            let expected = s
                .position(i % s.cols, i / s.cols)
                .map(|k| {
                    let j = (s.base + k) as usize;
                    (bytes[j / 8] >> (7 - j % 8)) & 1
                })
                .unwrap_or(2);
            assert_eq!(got.values[i], expected, "step {step}, cell {i}");
        }
    }
}

#[test]
fn narrow_strips_across_unaligned_rows_and_partial_last_row() {
    let raw: Vec<u8> = (0..95000u32)
        .map(|n| n.wrapping_mul(211).rotate_left(n % 7) as u8)
        .collect();
    for order in [bitraster::BitOrder::Msb, bitraster::BitOrder::Lsb] {
        for invert in [false, true] {
            let format = BitFormat { order, invert };
            let mut source = Binary::new(Cursor::new(&raw)).unwrap();
            for width in [99, 4093, 8192] {
                let mut s = spec(source.bit_len() - 16, width, 37);
                s.top = 5;
                s.base = 7;
                s.column = 23;
                s.rows = (s.bit_len as usize / width) + 2;
                let g = Grid::load(&mut source, s, format).unwrap();
                for (i, &out) in g.values.iter().enumerate() {
                    let expected = s.position(i % s.cols, i / s.cols).map_or(2, |at| {
                        let k = (s.base + at) as usize;
                        let shift = if order == bitraster::BitOrder::Msb {
                            7 - k % 8
                        } else {
                            k % 8
                        };
                        ((raw[k / 8] >> shift) & 1) ^ u8::from(invert)
                    });
                    assert_eq!(
                        out, expected,
                        "{order:?} invert {invert} width {width} index {i}"
                    );
                }
            }
        }
    }
}

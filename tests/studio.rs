use bitraster::{studio::*, Binary, BitFormat, BitOrder};
use std::{
    io::{Cursor, Write},
    path::PathBuf,
    sync::atomic::AtomicBool,
};
static RUN: AtomicBool = AtomicBool::new(false);
static STOP: AtomicBool = AtomicBool::new(true);
const RAW: BitFormat = BitFormat {
    order: BitOrder::Msb,
    invert: false,
};
const REF: &[u8] = include_bytes!("../samples/sample-128bit.bin");
const RX: &[u8] = include_bytes!("../samples/sample-errors.bin");
fn bin(x: &[u8]) -> Binary<Cursor<&[u8]>> {
    Binary::new(Cursor::new(x)).unwrap()
}
fn bits(x: &[u8]) -> Vec<u8> {
    x.iter()
        .flat_map(|v| (0..8).map(move |k| (v >> (7 - k)) & 1))
        .collect()
}
fn pack(x: &[u8]) -> Vec<u8> {
    x.chunks(8)
        .map(|ch| {
            ch.iter()
                .enumerate()
                .fold(0, |v, (k, b)| v | (*b << (7 - k)))
        })
        .collect()
}
fn reference() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("samples/sample-128bit.bin")
}
#[test]
fn disjoint_scopes() {
    let c = Code::parse("0xD3 A5 7C 96", true).unwrap();
    let mut b = bin(RX);
    let s = search(&mut b, RAW, &c, 0, 1, false, &RUN).unwrap();
    assert_eq!(
        (s.total, s.period, s.frequency, s.anomalous),
        (255, Some(128), 253, 1)
    );
    assert_eq!((s.gap(4), s.rows[1].errors, s.rate()), (Some(256), 1, None));
    let r = sync_ber(&mut b, RAW, &c, 0, 128, 0, &RUN).unwrap();
    assert_eq!(
        (r.total, r.rows.len(), r.errors, r.compared),
        (256, 2, 33, 8192)
    );
    assert_eq!(
        (r.rows[0].first, r.rows[1].first, r.rows[1].errors),
        (Some(128), Some(512), 32)
    );
    let t = reference_ber(&mut b, &mut bin(REF), RAW, 0, 0, 0, &RUN).unwrap();
    assert_eq!(
        (t.errors, t.compared, t.rows[0].first),
        (34, 32768, Some(128))
    );
    assert_eq!(t.rate(), Some(34. / 32768.));
    let mut v = vec![];
    r.csv(&mut v).unwrap();
    let csv = String::from_utf8(v).unwrap();
    assert!(csv.contains("33,8192"));
    assert!(csv.contains("32,32,512"));
}
#[test]
fn mask_and_partial_sync_word() {
    let c = Code::parse("1?0?1", false).unwrap();
    let mut b = bin(&[0b10101_010, 0b00_11111_1]);
    let r = sync_ber(&mut b, RAW, &c, 0, 5, 0, &RUN).unwrap();
    assert_eq!((r.total, r.compared, r.errors), (3, 9, 4));
    assert_eq!(r.rows[0].first, Some(2));
    assert_eq!(Code::parse("A? ??", true).unwrap().known, 4);
    let r = sync_ber(&mut b, RAW, &c, 5, 5, 1, &RUN).unwrap();
    assert_eq!((r.errors, r.compared), (2, 3));
    let good = sync_ber(
        &mut bin(REF),
        RAW,
        &Code::parse("D3A57C96", true).unwrap(),
        0,
        128,
        0,
        &RUN,
    )
    .unwrap();
    assert!(good.rows.is_empty());
    assert_eq!(good.rate(), Some(0.0));
}
#[test]
fn strict_ranges_cancel_and_no_missing_denominator() {
    let mut b = bin(&[0x55]);
    let c = Code::parse("01", false).unwrap();
    assert!(Code::parse("????", false).is_err());
    assert!(Code::parse("A?", false).is_err());
    assert!(literal("F", true).is_err());
    assert!(sync_ber(&mut b, RAW, &c, 7, 2, 0, &RUN).is_err());
    assert!(sync_ber(&mut b, RAW, &c, 0, 2, 5, &RUN).is_err());
    assert!(sync_ber(&mut b, RAW, &c, 0, 1, 0, &RUN).is_err());
    assert!(reference_ber(&mut b, &mut bin(&[]), RAW, 0, 0, 0, &RUN).is_err());
    assert!(reference_ber(&mut b, &mut bin(&[0]), RAW, 1, 0, 8, &RUN).is_err());
    assert!(search(&mut b, RAW, &c, 0, 0, false, &STOP).is_err());
    assert!(sync_ber(&mut b, RAW, &c, 0, 2, 0, &STOP).is_err());
    assert!(reference_ber(&mut b, &mut bin(&[0]), RAW, 0, 0, 0, &STOP).is_err());
}
#[test]
fn unaligned_two_offsets_order_invert_and_cross_block() {
    let rx: Vec<_> = (0..9001).map(|i| (i * 17 + 91) as u8).collect();
    let mut logical = bits(&rx.iter().map(|v| !v.reverse_bits()).collect::<Vec<_>>());
    logical[3 + 65536] ^= 1;
    logical[3 + 65539] ^= 1;
    let tx = pack(&[&[0u8; 6][..], &logical[3..]].concat());
    let fmt = BitFormat {
        order: BitOrder::Lsb,
        invert: true,
    };
    let r = reference_ber(&mut bin(&rx), &mut bin(&tx), fmt, 3, 6, 65539, &RUN).unwrap();
    assert_eq!(
        (r.errors, r.compared, r.rows.len(), r.rows[0].first),
        (1, 65539, 1, Some(65539))
    );
    let r = reference_ber(&mut bin(&rx), &mut bin(&tx), fmt, 3, 6, 0, &RUN).unwrap();
    assert_eq!((r.errors, r.compared), (2, 72005));
}
#[test]
fn unaligned_overlap_tie_and_boundary() {
    let mut a = vec![0u8; 524320];
    a[524283..524295].fill(1);
    let bytes = pack(&a);
    for pat in ["1111111111", "1111?11111"] {
        let c = Code::parse(pat, false).unwrap();
        let r = search(&mut bin(&bytes), RAW, &c, 0, 0, false, &RUN).unwrap();
        assert_eq!(
            r.rows.iter().map(|e| e.pos).collect::<Vec<_>>(),
            vec![524283, 524284, 524285]
        );
        assert!(search(&mut bin(&bytes), RAW, &c, 1, 0, true, &RUN)
            .unwrap()
            .rows
            .is_empty());
    }
    let c = Code::parse("1", false).unwrap();
    let r = search(&mut bin(&[0b11010010]), RAW, &c, 0, 0, false, &RUN).unwrap();
    assert_eq!(r.period, None);
}
#[test]
fn region_strided_nonbyte_rows_and_padding() {
    let raw = bits(REF);
    for step in [1, 2, 7] {
        let reg = Region {
            start: 9,
            pitch: 137,
            width: 17,
            step,
            rows: 31,
        };
        let mut out = vec![];
        assert_eq!(reg.write(&mut bin(REF), RAW, &mut out, &RUN).unwrap(), 527);
        let mut expected = vec![];
        for row in 0..31 {
            for j in 0..17 {
                expected.push(raw[9 + row * 137 + j * step as usize]);
            }
        }
        assert_eq!(out, pack(&expected));
    }
    let reg = Region {
        start: 32,
        pitch: 128,
        width: 96,
        step: 1,
        rows: 0,
    };
    let mut out = vec![];
    assert_eq!(
        reg.write(&mut bin(REF), RAW, &mut out, &RUN).unwrap(),
        24576
    );
    assert_eq!(
        out,
        REF.chunks(16)
            .flat_map(|ch| ch[4..].to_vec())
            .collect::<Vec<_>>()
    );
    assert!(Region {
        width: u64::MAX,
        step: 9,
        ..reg
    }
    .dimensions(800)
    .is_err());
}
#[test]
fn bit_edits_match_independent_vector() {
    let mut h = History::new(Revision::open(&reference()).unwrap());
    let mut a = bits(REF);
    for i in 0..90 {
        let pos = (i * 7517) % (a.len() + 1);
        let del = (i % 14).min(a.len() - pos);
        let s = if i % 4 == 1 {
            ""
        } else if i % 3 == 0 {
            "11000100101"
        } else {
            "01011"
        };
        let p = if s.is_empty() {
            None
        } else {
            Some(literal(s, false).unwrap())
        };
        let next = h.current().edit(pos as u64, del as u64, p).unwrap();
        let mut b = h.commit(next).unwrap();
        a.splice(pos..pos + del, s.bytes().map(|c| c - b'0'));
        assert_eq!(b.bit_len(), a.len() as u64);
        assert_eq!(b.read_bits(0, a.len(), RAW).unwrap(), pack(&a));
        assert!(b.read_bit(b.bit_len(), RAW).is_err());
    }
    h.saved();
    assert!(!h.dirty());
    h.step(false).unwrap();
    assert!(h.dirty());
    h.step(true).unwrap();
    assert!(!h.dirty());
    h.step(false).unwrap();
    h.commit(h.current().edit(0, 3, None).unwrap()).unwrap();
    assert!(!h.redo() && h.dirty());
    while h.undo() {
        h.step(false).unwrap();
    }
    assert_eq!(
        h.current()
            .reader()
            .unwrap()
            .read_bits(0, 32768, RAW)
            .unwrap(),
        REF
    );
}
#[test]
fn output_safety_no_overwrite_cleanup_on_failure() {
    let dest = std::env::temp_dir().join(format!("bitraster-test-{}-out", std::process::id()));
    let res: std::io::Result<()> = create_output(&dest, |f| {
        f.write_all(b"partial")?;
        Err(std::io::Error::other("cancel"))
    });
    assert!(res.is_err() && !dest.exists());
    create_output(&dest, |f| f.write_all(b"original")).unwrap();
    assert!(create_output(&dest, |f| f.write_all(b"overwrite")).is_err());
    assert_eq!(std::fs::read(&dest).unwrap(), b"original");
    std::fs::remove_file(&dest).unwrap();
}

#[test]
fn edited_partial_byte_never_counts_padding() {
    let expected = bits(REF);
    for n in 1..=7 {
        let rev = Revision::open(&reference())
            .unwrap()
            .edit(8 + n, 32768 - 8 - n, None)
            .unwrap();
        let mut b = rev.reader().unwrap();
        for invert in [false, true] {
            let fmt = BitFormat {
                order: BitOrder::Lsb,
                invert,
            };
            let v: Vec<_> = expected[..8 + n as usize]
                .chunks(8)
                .flat_map(|c| c.iter().rev().map(|b| *b ^ u8::from(invert)))
                .collect();
            assert_eq!(b.read_bits(0, v.len(), fmt).unwrap(), pack(&v));
            assert_eq!(b.read_bits(3, v.len() - 3, fmt).unwrap(), pack(&v[3..]));
            for (k, x) in v.iter().enumerate() {
                assert_eq!(b.read_bit(k as u64, fmt).unwrap(), *x);
            }
            let cmp = reference_ber(&mut b, &mut bin(&pack(&v)), fmt, 0, 0, 0, &RUN).unwrap();
            assert_eq!((cmp.errors, cmp.compared), (0, n + 8));
        }
    }
}

#[test]
fn csv_columns_and_original_indices() {
    let c = Code::parse("D3A57C96", true).unwrap();
    let sync = sync_ber(&mut bin(RX), RAW, &c, 0, 128, 0, &RUN).unwrap();
    assert_eq!((sync.ordinal(0), sync.ordinal(1)), (2, 5));
    let found = search(&mut bin(RX), RAW, &c, 0, 1, false, &RUN).unwrap();
    let ref_ber = reference_ber(&mut bin(RX), &mut bin(REF), RAW, 1, 1, 0, &RUN).unwrap();
    for r in [sync, found, ref_ber] {
        let mut v = vec![];
        assert!(r.csv_cancel(&mut v, &STOP).is_err());
        assert!(v.is_empty());
        r.csv(&mut v).unwrap();
        let csv = String::from_utf8(v).unwrap();
        for line in csv.lines() {
            assert_eq!(line.split(',').count(), 12, "{line}");
        }
        let lines: Vec<_> = csv.lines().collect();
        match r.kind {
            Kind::Sync => assert!(lines[3].starts_with("Sync,5,512,32,,32,32,512,")),
            Kind::Search => assert!(lines
                .iter()
                .any(|line| line.starts_with("gap_count,253,,,128,"))),
            Kind::Reference => assert!(lines[2].ends_with(",,,1")),
        }
    }
}

#[test]
fn long_frame_sync_over_one_million_bits() {
    let pitch = 1_048_579;
    let mut data = vec![0u8; pitch * 3 + 8];
    for i in 0..3 {
        data[3 + i * pitch..11 + i * pitch].copy_from_slice(&bits(&[0xA5]));
    }
    data[3 + pitch + 3] ^= 1;
    let c = Code::parse("A5", true).unwrap();
    let raw = pack(&data);
    let r = sync_ber(&mut bin(&raw), RAW, &c, 3, pitch as u64, 3, &RUN).unwrap();
    assert_eq!(
        (r.compared, r.errors, r.rows[0].first),
        (24, 1, Some(pitch as u64 + 6))
    );
}

#[test]
fn soft_search_matches_slow_independent_oracle() {
    let rx = &RX[0..300];
    let masks = "1?01?10110?";
    let c = Code::parse(masks, false).unwrap();
    for order in [BitOrder::Lsb, BitOrder::Msb] {
        for invert in [false, true] {
            let fmt = BitFormat { order, invert };
            let mut v = bits(rx);
            if order == BitOrder::Lsb {
                for byte in v.chunks_mut(8) {
                    byte.reverse();
                }
            }
            for aligned in [true, false] {
                let expected: Vec<_> = v
                    .windows(masks.len())
                    .enumerate()
                    .skip(5)
                    .filter_map(|(pos, b)| {
                        let errors = b
                            .iter()
                            .copied()
                            .zip(masks.bytes())
                            .filter(|(x, e)| *e != b'?' && (x ^ u8::from(invert)) != e - b'0')
                            .count();
                        if (!aligned || pos % 8 == 0) && errors <= 2 {
                            Some((pos as u64, errors as u64))
                        } else {
                            None
                        }
                    })
                    .collect();
                let report = search(&mut bin(rx), fmt, &c, 5, 2, aligned, &RUN).unwrap();
                assert_eq!(
                    report
                        .rows
                        .iter()
                        .map(|r| (r.pos, r.errors))
                        .collect::<Vec<_>>(),
                    expected
                );
            }
        }
    }
}

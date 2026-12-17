use bitraster::{
    ber::{Clock, Generator, Report, Source},
    lab::pack,
    protocol::{Check, Input, Rule, Template},
    Binary,
};
use std::{io::Cursor, sync::atomic::AtomicBool};
static RUN: AtomicBool = AtomicBool::new(false);
fn open(b: &[u8]) -> Binary<Cursor<&[u8]>> {
    Binary::new(Cursor::new(b)).unwrap()
}
fn measure(t: &Template, b: &[u8]) -> Report {
    t.compare::<_, Cursor<&[u8]>>(&mut open(b), None, &RUN)
        .unwrap()
}
const DEMO: &[u8] = include_bytes!("../samples/payload.bin");
fn demo() -> Template {
    Template::parse(include_str!("../samples/payload.toml")).unwrap()
}
fn field(name: &str, start: usize, width: usize) -> Rule {
    Rule {
        name: name.into(),
        start,
        width,
        ..Default::default()
    }
}
fn layout(frame_bits: usize, fields: Vec<Rule>) -> Template {
    Template {
        frame_bits,
        fields,
        ..Default::default()
    }
}

#[test]
fn matches_independent_zlib_and_injected_coordinates() {
    let t = demo();
    assert_eq!(Template::parse(&t.encode().unwrap()).unwrap(), t);
    let d = t.decode(&mut open(DEMO), &RUN, None).unwrap();
    assert_eq!(
        (
            d.summary.frames,
            d.failed,
            d.first_issue,
            d.summary.sync_errors
        ),
        (256, 5, Some(2048), 0)
    );
    assert_eq!(
        d.rows
            .iter()
            .enumerate()
            .filter(|(_, v)| !v.issues.is_empty())
            .map(|(i, v)| {
                assert_eq!(v.issues.len(), 1);
                assert!(v.issues[0].starts_with("CRC32"));
                i
            })
            .collect::<Vec<_>>(),
        [2, 21, 48, 109, 221]
    );
    let r = measure(&t, DEMO);
    let expected: Vec<u64> = [
        (2, 20, 1),
        (21, 333, 3),
        (48, 448, 58),
        (109, 120, 2),
        (221, 800, 1),
    ]
    .into_iter()
    .flat_map(|(frame, col, n)| (0..n).map(move |j| frame * 1024 + 64 + col + j))
    .collect();
    assert_eq!(r.errors, expected);
    assert_eq!(
        (r.all.n, r.all.errors, r.fer.n, r.fer.errors),
        (237568, 65, 256, 5)
    );
    assert_eq!((r.excluded, r.missing, r.tail), (24576, 0, 0));
    assert_eq!(
        (r.columns[60].n, r.columns[84].n, r.columns[84].errors),
        (0, 256, 1)
    );
    assert_eq!(r.transitions, [(64, true), (49216, false), (50240, true)]);
    assert_eq!(r.series[48].count.errors, 58);
    assert_eq!(
        r.bursts.into_iter().collect::<Vec<_>>(),
        [(1, 2), (2, 1), (3, 1), (58, 1)]
    );
}
#[test]
fn all_clocks_are_distinguishable_by_oracle() {
    let mut t = demo();
    let mut seq = vec![1u8; 15];
    for i in 0..(1024 * 19) {
        seq.push(seq[i] ^ seq[i + 14]);
    }
    let modes = [Clock::Reset, Clock::Selected, Clock::Frame];
    for clock in modes {
        let mut bits = vec![0; 19 * 1024];
        for f in 0..19 {
            let from = match clock {
                Clock::Reset => 0,
                Clock::Selected => f * 928,
                Clock::Frame => f * 1024 + 64,
            };
            bits[f * 1024 + 64..f * 1024 + 992].copy_from_slice(&seq[from..from + 928]);
        }
        for mode in modes {
            t.ber.clock = mode;
            let r = measure(&t, &pack(&bits));
            assert_eq!(r.all.n, 19 * 928);
            assert_eq!(r.all.errors == 0, mode == clock);
        }
    }
    t.ber.clock = Clock::Frame;
    assert_eq!(measure(&t, DEMO).all.errors, 118408);
    t.ber.clock = Clock::Reset;
    assert_eq!(measure(&t, DEMO).all.errors, 118521);
}
#[test]
fn custom_polynomial_direction_output_inversion_and_presets() {
    let mut t = demo();
    for (n, k) in [
        (7, 6),
        (9, 5),
        (15, 14),
        (23, 18),
        (31, 28),
        (4, 1),
        (64, 3),
    ] {
        if n == 4 || n == 64 {
            t.ber.degree = n;
            t.ber.seed = format!("{}", u64::MAX >> (64 - n));
            t.ber.polynomial = format!("{}", 1 + (1 << k));
            t.ber.inverted = false;
            t.ber.left = false;
        } else {
            t.ber.preset(n);
        }
        t.ber.output = 1;
        let mut right = Generator::new(&t.ber).unwrap();
        t.ber.left = true;
        t.ber.inverted = true;
        t.ber.output = n - 2;
        let mut left = Generator::new(&t.ber).unwrap();
        let mut seq = vec![1; n];
        for i in 0..512 {
            seq.push(seq[i] ^ seq[i + k]);
            assert_eq!(seq[i + 1], right.step());
            assert_eq!(1 - seq[i + 1], left.step());
        }
    }
}
#[test]
fn crc_check_vectors_and_wrapping_byte_sum() {
    for (width, poly, reflect, init, xor, bytes) in [
        (16, "0x1021", false, "0xFFFF", "0", &[0x29, 0xB1][..]),
        (
            32,
            "0x04C11DB7",
            true,
            "0xFFFFFFFF",
            "0xFFFFFFFF",
            &[0xCB, 0xF4, 0x39, 0x26][..],
        ),
    ] {
        let mut b = b"123456789".to_vec();
        b.extend_from_slice(bytes);
        let t = layout(
            72 + width,
            vec![Rule {
                check: Check::Crc,
                polynomial: poly.into(),
                initial: init.into(),
                xor_out: xor.into(),
                reflect_in: reflect,
                reflect_out: reflect,
                ..field("CRC", 72, width)
            }],
        );
        assert_eq!(t.decode(&mut open(&b), &RUN, None).unwrap().failed, 0);
        b[0] ^= 4;
        assert_eq!(t.decode(&mut open(&b), &RUN, None).unwrap().failed, 1);
    }
    let t = layout(
        24,
        vec![Rule {
            check: Check::Sum,
            ..field("sum", 16, 8)
        }],
    );
    assert_eq!(
        t.decode(&mut open(&[255, 2, 1, 255, 3, 3]), &RUN, None)
            .unwrap()
            .failed,
        1
    );
}
#[test]
fn variable_frames_condition_dynamic_payload_counter_wrap_and_incomplete_tail() {
    let mut t = layout(
        96,
        vec![
            Rule {
                check: Check::Counter,
                ..field("counter", 0, 8)
            },
            field("len", 8, 8),
            Rule {
                typ: "HEX".into(),
                trim_end: 8,
                ber: true,
                ..field("body", 16, 0)
            },
            Rule {
                when: "len".into(),
                equals: "2".into(),
                ..field("opt", 24, 8)
            },
            Rule {
                from_end: true,
                check: Check::Fixed,
                expected: "0xaa".into(),
                ..field("tail", 0, 8)
            },
        ],
    );
    t.length_field = "len".into();
    t.length_add = 24;
    let b = [255, 1, 0, 170, 0, 2, 0, 1, 170, 2, 1, 0, 171, 3, 3, 0];
    let d = t.decode(&mut open(&b), &RUN, None).unwrap();
    assert_eq!((d.summary.frames, d.summary.tail, d.failed), (3, 24, 1));
    assert_eq!(d.rows[2].issues.len(), 2);
    assert_eq!(d.rows[0].cells[3], "");
    assert_eq!(
        d.rows[1].offsets,
        [Some(32), Some(40), Some(48), Some(56), Some(64)]
    );
    assert_eq!(d.rows[1].cells[2], "0x0001");
    let r = measure(&t, &b);
    assert_eq!((r.all.n, r.all.errors, r.tail), (32, 1, 24));
    assert_eq!(r.errors, [63]);
    assert!(t
        .decode(&mut open(&[1, 99, 0, 0]), &RUN, None)
        .unwrap_err()
        .to_string()
        .contains("第 1 帧"));
}
#[test]
fn mixed_bit_orders_signed_scaling_enum_and_float() {
    let mut fields = vec![];
    for order in ["BE", "LE", "LSB", "REV8"] {
        fields.push(Rule {
            typ: "HEX".into(),
            order: order.into(),
            ..field(order, 0, 16)
        });
    }
    fields.push(Rule {
        typ: "I".into(),
        scale: 0.5,
        bias: 1.,
        unit: "V".into(),
        ..field("signed", 16, 8)
    });
    fields.push(Rule {
        labels: "18=开".into(),
        ..field("mode", 0, 8)
    });
    fields.push(Rule {
        typ: "F".into(),
        ..field("float", 24, 32)
    });
    let d = layout(56, fields)
        .decode(&mut open(&[0x12, 0x34, 0xFC, 0x3f, 0xc0, 0, 0]), &RUN, None)
        .unwrap();
    assert_eq!(
        d.rows[0].cells,
        ["0x1234", "0x3412", "0x2C48", "0x482C", "-1 V", "开 (18)", "1.5"]
    );
}
#[test]
fn independent_sampling_lsb_invert_stride_and_partial_reference() {
    let mut t = layout(4, vec![]);
    t.rx = Input {
        at: 1,
        step: 2,
        lsb: true,
        invert: true,
    };
    t.ber.source = Source::Reference;
    t.ber.tx = Input {
        at: 2,
        step: 3,
        lsb: false,
        invert: false,
    };
    // RX = 0101 0101. TX = 0100 0, last three reference bits absent.
    let r = t
        .compare(&mut open(&[0x22, 0x22]), Some(&mut open(&[4, 1])), &RUN)
        .unwrap();
    assert_eq!((r.all.n, r.fer.n, r.fer.errors, r.missing), (5, 1, 1, 3));
    assert_eq!(r.errors, [7]);
    assert_eq!(r.samples, r.excluded + r.missing + r.all.n);
    t.ber.tx.at = 16;
    assert!(t
        .compare(&mut open(&[0]), Some(&mut open(&[0])), &RUN)
        .is_err());
}
#[test]
fn packed_tx_and_overlap_union() {
    let mut t = layout(
        8,
        vec![
            Rule {
                ber: true,
                ..field("a", 2, 3)
            },
            Rule {
                ber: true,
                ..field("b", 3, 3)
            },
        ],
    );
    t.ber.source = Source::Reference;
    t.ber.packed_tx = true;
    let rx = [0b11101000, 0b00010111];
    let r = t
        .compare(&mut open(&rx), Some(&mut open(&[0xa5])), &RUN)
        .unwrap();
    assert_eq!((r.all.n, r.all.errors, r.excluded), (8, 0, 8));
    t.ber.packed_tx = false;
    let r = t
        .compare(&mut open(&rx), Some(&mut open(&[0x28, 0x14])), &RUN)
        .unwrap();
    assert_eq!((r.all.n, r.all.errors), (8, 0));
}
#[test]
fn wildcard_mask_bit_pattern_and_hysteresis() {
    let mut t = layout(8, vec![]);
    t.ber.hex = false;
    t.ber.pattern = "0?10".into();
    t.ber.mask = "1101".into();
    let r = measure(&t, &[255]);
    assert_eq!(r.errors, [0, 3, 4, 7]);
    assert_eq!(r.excluded, 4);
    assert_eq!(r.bursts[&2], 1);
    t.ber.mask = "0000".into();
    assert!(t.validate().is_err());
    t.ber.mask.clear();
    t.ber.pattern = "0".into();
    t.ber.window = 8;
    t.ber.lose_percent = 50.;
    t.ber.regain_percent = 0.;
    let r = measure(&t, &[0x80, 0, 1, 15, 1, 0]);
    assert_eq!(r.transitions, [(8, true), (24, false), (40, true)]);
}
#[test]
fn coverage_errors_and_cancellation() {
    for text in [
        "",
        "xyz=4",
        "version=2",
        "frame_bits=0",
        "[[fields]]\nname='x'\nwhen='y'",
        "[[fields]]\nname='x'\nwidth=65",
        "[[fields]]\nname='x'\nstart=128",
        "[ber]\nsource='prbs'\nseed='0'",
        "[rx]\nstep=0",
        "[[fields]]\nname='x'\n[[fields]]\nname='x'",
    ] {
        assert!(Template::parse(text).is_err(), "{text}");
    }
    let mut t = layout(
        8,
        vec![
            field("tag", 0, 1),
            Rule {
                ber: true,
                when: "tag".into(),
                equals: "1".into(),
                ..field("data", 1, 7)
            },
        ],
    );
    assert!(t
        .compare::<_, Cursor<&[u8]>>(&mut open(&[0]), None, &RUN)
        .is_err());
    t.sync_hex = "AA".into();
    let r = measure(&t, &[0xaa, 0xbb]);
    assert_eq!(r.sync_errors, 1);
    let cancel = AtomicBool::new(true);
    assert!(t.decode(&mut open(DEMO), &cancel, None).is_err());
    assert!(t
        .compare::<_, Cursor<&[u8]>>(&mut open(DEMO), None, &cancel)
        .is_err());
}
#[test]
fn preview_is_bounded_but_export_and_aggregates_are_complete() {
    let mut t = layout(8, vec![field("x", 0, 8)]);
    t.ber.window = 8;
    let b = vec![1; 10001];
    let r = measure(&t, &b);
    assert_eq!(r.series.iter().map(|s| s.count.n).sum::<u64>(), 80008);
    assert_eq!(r.series.iter().map(|s| s.count.errors).sum::<u64>(), 10001);
    assert!(r.series.len() <= 1024);
    let mut csv = vec![];
    r.csv(&mut csv, &RUN).unwrap();
    assert_eq!(
        String::from_utf8(csv)
            .unwrap()
            .lines()
            .filter(|s| s.starts_with("error,"))
            .count(),
        10001
    );
    let d = t.decode(&mut open(&b), &RUN, None).unwrap();
    assert_eq!(d.rows.len(), 4096);
    let mut csv = vec![];
    t.decode(&mut open(&b), &RUN, Some(&mut csv)).unwrap();
    assert_eq!(String::from_utf8(csv).unwrap().lines().count(), 10002);
    let mut csv = vec![];
    demo()
        .decode(&mut open(DEMO), &RUN, Some(&mut csv))
        .unwrap();
    assert!(String::from_utf8(csv)
        .unwrap()
        .lines()
        .nth(1)
        .unwrap()
        .contains(&hex_payload()));
}
fn hex_payload() -> String {
    DEMO[8..124].iter().map(|v| format!("{v:02X}")).collect()
}

#[test]
fn unaligned_long_frame_and_wide_value_across_cache_refills() {
    let width = 300_001;
    let mut t = layout(
        width,
        vec![Rule {
            typ: "HEX".into(),
            ber: true,
            ..field("payload", 0, width)
        }],
    );
    t.rx.at = 3;
    t.rx.step = 3;
    t.frames = 2;
    let mut bits = vec![0; 3 + 6 * width];
    let errors = [
        3usize,
        3 + 3 * 89_123,
        3 + 3 * width,
        3 + 3 * (2 * width - 1),
    ];
    for e in errors {
        bits[e] = 1;
    }
    let data = pack(&bits);
    let r = measure(&t, &data);
    assert_eq!(r.errors, errors.map(|at| at as u64));
    assert_eq!((r.all.n, r.columns[0].errors), (600_002, 2));
    let mut csv = vec![];
    t.decode(&mut open(&data), &RUN, Some(&mut csv)).unwrap();
    let s = String::from_utf8(csv).unwrap();
    assert!(s.lines().nth(2).unwrap().contains("0x10000"));
    assert!(s.lines().nth(2).unwrap().ends_with("0001\""));
}
#[test]
fn exhausted_coordinate_and_event_buffers_preserve_all_counts() {
    let mut t = layout(8, vec![]);
    t.ber.window = 1;
    let input = vec![0xaa; 250_001];
    let r = measure(&t, &input);
    assert_eq!(r.errors.len(), 1_000_000);
    assert_eq!(r.all.errors, 1_000_004);
    assert_eq!(r.transition_count, 2_000_008);
    assert_eq!(r.transitions.len(), 65_536);
    assert_eq!(r.locked, Some(true));
    assert_eq!(r.bursts[&1], 1_000_004);
}
#[test]
#[ignore = "wall-clock measurement in release mode"]
fn protocol_throughput() {
    let t = demo();
    // Repeating the capture verbatim would reset the TX phase every 256 frames.
    // Instead, reconstruct a continuous stream from the bit recurrence, and
    // repeat only the fault positions. CRC bytes are excluded from this test.
    let mut bytes = DEMO.repeat(256);
    let mut ring = [1u8; 15];
    let mut at = 0;
    for (i, frame) in bytes.chunks_exact_mut(128).enumerate() {
        for byte in &mut frame[8..124] {
            *byte = 0;
            for _ in 0..8 {
                let bit = ring[at];
                ring[at] ^= ring[(at + 14) % 15];
                at = (at + 1) % 15;
                *byte = (*byte << 1) | bit;
            }
        }
        let (from, len) = match i % 256 {
            2 => (20, 1),
            21 => (333, 3),
            48 => (448, 58),
            109 => (120, 2),
            221 => (800, 1),
            _ => (0, 0),
        };
        for pos in from..from + len {
            frame[8 + pos / 8] ^= 0x80 >> (pos % 8);
        }
    }
    assert_eq!(&bytes[..DEMO.len()], DEMO);
    for _ in 0..3 {
        let now = std::time::Instant::now();
        let r = measure(&t, &bytes);
        assert_eq!((r.all.n, r.all.errors), (60_817_408, 16_640));
        println!(
            "8 MiB memory, 65536 frames, PRBS15 and field mask: {:.3}s",
            now.elapsed().as_secs_f64()
        );
    }
}

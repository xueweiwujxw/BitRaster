use bitraster::{lab::*, signal::*, transform, Binary, BitFormat};
use std::io::Cursor;
use std::sync::atomic::AtomicBool;
const RAW: BitFormat = BitFormat {
    order: bitraster::BitOrder::Msb,
    invert: false,
};
const RUN: AtomicBool = AtomicBool::new(false);
const STOP: AtomicBool = AtomicBool::new(true);
const DATA: &[u8] = include_bytes!("../samples/telemetry.bin");
const FIELDS: &str = include_str!("../samples/telemetry.brfields");
const PROJ: &str = include_str!("../samples/telemetry.brproj");
const S: Scope = Scope {
    at: 0,
    pitch: 128,
    fmt: RAW,
};
fn bin(bytes: &[u8]) -> Binary<Cursor<&[u8]>> {
    Binary::new(Cursor::new(bytes)).unwrap()
}
#[test]
fn stats_known() {
    let mut c = Col::default();
    for b in [1, 0, 1, 0, 2] {
        c.add(b);
    }
    assert_eq!((c.n, c.ones, c.flips, c.h(), c.flip()), (4, 2, 3, 1., 1.));
    let p = profile(&mut bin(DATA), S, &RUN).unwrap();
    assert_eq!(p.n, 512);
    assert!(p.cols[..32].iter().all(|c| c.fixed()));
    assert_eq!(p.cols[0].ones, 512);
    assert!(p.cols[47].flip() > 0.98);
    assert!(profile(&mut bin(DATA), S, &STOP).is_err());
}
#[test]
fn protocol_roundtrip() {
    let p = Project::parse(PROJ).unwrap();
    assert_eq!(p.settings.fields.len(), 7);
    assert_eq!(p.settings.marks[0].0, 10368);
    let check = Project::parse(&p.encode()).unwrap();
    assert_eq!(check.settings.template(), FIELDS);
    assert_eq!(check.scope, S);
    assert!(Project::parse(&PROJ.replace("65536 0 128", "65536 0 0")).is_err());
    let mut src = bin(DATA);
    let mut report = vec![];
    field_csv(&mut src, S, &p.settings.fields, &mut report, &RUN).unwrap();
    let text = String::from_utf8(report).unwrap();
    assert_eq!(text.lines().count(), 513);
    assert_eq!(text.matches("通过").count(), 512);
    assert!(text.contains("0xD3A57C96"));
    assert!(text.contains("27 °C"));
    assert_eq!(crc16(65535, b"123456789"), 0x29B1);
    let mut raw = DATA.to_vec();
    raw[14] ^= 1;
    assert_eq!(
        p.settings.fields[6].read(&mut bin(&raw), S, 0).unwrap().0,
        0.
    );
}
#[test]
fn fields_order_and_types() {
    let f = |s: &str| Field::parse(s, 128).unwrap();
    assert_eq!(f("x|5|16|U|LE|1|0||").raw(&[0x12, 0x34]), 0x3412);
    assert_eq!(f("x|1|5|U|LSB|1|0||").raw(&[0x98]), 0b11001);
    assert_eq!(f("x|0|8|Q4|BE|1|0||").decode(0xf0).0, -1.);
    assert_eq!(
        f("x|0|32|F|BE|1|0||").decode(1.25f32.to_bits() as u64).0,
        1.25
    );
    assert_eq!(f("x|0|64|I|BE|1|0||").decode(u64::MAX).0, -1.);
    assert!(Field::parse("x|120|12|U|BE|1|0||", 128).is_err());
    assert!(Field::parse("x|120|0|U|BE|1|0||", 128).is_err());
    assert!(Field::parse("x|0|12|U|LE|1|0||", 128).is_err());
    assert!(Field::parse("x|0|8|F|BE|1|0||", 128).is_err());
}
#[test]
fn counter_gaps_and_repeats() {
    let f = Settings::fields_from(FIELDS, 128).unwrap();
    let report = sequence(&mut bin(DATA), S, &f[1], &RUN).unwrap();
    assert_eq!(
        report.rows.iter().map(|e| e.pos).collect::<Vec<_>>(),
        vec![10400, 15520, 44832]
    );
    let f = Field::parse("x|0|8|U|BE|1|0||", 8).unwrap();
    assert!(sequence(
        &mut bin(&[254, 255, 0, 1]),
        Scope { pitch: 8, ..S },
        &f,
        &RUN
    )
    .unwrap()
    .rows
    .is_empty());
}
#[test]
fn auto_counter() {
    let rep = survey(&mut bin(DATA), S, &RUN).unwrap();
    assert!(
        rep.rows
            .iter()
            .any(|e| e.kind == 2 && e.pos == 32 && e.span == 16),
        "{:?}",
        &rep.rows[..rep.rows.len().min(8)]
    );
}
#[test]
fn ranked_sync() {
    let report = discover(&mut bin(DATA), S, 32, 1024, 65536, &RUN).unwrap();
    assert_eq!(
        (
            report.rows[0].span,
            report.rows[0].pos,
            report.rows[0].data.as_str()
        ),
        (128, 0, "D3A57C96")
    );
    let v = [vec![1, 1, 0, 0, 0], unpack(DATA, 16384)].concat();
    let report = discover(&mut bin(&pack(&v)), S, 80, 240, 16000, &RUN).unwrap();
    assert_eq!(report.rows[0].span, 128);
    assert!(discover(&mut bin(DATA), S, 10, 1024, 65536, &STOP).is_err());
}
#[test]
fn inserted_and_deleted_bit() {
    let mut v = unpack(DATA, 128 * 30);
    v.insert(10 * 128 - 1, 0);
    v.remove(19 * 128);
    let r = resync(&mut bin(&pack(&v)), S, "D3A57C96", 6, 0, &RUN).unwrap();
    assert_eq!(r.rows.len(), 2);
    assert_eq!(r.rows[0].pos, 1281);
    assert_eq!(r.rows[1].pos, 2432);
    assert_eq!(r.frames.len(), 30);
}
#[test]
fn lock_all_prbs() {
    for &(n, k) in &TAPS {
        for inv in [false, true] {
            let mut p = Prbs {
                n,
                k,
                state: 0x55,
                inv,
            };
            let mut v: Vec<_> = (0..1024).map(|_| p.step()).collect();
            v[0] ^= 1;
            v[134] ^= 1;
            v[300] ^= 1;
            let got = lock(&v, 0).unwrap();
            assert_eq!((got.n, got.k, got.inv, got.state), (n, k, inv, 0x55));
        }
    }
    assert!(lock(&[0; 512], 0).is_err());
}
#[test]
fn prbs_independent_capture() {
    let bytes = include_bytes!("../samples/prbs15.bin");
    let got = lock(&unpack(bytes, 2048), 0).unwrap();
    assert_eq!((got.n, got.state), (15, 0x7fff));
    let q = quality(
        &mut bin(bytes),
        S,
        65536,
        Expected::<Cursor<&[u8]>>::Prbs(got),
        &RUN,
    )
    .unwrap();
    assert_eq!((q.all.errors, q.all.n, q.all.first), (99, 65536, Some(500)));
    assert_eq!(q.bursts.keys().last(), Some(&28));
    assert_eq!(q.gaps.values().sum::<u64>(), 98);
    assert_eq!(q.series.iter().map(|b| b.errors).sum::<u64>(), 99);
}
#[test]
fn align_and_distribution() {
    let tx = unpack(DATA, 8192);
    let mut rx = [vec![1; 17], tx.clone()].concat();
    rx[17 + 77] ^= 1;
    rx[17 + 78] ^= 1;
    rx[17 + 127] ^= 1;
    assert_eq!(align(&rx, &tx, 64, &RUN).unwrap(), (17, 0));
    assert_eq!(align(&tx, &rx, 64, &RUN).unwrap(), (0, 17));
    assert!(align(&[1; 512], &[1; 512], 8, &RUN).is_err());
    let q = quality(
        &mut bin(&pack(&rx)),
        Scope { at: 17, ..S },
        8191,
        Expected::Reference(&mut bin(DATA), 0),
        &RUN,
    )
    .unwrap();
    assert_eq!(
        (q.all.errors, q.all.n, q.fer.errors, q.fer.n),
        (3, 8191, 1, 63)
    );
    assert_eq!(q.columns[77].errors, 1);
    assert_eq!(q.bursts[&2], 1);
    let mut out = vec![];
    q.csv(&mut out, &RUN).unwrap();
    assert!(String::from_utf8(out).unwrap().contains("burst_length,2,1"));
}
#[test]
fn transform_reversibility() {
    let data = unpack(DATA, 512);
    for ops in [
        "invert|invert",
        "rev|rev",
        "swap16|swap16",
        "swap32|swap32",
        "swap64|swap64",
        "nrzi:1|un_nrzi:1",
        "mux:4|demux:4",
        "demux:8|mux:8",
        "man|un_man",
        "xor:AA55|xor:AA55",
        "lfsr:7:6:127|lfsr:7:6:127",
        "rol:3|ror:3",
        "nrz",
    ] {
        assert_eq!(transform::apply(&data, ops, &RUN).unwrap(), data, "{ops}");
    }
    assert_eq!(
        pack(&transform::apply(&data, "strip:128:32:16", &RUN).unwrap()),
        DATA[..64]
            .chunks(16)
            .flat_map(|x| x[4..14].iter().copied())
            .collect::<Vec<_>>()
    );
    assert!(transform::apply(&data, "un_man", &RUN).is_err());
    assert!(transform::apply(&data, "stride:0:0", &RUN).is_err());
    assert!(transform::apply(&data, "rev", &STOP).is_err());
}
#[test]
fn transform_bits() {
    let v = unpack(&[0x87], 8);
    for (op, b) in [
        ("rev", 0xe1),
        ("shl:2", 0x1c),
        ("shr:2", 0x21),
        ("and:AA", 0x82),
        ("or:10", 0x97),
        ("stride:2:1", 0x30),
    ] {
        assert_eq!(pack(&transform::apply(&v, op, &RUN).unwrap()), vec![b]);
    }
}
#[test]
fn split_rejoin() {
    let p = std::env::temp_dir().join(format!("bitraster-split-{}", std::process::id()));
    std::fs::create_dir(&p).unwrap();
    let file = p.join("file.bin");
    std::fs::write(&file, DATA).unwrap();
    let n = transform::split(&file, 1500, &RUN).unwrap();
    assert_eq!(n, 6);
    let files: Vec<_> = (1..=n)
        .map(|i| p.join(format!("file.bin.{i:04}")))
        .collect();
    let mut out = vec![];
    transform::concatenate(&files, &mut out, &RUN).unwrap();
    assert_eq!(out, DATA);
    assert!(transform::split(&file, 1500, &RUN).is_err());
    std::fs::remove_dir_all(p).unwrap();
}

#[test]
fn repeated_flags_and_negative_control() {
    let mut rows: Vec<u8> = (0..96).map(|r| if r % 5 == 0 { 0x20 } else { 0 }).collect();
    let scope = Scope { pitch: 8, ..S };
    let f = survey(&mut bin(&rows), scope, &RUN).unwrap();
    assert!(f
        .rows
        .iter()
        .any(|e| e.pos == 2 && e.span == 1 && e.reason == "周期 5 帧"));
    rows[91] ^= 0x20;
    let f = survey(&mut bin(&rows), scope, &RUN).unwrap();
    assert!(!f.rows.iter().any(|e| e.reason == "周期 5 帧"));
}

#[test]
fn sample_relock_and_tolerance() {
    let mut data = include_bytes!("../samples/telemetry-slip.bin").to_vec();
    let r = resync(&mut bin(&data), S, "D3A57C96", 8, 0, &RUN).unwrap();
    assert_eq!(r.frames.len(), 512);
    assert_eq!(
        r.rows.iter().map(|e| e.pos).collect::<Vec<_>>(),
        vec![1281, 2432]
    );
    assert_eq!(
        (r.frames[9], r.frames[10], r.frames[18], r.frames[19]),
        (1152, 1281, 2305, 2432)
    );
    data[16] ^= 1;
    assert_eq!(
        resync(&mut bin(&data), S, "D3A57C96", 8, 0, &RUN)
            .unwrap()
            .frames
            .len(),
        511
    );
    assert_eq!(
        resync(&mut bin(&data), S, "D3A57C96", 8, 1, &RUN)
            .unwrap()
            .frames
            .len(),
        512
    );
    assert!(resync(&mut bin(&data), S, "D3A57C96", 8, 0, &STOP).is_err());
}

#[test]
fn error_free_and_partial_final_frame() {
    let mut tx = bin(DATA);
    let mut rx = bin(DATA);
    let a = quality(&mut rx, S, 1025, Expected::Reference(&mut tx, 0), &RUN).unwrap();
    assert_eq!(
        (a.all.errors, a.all.n, a.fer.n, a.fer.errors, a.all.first),
        (0, 1025, 8, 0, None)
    );
    assert!(a.bursts.is_empty() && a.gaps.is_empty());
    let mut different = DATA.to_vec();
    different[128] ^= 128;
    let b = quality(
        &mut bin(&different),
        S,
        1025,
        Expected::Reference(&mut tx, 0),
        &RUN,
    )
    .unwrap();
    assert_eq!(
        (b.all.errors, b.fer.n, b.fer.errors, b.all.first),
        (1, 8, 0, Some(1024))
    );
    assert_eq!(b.bursts[&1], 1);
    assert_eq!(b.columns[0].errors, 1);
    assert!(quality(&mut rx, S, 65537, Expected::Reference(&mut tx, 0), &RUN).is_err());
    assert!(quality(&mut rx, S, 65536, Expected::Reference(&mut tx, 1), &RUN).is_err());
    assert!(quality(&mut rx, S, 512, Expected::Reference(&mut tx, 0), &STOP).is_err());
}

#[test]
fn non_byte_aligned_profile() {
    let v = pack(&[1, 0, 1, 1, 0, 1, 1, 0, 1, 1, 1, 0, 0, 1, 0, 1, 1, 0]);
    let r = profile(
        &mut bin(&v),
        Scope {
            at: 3,
            pitch: 5,
            fmt: RAW,
        },
        &RUN,
    )
    .unwrap();
    // Padding bits are physical zeros in this byte-oriented input.
    assert_eq!(r.n, 4);
    assert_eq!(
        r.cols.iter().map(|c| c.ones).collect::<Vec<_>>(),
        [3, 1, 3, 2, 0]
    );
    assert_eq!(r.cols[1].flips, 2);
    assert_eq!(r.overview, vec![0.6, 0.6, 0.6, 0.0]);
    assert!(r.cols[4].fixed());
}

use bitraster::{Alignment, Binary, BitFormat, BitOrder, FrameFile, Pattern};
use std::{io::Cursor, sync::atomic::AtomicBool};

#[test]
fn windows_match_an_independent_bit_vector() {
    let bytes = (0..193)
        .map(|v| ((v * 73 + 41) ^ (v >> 2)) as u8)
        .collect::<Vec<_>>();
    let mut input = Binary::new(Cursor::new(&bytes)).unwrap();
    for order in [BitOrder::Msb, BitOrder::Lsb] {
        for invert in [false, true] {
            let fmt = BitFormat { order, invert };
            let vector: Vec<_> = bytes
                .iter()
                .flat_map(|b| {
                    (0..8).map(move |i| {
                        ((b >> if order == BitOrder::Msb { 7 - i } else { i }) & 1)
                            ^ u8::from(invert)
                    })
                })
                .collect();
            for start in (0..vector.len()).step_by(17) {
                for count in [0, 1, 4, 7, 8, 9, 21, 137]
                    .into_iter()
                    .filter(|n| start + n <= vector.len())
                {
                    let got = input.read_bits(start as u64, count, fmt).unwrap();
                    let expected = vector[start..start + count]
                        .chunks(8)
                        .map(|s| {
                            s.iter()
                                .enumerate()
                                .fold(0, |v, (i, b)| v | (*b << (7 - i)))
                        })
                        .collect::<Vec<_>>();
                    assert_eq!(got, expected);
                }
            }
        }
    }
    assert!(input
        .read_bits(input.bit_len(), 1, BitFormat::default())
        .is_err());
    assert!(input.read_bits(u64::MAX, 1, BitFormat::default()).is_err());
}

#[test]
fn streamed_matches_are_overlapping_aligned_and_cancellable() {
    let mut data = vec![0u8; 32780];
    data[32767..32770].fill(255);
    let mut b = Binary::new(Cursor::new(data)).unwrap();
    let p = Pattern::from_binary("1111 1111 1111").unwrap();
    for (align, step) in [(Alignment::Byte, 8), (Alignment::Bit, 1)] {
        let mut hits = vec![];
        b.find_cancellable(&p, 3..b.bit_len(), Default::default(), align, None, |v| {
            hits.push(v);
            Ok(true)
        })
        .unwrap();
        assert_eq!(hits, (262136..=262148).step_by(step).collect::<Vec<_>>());
    }
    let cancelled = AtomicBool::new(true);
    assert_eq!(
        b.find_cancellable(
            &p,
            0..b.bit_len(),
            Default::default(),
            Alignment::Bit,
            Some(&cancelled),
            |_| panic!()
        )
        .unwrap_err()
        .kind(),
        std::io::ErrorKind::Interrupted
    );
    assert!(Pattern::from_hex("0x").is_err());
    assert!(Pattern::from_binary("21").is_err());
}

#[test]
fn rejects_bad_lengths_and_indexes_payloads() {
    let data = [2, 0, 0, 0, 9, 10, 1, 0, 0, 0, 13];
    let frames = FrameFile::new(Cursor::new(data)).unwrap();
    assert_eq!(frames.frame_count(), 2);
    let second = frames.frame(1).unwrap();
    assert_eq!((second.payload_offset(), second.bit_len), (10, 8));
    assert!(frames.frame(2).is_err());
    assert!(FrameFile::new(Cursor::new(&data[..10])).is_err());
    assert!(FrameFile::new(Cursor::new([0; 4])).is_err());
    assert!(FrameFile::new(Cursor::new([255; 4])).is_err());
}

#[test]
fn repeat_votes_find_telemetry_frames() {
    let mut b = Binary::new(Cursor::new(include_bytes!("../samples/telemetry.bin"))).unwrap();
    let period = b
        .detect_period_cancellable(0, 80..=160, 40, 32, 1, Default::default(), None)
        .unwrap()
        .unwrap();
    assert_eq!(period.pitch_bits, 128);
    assert_eq!(period.stable[31].index, 31);
}

use super::*;
use crate::block::{BELT, CONCRETE, POLE, SMELTER, STORAGE};
use crate::math::Rng;

fn entry(x: i32, y: i32, z: i32, block: crate::block::BlockId, setup: Vec<Setup>) -> Entry {
    Entry { off: IVec3::new(x, y, z), block, facing: 0, tier: 0, setup }
}

fn pasted(text: &str) -> Result<Blueprint, Bad> {
    Blueprint::from_text(text)
}

/// Two smelters with a belt between them, and a pole wired to both.
fn small() -> Blueprint {
    let mut entries = vec![
        entry(0, 0, 0, SMELTER, vec![]),
        entry(6, 0, 0, SMELTER, vec![Setup::Off]),
        entry(3, 0, 2, POLE, vec![Setup::Feed]),
    ];
    entries.extend((1..6).map(|x| entry(x, 0, 0, BELT, vec![])));
    for (a, b) in [(2, 0), (2, 1)] {
        let d = entries[b].off - entries[a].off;
        entries[a].setup.push(Setup::Wire(d));
        entries[b].setup.push(Setup::Wire(IVec3::new(-d.x, -d.y, -d.z)));
    }
    Blueprint::new("Two smelters".into(), IVec3::new(7, 1, 3), entries)
}

#[test]
fn text_reads_back_whatever_stands_around_it() {
    let bp = small();
    let text = bp.to_text();
    let back = pasted(&format!("look at this:\n```{text}```\nnice, right?")).unwrap();
    assert_eq!((back.id, &back.name, back.size, back.entries.len()), (bp.id, &bp.name, bp.size, 8));
    assert_eq!(back.to_text(), text, "the same blueprint is the same text");
    let off = |b: &Blueprint, e: &Entry| b.entries.iter().find(|x| x.off == e.off).cloned();
    for e in &bp.entries {
        assert_eq!(off(&back, e).map(|x| x.setup.len()), Some(e.setup.len()), "{e:?}");
    }
    let mut lib = super::super::Library::default();
    let other = Blueprint::new(String::new(), IVec3::new(1, 1, 1), vec![entry(0, 0, 0, STORAGE, vec![])]);
    let both = format!("{text} and {}", other.to_text());
    assert_eq!(lib.paste(&both, false), Ok(0));
    assert_eq!(lib.list.len(), 2, "both are taken");
    assert!(lib.list[1].name.is_empty());
    assert_eq!(lib.paste(&both, true), Ok(0));
    assert_eq!(
        (lib.list.len(), lib.list[1].name.as_str()),
        (2, "Storage Box ×1"),
        "what is asked for is kept under a name"
    );
}

#[test]
fn bad_text_says_what_is_wrong() {
    let text = small().to_text();
    assert_eq!(pasted("hello"), Err(Bad::NotOne));
    assert_eq!(pasted(""), Err(Bad::NotOne));
    assert_eq!(pasted(PREFIX), Err(Bad::Damaged));
    for cut in PREFIX.len()..text.len() {
        assert_eq!(pasted(&text[..cut]), Err(Bad::Damaged), "cut at {cut}");
    }
    // Every single mistyped character is noticed.
    for i in PREFIX.len()..text.len() {
        let mut t = text.clone().into_bytes();
        t[i] = if t[i] == b'A' { b'B' } else { b'A' };
        if t != text.as_bytes() {
            assert!(pasted(std::str::from_utf8(&t).unwrap()).map_or(true, |b| b == pasted(&text).unwrap()), "at {i}");
        }
    }
}

/// Text with a sound checksum around any bytes: what a stranger could make on purpose.
fn sealed(body: &[u8]) -> String {
    let sum = fnv1a(body) as u32;
    let bytes = [body, &sum.to_le_bytes()[..3]].concat();
    let mut out = String::from(PREFIX);
    for three in bytes.chunks(3) {
        let bits = three.iter().fold(0u32, |n, &b| n << 8 | u32::from(b)) << (8 * (3 - three.len()));
        (0..=three.len()).for_each(|k| out.push(DIGITS[(bits >> (18 - 6 * k)) as usize & 63] as char));
    }
    out
}

fn body(text: &str) -> Vec<u8> {
    let mut bits = (0u32, 0);
    let mut out = Vec::new();
    for c in text[PREFIX.len()..].bytes() {
        bits = (bits.0 << 6 | DIGITS.iter().position(|&d| d == c).unwrap() as u32, bits.1 + 6);
        if bits.1 >= 8 {
            bits.1 -= 8;
            out.push((bits.0 >> bits.1) as u8);
        }
    }
    out.truncate(out.len() - 3);
    out
}

#[test]
fn hostile_text_never_panics_and_never_breaks_a_limit() {
    let good = body(&small().to_text());
    assert_eq!(pasted(&sealed(&good)), pasted(&small().to_text()));
    let mut rng = Rng::new(11);
    let mut read = 0;
    for round in 0..60_000 {
        let mut bytes = good.clone();
        if round % 3 == 0 {
            bytes = (0..rng.below(80)).map(|_| rng.next_u32() as u8).collect();
            bytes.insert(0, VERSION);
        }
        for _ in 0..1 + rng.below(4) {
            let i = rng.below(bytes.len() as u32) as usize;
            bytes[i] = [rng.next_u32() as u8, 0, 127, 128, 255][rng.below(5) as usize];
        }
        let Ok(bp) = pasted(&sealed(&bytes)) else { continue };
        read += 1;
        assert!(bp.entries.len() <= MAX_ENTRIES && !bp.entries.is_empty());
        assert!(bp.size.x.max(bp.size.y).max(bp.size.z) <= MAX_SPAN && bp.name.chars().count() <= MAX_NAME);
        let mut seen = Vec::new();
        for e in &bp.entries {
            assert!(inside(e.off, bp.size) && !seen.contains(&e.off), "{e:?}");
            assert!(e.ghost_at(IVec3::ZERO).item().places().is_some(), "{e:?} can be built");
            seen.push(e.off);
        }
        assert_eq!(pasted(&bp.to_text()).map(|b| b.id), Ok(bp.id));
        bp.title();
        bp.plan();
    }
    assert!(read > 500, "the fuzzing gets past the checks: {read}");
}

/// A short text cannot ask for more pieces than a blueprint holds.
#[test]
fn a_few_bytes_cannot_make_a_huge_blueprint() {
    let floor: Vec<Entry> = (0..40).flat_map(|x| (0..40).map(move |z| entry(x, 0, z, CONCRETE, vec![]))).collect();
    let bp = Blueprint::new(String::new(), IVec3::new(40, 1, 40), floor);
    let text = bp.to_text();
    assert!(text.len() < 40, "{} characters for 1,600 blocks", text.len());
    assert_eq!(pasted(&text).unwrap().entries.len(), 1600);
    let mut bytes = body(&text);
    let n = bytes.len();
    assert_eq!(&bytes[n - 4..], &[1, 190, 12, 0], "a step of one, 1,599 times; no wires");
    bytes[n - 2] = 127;
    assert_eq!(pasted(&sealed(&bytes)), Err(Bad::Unknown));
}

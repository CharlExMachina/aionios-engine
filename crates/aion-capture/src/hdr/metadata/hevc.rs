use super::{Fault, Light, Tag};
use anyhow::{Context, Result, ensure};
use std::{borrow::Cow, ops::RangeInclusive};

const PREFIX_SEI: u8 = 39;
const VCL: u8 = 32;
const IRAP: RangeInclusive<u8> = 16..=23;
const CONFIG_HEADER: usize = 23;

#[derive(Debug)]
pub(super) struct Unit {
    pub(super) bytes: Option<Vec<u8>>,
    pub(super) faults: Vec<Fault>,
    pub(super) irap: bool,
}

#[derive(Debug)]
pub(super) struct Config {
    pub(super) bytes: Option<Vec<u8>>,
    pub(super) faults: Vec<Fault>,
    pub(super) length: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Message {
    kind: u32,
    payload: Vec<u8>,
}

enum Edit {
    Keep,
    Drop,
    Put(Vec<u8>),
}

impl Edit {
    fn apply(self, nal: &[u8]) -> Option<Cow<'_, [u8]>> {
        match self {
            Edit::Keep => Some(nal.into()),
            Edit::Drop => None,
            Edit::Put(bytes) => Some(bytes.into()),
        }
    }
}

fn kind(nal: &[u8]) -> u8 {
    nal[0] >> 1 & 63
}

fn check(nal: &[u8]) -> Result<()> {
    ensure!(
        nal.len() >= 2 && nal[0] & 0x81 == 0 && nal[1] >> 3 == 0 && nal[1] & 7 != 0,
        "NAL unit header is malformed or outside the base layer"
    );
    Ok(())
}

fn split(data: &[u8], length: usize) -> Result<Vec<&[u8]>> {
    let mut nals = Vec::new();
    let mut rest = data;
    while !rest.is_empty() {
        ensure!(rest.len() >= length, "truncated NAL unit length");
        let (size, tail) = rest.split_at(length);
        let size = size.iter().fold(0, |n, &b| n << 8 | usize::from(b));
        ensure!(
            size <= tail.len(),
            "NAL unit of {size} bytes overruns its sample"
        );
        let (nal, tail) = tail.split_at(size);
        check(nal)?;
        nals.push(nal);
        rest = tail;
    }
    Ok(nals)
}

fn join(nals: &[Cow<'_, [u8]>], length: usize) -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(nals.iter().map(|n| n.len() + length).sum());
    for nal in nals {
        let size = u32::try_from(nal.len())?;
        ensure!(
            length == 4 || size >> (8 * length) == 0,
            "NAL unit of {size} bytes exceeds its {length}-byte length field"
        );
        out.extend_from_slice(&size.to_be_bytes()[4 - length..]);
        out.extend_from_slice(nal);
    }
    Ok(out)
}

fn unescape(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    let mut zeros = 0;
    for &byte in data {
        if zeros >= 2 && byte == 3 {
            zeros = 0;
            continue;
        }
        zeros = if byte == 0 { zeros + 1 } else { 0 };
        out.push(byte);
    }
    out
}

fn escape(rbsp: &[u8], out: &mut Vec<u8>) {
    let mut zeros = 0;
    for &byte in rbsp {
        if zeros >= 2 && byte <= 3 {
            out.push(3);
            zeros = 0;
        }
        zeros = if byte == 0 { zeros + 1 } else { 0 };
        out.push(byte);
    }
}

fn number(rbsp: &[u8], at: &mut usize) -> Result<u32> {
    let mut value = 0u32;
    loop {
        let byte = *rbsp.get(*at).context("truncated SEI message header")?;
        *at += 1;
        value = value
            .checked_add(u32::from(byte))
            .context("SEI message header overflows")?;
        if byte != 0xFF {
            return Ok(value);
        }
    }
}

fn messages(nal: &[u8]) -> Result<Vec<Message>> {
    let rbsp = unescape(&nal[2..]);
    let mut at = 0;
    let mut out = Vec::new();
    while rbsp.get(at..) != Some(&[0x80][..]) {
        let kind = number(&rbsp, &mut at)?;
        let size = number(&rbsp, &mut at)? as usize;
        let payload = rbsp
            .get(at..at + size)
            .context("SEI payload overruns its NAL unit")?;
        out.push(Message {
            kind,
            payload: payload.to_vec(),
        });
        at += size;
    }
    ensure!(!out.is_empty(), "SEI NAL unit holds no message");
    Ok(out)
}

fn encode(header: [u8; 2], messages: &[Message]) -> Vec<u8> {
    let mut rbsp = Vec::new();
    for message in messages {
        for value in [message.kind, message.payload.len() as u32] {
            rbsp.extend(std::iter::repeat_n(0xFF, (value / 255) as usize));
            rbsp.push((value % 255) as u8);
        }
        rbsp.extend_from_slice(&message.payload);
    }
    rbsp.push(0x80);
    let mut nal = header.to_vec();
    escape(&rbsp, &mut nal);
    nal
}

fn tag(kind: u32) -> Option<Tag> {
    Tag::ALL.into_iter().find(|t| t.sei() == kind)
}

fn fix(nal: &[u8], light: &Light, faults: &mut Vec<Fault>) -> Result<(Edit, Vec<Tag>)> {
    let mut messages = messages(nal)?;
    let mut seen = Vec::new();
    let mut stale = false;
    for message in &mut messages {
        let Some(tag) = tag(message.kind) else {
            continue;
        };
        seen.push(tag);
        let want = light.payload(tag);
        if message.payload != want {
            let found = std::mem::replace(&mut message.payload, want.to_vec());
            faults.push(Fault::Stale(tag, found));
            stale = true;
        }
    }
    let edit = if stale {
        Edit::Put(encode([nal[0], nal[1]], &messages))
    } else {
        Edit::Keep
    };
    Ok((edit, seen))
}

fn bare(nal: &[u8]) -> Result<Edit> {
    let all = messages(nal)?;
    let count = all.len();
    let kept: Vec<Message> = all.into_iter().filter(|m| tag(m.kind).is_none()).collect();
    Ok(match kept.len() {
        n if n == count => Edit::Keep,
        0 => Edit::Drop,
        _ => Edit::Put(encode([nal[0], nal[1]], &kept)),
    })
}

pub(super) fn stamp(data: &[u8], length: usize, light: &Light) -> Result<Unit> {
    let nals = split(data, length)?;
    let first = nals
        .iter()
        .position(|n| kind(n) < VCL)
        .context("access unit holds no coded slice")?;
    let irap = IRAP.contains(&kind(nals[first]));
    let mut faults = Vec::new();
    let mut seen = Vec::new();
    let mut out = Vec::with_capacity(nals.len() + 1);
    for (i, &nal) in nals.iter().enumerate() {
        if i == first && irap {
            let absent: Vec<Tag> = Tag::ALL.into_iter().filter(|t| !seen.contains(t)).collect();
            if !absent.is_empty() {
                let messages: Vec<Message> = absent
                    .iter()
                    .map(|&t| Message {
                        kind: t.sei(),
                        payload: light.payload(t).to_vec(),
                    })
                    .collect();
                out.push(Cow::Owned(encode([PREFIX_SEI << 1, nal[1]], &messages)));
                faults.extend(absent.into_iter().map(Fault::Absent));
            }
        }
        if kind(nal) == PREFIX_SEI {
            let (edit, tags) = fix(nal, light, &mut faults)?;
            seen.extend(tags);
            out.extend(edit.apply(nal));
        } else {
            out.push(Cow::Borrowed(nal));
        }
    }
    let bytes = if faults.is_empty() {
        None
    } else {
        Some(join(&out, length)?)
    };
    Ok(Unit {
        bytes,
        faults,
        irap,
    })
}

pub(super) fn strip(data: &[u8], length: usize) -> Result<Vec<u8>> {
    let mut kept = Vec::new();
    for nal in split(data, length)? {
        let edit = if kind(nal) == PREFIX_SEI {
            bare(nal)?
        } else {
            Edit::Keep
        };
        kept.extend(edit.apply(nal));
    }
    join(&kept, 4)
}

fn arrays(hvcc: &[u8], mut edit: impl FnMut(&[u8]) -> Result<Edit>) -> Result<Vec<u8>> {
    ensure!(
        hvcc.len() >= CONFIG_HEADER && hvcc[0] == 1,
        "hvcC is not configuration version 1"
    );
    let mut out = hvcc[..CONFIG_HEADER].to_vec();
    let mut rest = &hvcc[CONFIG_HEADER..];
    for _ in 0..hvcc[CONFIG_HEADER - 1] {
        let (&[head, high, low], tail) = rest
            .split_first_chunk::<3>()
            .context("truncated hvcC array")?;
        rest = tail;
        let mut kept = Vec::new();
        let mut count = 0u16;
        for _ in 0..u16::from_be_bytes([high, low]) {
            let (&size, tail) = rest
                .split_first_chunk::<2>()
                .context("truncated hvcC NAL unit length")?;
            let size = usize::from(u16::from_be_bytes(size));
            ensure!(tail.len() >= size, "truncated hvcC NAL unit");
            let (nal, tail) = tail.split_at(size);
            rest = tail;
            check(nal)?;
            ensure!(
                kind(nal) == head & 63,
                "hvcC array of NAL unit type {} holds type {}",
                head & 63,
                kind(nal)
            );
            if let Some(nal) = edit(nal)?.apply(nal) {
                let size = u16::try_from(nal.len()).context("hvcC NAL unit exceeds 65535 bytes")?;
                kept.extend_from_slice(&size.to_be_bytes());
                kept.extend_from_slice(&nal);
                count += 1;
            }
        }
        out.push(head);
        out.extend_from_slice(&count.to_be_bytes());
        out.extend(kept);
    }
    ensure!(rest.is_empty(), "trailing bytes after the hvcC arrays");
    Ok(out)
}

pub(super) fn config(hvcc: &[u8], light: &Light) -> Result<Config> {
    let mut faults = Vec::new();
    let out = arrays(hvcc, |nal| {
        if kind(nal) == PREFIX_SEI {
            Ok(fix(nal, light, &mut faults)?.0)
        } else {
            Ok(Edit::Keep)
        }
    })?;
    let length = usize::from(hvcc[21] & 3) + 1;
    ensure!(length != 3, "hvcC declares 3-byte NAL unit lengths");
    Ok(Config {
        bytes: (!faults.is_empty()).then_some(out),
        faults,
        length,
    })
}

pub(super) fn strip_config(hvcc: &[u8]) -> Result<Vec<u8>> {
    arrays(hvcc, |nal| {
        if kind(nal) == PREFIX_SEI {
            bare(nal)
        } else {
            Ok(Edit::Keep)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::super::tests::{AUD, CLL_873_214, CRA, IDR, TRAIL, X265_CLL, X265_MDCV, hex, info};
    use super::*;

    fn unit(nals: &[Vec<u8>], length: usize) -> Vec<u8> {
        let nals: Vec<Cow<'_, [u8]>> = nals.iter().map(|n| Cow::Borrowed(&n[..])).collect();
        join(&nals, length).unwrap()
    }

    fn light(max_cll: u32, max_fall: u32) -> Light {
        Light::new(max_cll, max_fall).unwrap()
    }

    fn hvcc(arrays: &[(u8, Vec<Vec<u8>>)], length_bits: u8) -> Vec<u8> {
        let mut out = vec![
            1, 1, 0x60, 0, 0, 0, 0x90, 0, 0, 0, 0, 0, 0x5d, 0xf0, 0, 0xfc, 0xfd,
        ];
        out.extend([0xfa, 0xfa, 0, 0, 0x0c | length_bits, arrays.len() as u8]);
        for (kind, nals) in arrays {
            out.push(0x80 | kind);
            out.extend((nals.len() as u16).to_be_bytes());
            for nal in nals {
                out.extend((nal.len() as u16).to_be_bytes());
                out.extend(nal);
            }
        }
        out
    }

    #[test]
    fn x265_light_messages_round_trip_byte_for_byte() {
        let target = light(0, 0);
        for (text, tag) in [(X265_CLL, Tag::Content), (X265_MDCV, Tag::Mastering)] {
            let nal = hex(text);
            let parsed = messages(&nal).unwrap();
            assert_eq!(
                parsed,
                [Message {
                    kind: tag.sei(),
                    payload: target.payload(tag).to_vec()
                }]
            );
            assert_eq!(encode([0x4e, 0x01], &parsed), nal);
        }
    }

    #[test]
    fn escaping_inserts_and_removes_emulation_prevention_bytes() {
        let message = Message {
            kind: 144,
            payload: vec![0x01, 0x00, 0x00, 0x03],
        };
        let nal = encode([0x4e, 0x01], std::slice::from_ref(&message));
        assert_eq!(nal, hex("4e019004010000030380"));
        assert_eq!(messages(&nal).unwrap(), [message]);
        let long = Message {
            kind: 300,
            payload: vec![7; 510],
        };
        let nal = encode([0x4e, 0x01], std::slice::from_ref(&long));
        assert_eq!(&nal[2..6], [0xff, 45, 0xff, 0xff]);
        assert_eq!(messages(&nal).unwrap(), [long]);
    }

    #[test]
    fn stale_content_light_is_replaced_in_place() {
        let au = unit(&[hex(X265_CLL), hex(X265_MDCV), info(), hex(IDR)], 4);
        let stamped = stamp(&au, 4, &light(873, 214)).unwrap();
        assert!(stamped.irap);
        assert_eq!(stamped.faults, [Fault::Stale(Tag::Content, vec![0; 4])]);
        let expected = unit(&[hex(CLL_873_214), hex(X265_MDCV), info(), hex(IDR)], 4);
        assert_eq!(stamped.bytes, Some(expected.clone()));
        let again = stamp(&expected, 4, &light(873, 214)).unwrap();
        assert!(again.bytes.is_none() && again.faults.is_empty());
        assert_eq!(strip(&au, 4).unwrap(), strip(&expected, 4).unwrap());
    }

    #[test]
    fn irap_pictures_without_light_gain_one_prefix_sei_after_the_delimiter() {
        let au = unit(&[hex(AUD), hex(CRA)], 2);
        let stamped = stamp(&au, 2, &light(873, 214)).unwrap();
        assert_eq!(
            stamped.faults,
            [Fault::Absent(Tag::Mastering), Fault::Absent(Tag::Content)]
        );
        let bytes = stamped.bytes.unwrap();
        let nals = split(&bytes, 2).unwrap();
        assert_eq!(nals.len(), 3);
        assert_eq!((nals[0], nals[2]), (&hex(AUD)[..], &hex(CRA)[..]));
        assert_eq!(&nals[1][..2], [0x4e, 0x01]);
        let target = light(873, 214);
        assert_eq!(
            messages(nals[1]).unwrap(),
            Tag::ALL.map(|t| Message {
                kind: t.sei(),
                payload: target.payload(t).to_vec()
            })
        );
        let again = stamp(&bytes, 2, &target).unwrap();
        assert!(again.bytes.is_none() && again.faults.is_empty());
    }

    #[test]
    fn non_irap_pictures_change_only_when_they_carry_stale_light() {
        let target = light(873, 214);
        let plain = stamp(&unit(&[hex(TRAIL)], 4), 4, &target).unwrap();
        assert!(!plain.irap && plain.bytes.is_none() && plain.faults.is_empty());
        let stale = stamp(&unit(&[hex(X265_CLL), hex(TRAIL)], 4), 4, &target).unwrap();
        assert_eq!(stale.faults, [Fault::Stale(Tag::Content, vec![0; 4])]);
        assert_eq!(stale.bytes, Some(unit(&[hex(CLL_873_214), hex(TRAIL)], 4)));
    }

    #[test]
    fn light_after_the_first_slice_does_not_count_for_the_irap_picture() {
        let au = unit(&[hex(IDR), hex(CLL_873_214), hex(X265_MDCV)], 4);
        let stamped = stamp(&au, 4, &light(873, 214)).unwrap();
        assert_eq!(
            stamped.faults,
            [Fault::Absent(Tag::Mastering), Fault::Absent(Tag::Content)]
        );
        assert_eq!(split(&stamped.bytes.unwrap(), 4).unwrap().len(), 4);
    }

    #[test]
    fn mixed_sei_keeps_other_messages_and_suffix_sei_is_left_alone() {
        let target = light(873, 214);
        let mixed = encode(
            [0x4e, 0x01],
            &[
                Message {
                    kind: 5,
                    payload: vec![9; 17],
                },
                Message {
                    kind: 144,
                    payload: vec![0, 1, 0, 1],
                },
            ],
        );
        let suffix = {
            let mut nal = hex(X265_CLL);
            nal[0] = 40 << 1;
            nal
        };
        let au = unit(&[mixed, hex(X265_MDCV), hex(IDR), suffix.clone()], 4);
        let stamped = stamp(&au, 4, &target).unwrap();
        assert_eq!(
            stamped.faults,
            [Fault::Stale(Tag::Content, vec![0, 1, 0, 1])]
        );
        let nals_bytes = stamped.bytes.unwrap();
        let nals = split(&nals_bytes, 4).unwrap();
        assert_eq!(
            messages(nals[0]).unwrap(),
            [
                Message {
                    kind: 5,
                    payload: vec![9; 17]
                },
                Message {
                    kind: 144,
                    payload: target.content.to_vec()
                }
            ]
        );
        assert_eq!(nals[3], &suffix[..]);
    }

    #[test]
    fn damaged_units_are_rejected() {
        let target = light(873, 214);
        let cases = [
            (vec![0, 0, 0, 9, 0x28, 0x01], "overruns its sample"),
            (vec![0, 0, 0], "truncated NAL unit length"),
            (unit(&[vec![0x28]], 4), "outside the base layer"),
            (unit(&[hex("a801ff")], 4), "outside the base layer"),
            (unit(&[hex("2901ff")], 4), "outside the base layer"),
            (unit(&[hex("2800ff")], 4), "outside the base layer"),
            (
                unit(&[hex("4e01900900"), hex(IDR)], 4),
                "overruns its NAL unit",
            ),
            (
                unit(&[hex("4e0190040000000000"), hex(IDR)], 4),
                "truncated SEI",
            ),
            (
                unit(&[hex("4e019004036900d68000"), hex(IDR)], 4),
                "truncated SEI",
            ),
            (unit(&[hex("4e0180"), hex(IDR)], 4), "holds no message"),
            (unit(&[hex(X265_CLL), hex(AUD)], 4), "no coded slice"),
        ];
        for (au, reason) in cases {
            let error = format!("{:#}", stamp(&au, 4, &target).unwrap_err());
            assert!(error.contains(reason), "{error} lacks {reason}");
        }
    }

    #[test]
    fn hvcc_sei_arrays_are_rewritten_and_validated() {
        let target = light(873, 214);
        let record = hvcc(
            &[
                (32, vec![hex("40010c01ffff")]),
                (39, vec![hex(X265_CLL), hex(X265_MDCV), info()]),
            ],
            3,
        );
        let config = config(&record, &target).unwrap();
        assert_eq!(config.length, 4);
        assert_eq!(config.faults, [Fault::Stale(Tag::Content, vec![0; 4])]);
        let fixed = config.bytes.unwrap();
        assert_eq!(
            fixed,
            hvcc(
                &[
                    (32, vec![hex("40010c01ffff")]),
                    (39, vec![hex(CLL_873_214), hex(X265_MDCV), info()]),
                ],
                3,
            )
        );
        let again = super::config(&fixed, &target).unwrap();
        assert!(again.bytes.is_none() && again.faults.is_empty());
        assert_eq!(
            strip_config(&record).unwrap(),
            strip_config(&fixed).unwrap()
        );
        assert_eq!(
            strip_config(&record).unwrap(),
            hvcc(&[(32, vec![hex("40010c01ffff")]), (39, vec![info()])], 3)
        );
        assert_eq!(super::config(&hvcc(&[], 1), &target).unwrap().length, 2);
    }

    #[test]
    fn malformed_hvcc_records_are_rejected() {
        let target = light(873, 214);
        let mut version = hvcc(&[], 3);
        version[0] = 0;
        let mut trailing = hvcc(&[], 3);
        trailing.push(0);
        let mut short = hvcc(&[(39, vec![hex(X265_CLL)])], 3);
        short.pop();
        let cases = [
            (version, "configuration version 1"),
            (trailing, "trailing bytes"),
            (short, "truncated hvcC NAL unit"),
            (hvcc(&[], 2), "3-byte NAL unit lengths"),
            (hvcc(&[(32, vec![hex(X265_CLL)])], 3), "holds type 39"),
        ];
        for (record, reason) in cases {
            let error = format!("{:#}", config(&record, &target).unwrap_err());
            assert!(error.contains(reason), "{error} lacks {reason}");
        }
    }
}

use anyhow::{Context, Result, bail, ensure};
use mp4::{Kind, Layout, Movie, Node};
use std::{
    fmt,
    fs::{self, File},
    io::{BufWriter, Write},
    path::{Path, PathBuf},
};

mod hevc;
mod mp4;

const LIGHT_BOXES: [&Kind; 4] = [b"mdcv", b"clli", b"SmDm", b"CoLL"];
const SHOWN: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tag {
    Mastering,
    Content,
}

impl Tag {
    const ALL: [Tag; 2] = [Tag::Mastering, Tag::Content];

    fn sei(self) -> u32 {
        match self {
            Tag::Mastering => 137,
            Tag::Content => 144,
        }
    }

    fn kind(self) -> &'static Kind {
        match self {
            Tag::Mastering => b"mdcv",
            Tag::Content => b"clli",
        }
    }

    fn name(self) -> &'static str {
        match self {
            Tag::Mastering => "mastering display colour volume",
            Tag::Content => "content light level",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Light {
    mastering: [u8; 24],
    content: [u8; 4],
}

impl Light {
    fn new(max_cll: u32, max_fall: u32) -> Result<Self> {
        let fit = |name: &str, value: u32| {
            u16::try_from(value)
                .map(u16::to_be_bytes)
                .with_context(|| format!("{name} {value} cd/m² does not fit 16 bits"))
        };
        let [a, b] = fit("MaxCLL", max_cll)?;
        let [c, d] = fit("MaxFALL", max_fall)?;
        Ok(Self {
            mastering: mastering(super::MASTER)?,
            content: [a, b, c, d],
        })
    }

    fn payload(&self, tag: Tag) -> &[u8] {
        match tag {
            Tag::Mastering => &self.mastering,
            Tag::Content => &self.content,
        }
    }
}

fn mastering(text: &str) -> Result<[u8; 24]> {
    let mut out = Vec::with_capacity(24);
    let mut rest = text;
    for label in ["G", "B", "R", "WP", "L"] {
        let (pair, tail) = rest
            .strip_prefix(label)
            .and_then(|r| r.strip_prefix('('))
            .and_then(|r| r.split_once(')'))
            .with_context(|| format!("mastering display {text} lacks {label}(…)"))?;
        let (a, b) = pair
            .split_once(',')
            .context("mastering value needs two numbers")?;
        for value in [a, b] {
            if label == "L" {
                out.extend(value.parse::<u32>()?.to_be_bytes());
            } else {
                out.extend(value.parse::<u16>()?.to_be_bytes());
            }
        }
        rest = tail;
    }
    ensure!(
        rest.is_empty(),
        "mastering display {text} has trailing text"
    );
    out.try_into()
        .map_err(|_| anyhow::anyhow!("mastering display {text} is not 24 bytes"))
}

fn describe(tag: Tag, payload: &[u8]) -> String {
    let short = |i: usize| u16::from_be_bytes([payload[i], payload[i + 1]]);
    match (tag, payload.len()) {
        (Tag::Content, 4) => format!("MaxCLL {} / MaxFALL {}", short(0), short(2)),
        (Tag::Mastering, 24) => format!(
            "G({},{})B({},{})R({},{})WP({},{})L({},{})",
            short(0),
            short(2),
            short(4),
            short(6),
            short(8),
            short(10),
            short(12),
            short(14),
            mp4::u32_at(payload, 16),
            mp4::u32_at(payload, 20)
        ),
        (_, n) => format!("of {n} bytes"),
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Fault {
    Absent(Tag),
    Stale(Tag, Vec<u8>),
    Repeated(Tag),
    Foreign(Kind),
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Fault::Absent(tag) => write!(f, "lacks {}", tag.name()),
            Fault::Stale(tag, payload) => {
                write!(f, "carries {} {}", tag.name(), describe(*tag, payload))
            }
            Fault::Repeated(tag) => write!(f, "repeats {}", tag.name()),
            Fault::Foreign(kind) => write!(f, "carries a {} box", kind.escape_ascii()),
        }
    }
}

struct Audit {
    entry: Option<Node>,
    length: usize,
    sizes: Vec<u32>,
    faults: Vec<(String, Fault)>,
}

pub fn stamp(path: &Path, max_cll: u32, max_fall: u32) -> Result<()> {
    let light = Light::new(max_cll, max_fall)?;
    let movie = Movie::open(path)?;
    let audit = audit(&movie, &light)?;
    if audit.faults.is_empty() {
        return Ok(());
    }
    let staged = staging(path)?;
    let result =
        write(&movie, &audit, &light, &staged).and_then(|()| check(&movie, &staged, &light));
    drop(movie);
    match result {
        Ok(()) => {
            fs::rename(&staged, path).with_context(|| format!("publish stamped {}", path.display()))
        }
        Err(error) => {
            let _ = fs::remove_file(&staged);
            Err(error.context(format!("stamp HDR metadata into {}", path.display())))
        }
    }
}

pub fn verify(path: &Path, max_cll: u32, max_fall: u32) -> Result<()> {
    let light = Light::new(max_cll, max_fall)?;
    Movie::open(path)
        .and_then(|movie| audit(&movie, &light))
        .and_then(|audit| report(&audit.faults, &light))
        .with_context(|| format!("verify HDR metadata of {}", path.display()))
}

fn staging(path: &Path) -> Result<PathBuf> {
    let mut name = path
        .file_name()
        .context("movie path has no file name")?
        .to_owned();
    name.push(".stamp");
    Ok(path.with_file_name(name))
}

fn audit(movie: &Movie, light: &Light) -> Result<Audit> {
    let entry = movie.entry()?;
    let config = hevc::config(&entry.only(b"hvcC")?.head, light)?;
    let mut faults: Vec<(String, Fault)> = config
        .faults
        .into_iter()
        .map(|f| ("hvcC".to_owned(), f))
        .collect();
    faults.extend(
        boxes(entry, light)
            .into_iter()
            .map(|f| ("sample entry".to_owned(), f)),
    );
    let entry = if faults.is_empty() {
        None
    } else {
        Some(rebuild_entry(entry, config.bytes, light)?)
    };
    let places = movie.tracks[movie.video].places();
    ensure!(!places.is_empty(), "video track holds no samples");
    let mut sizes = Vec::with_capacity(places.len());
    let mut data = Vec::new();
    for (i, &(at, size)) in places.iter().enumerate() {
        movie.load(at, size, &mut data)?;
        let unit = hevc::stamp(&data, config.length, light)
            .with_context(|| format!("video sample {i}"))?;
        ensure!(i > 0 || unit.irap, "video sample 0 is not an IRAP picture");
        sizes.push(match &unit.bytes {
            Some(bytes) => u32::try_from(bytes.len())?,
            None => size,
        });
        let at = format!("video sample {i}");
        faults.extend(unit.faults.into_iter().map(|f| (at.clone(), f)));
    }
    Ok(Audit {
        entry,
        length: config.length,
        sizes,
        faults,
    })
}

fn boxes(entry: &Node, light: &Light) -> Vec<Fault> {
    let mut faults = Vec::new();
    for tag in Tag::ALL {
        let found: Vec<&Node> = entry
            .children()
            .iter()
            .filter(|c| &c.kind == tag.kind())
            .collect();
        match found.as_slice() {
            [] => faults.push(Fault::Absent(tag)),
            [one] if one.head == light.payload(tag) => {}
            [one] => faults.push(Fault::Stale(tag, one.head.clone())),
            _ => faults.push(Fault::Repeated(tag)),
        }
    }
    faults.extend(
        entry
            .children()
            .iter()
            .filter(|c| matches!(&c.kind, b"SmDm" | b"CoLL"))
            .map(|c| Fault::Foreign(c.kind)),
    );
    faults
}

fn rebuild_entry(entry: &Node, hvcc: Option<Vec<u8>>, light: &Light) -> Result<Node> {
    let mut kept = Vec::new();
    let mut at = None;
    for child in entry.children() {
        if LIGHT_BOXES.contains(&&child.kind) {
            at.get_or_insert(kept.len());
        } else if let (b"hvcC", Some(bytes)) = (&child.kind, &hvcc) {
            kept.push(Node::leaf(*b"hvcC", bytes.clone()));
        } else {
            kept.push(child.clone());
        }
    }
    let after = |kind: &Kind| kept.iter().rposition(|c| &c.kind == kind).map(|i| i + 1);
    let at = at
        .or_else(|| after(b"colr"))
        .or_else(|| after(b"hvcC"))
        .context("hvc1 sample entry lacks hvcC")?;
    kept.splice(
        at..at,
        [Tag::Content, Tag::Mastering].map(|t| Node::leaf(*t.kind(), light.payload(t).to_vec())),
    );
    Ok(Node {
        kind: entry.kind,
        head: entry.head.clone(),
        children: Some(kept),
    })
}

fn report(faults: &[(String, Fault)], light: &Light) -> Result<()> {
    if faults.is_empty() {
        return Ok(());
    }
    let shown: Vec<String> = faults
        .iter()
        .take(SHOWN)
        .map(|(at, fault)| format!("{at} {fault}"))
        .collect();
    bail!(
        "HDR metadata disagrees with {} and mastering {} in {} places: {}{}",
        describe(Tag::Content, &light.content),
        describe(Tag::Mastering, &light.mastering),
        faults.len(),
        shown.join("; "),
        if faults.len() > SHOWN { "; …" } else { "" }
    )
}

fn rebuild_moov(
    movie: &Movie,
    audit: &Audit,
    wide: &[bool],
    offsets: Option<&[Vec<u64>]>,
) -> Result<Node> {
    let mut moov = movie.moov.clone();
    for (t, trak) in mp4::traks_mut(&mut moov)?.enumerate() {
        let stbl = mp4::stbl_mut(trak)?;
        let chunks = offsets.map_or(&movie.tracks[t].chunks, |o| &o[t]);
        let table = stbl
            .children_mut()?
            .iter_mut()
            .find(|c| matches!(&c.kind, b"stco" | b"co64"))
            .context("track lacks chunk offsets")?;
        *table = mp4::offsets_box(chunks, wide[t])?;
        if t == movie.video {
            *stbl.only_mut(b"stsz")? = mp4::sizes_box(&audit.sizes);
            if let Some(entry) = &audit.entry {
                stbl.only_mut(b"stsd")?.children_mut()?[0] = entry.clone();
            }
        }
    }
    Ok(moov)
}

fn widths(
    mut wide: Vec<bool>,
    mut layout: impl FnMut(&[bool]) -> Result<Layout>,
) -> Result<(Vec<bool>, Layout)> {
    loop {
        let placed = layout(&wide)?;
        let grown: Vec<bool> = wide
            .iter()
            .zip(&placed.offsets)
            .map(|(&w, o)| w || o.iter().any(|&x| x > u64::from(u32::MAX)))
            .collect();
        if grown == wide {
            return Ok((wide, placed));
        }
        wide = grown;
    }
}

fn write(movie: &Movie, audit: &Audit, light: &Light, staged: &Path) -> Result<()> {
    let (wide, layout) = widths(movie.tracks.iter().map(|t| t.wide).collect(), |wide| {
        movie.layout(&audit.sizes, rebuild_moov(movie, audit, wide, None)?.len())
    })?;
    let moov = rebuild_moov(movie, audit, &wide, Some(&layout.offsets))?.encode();
    let file = File::create(staged).with_context(|| format!("create {}", staged.display()))?;
    let mut out = BufWriter::with_capacity(1 << 20, file);
    let mut data = Vec::new();
    for (i, top) in movie.top.iter().enumerate() {
        match &top.kind {
            b"moov" => out.write_all(&moov)?,
            b"mdat" => {
                out.write_all(&mp4::header(b"mdat", layout.sizes[i]))?;
                let mut cursor = top.start + top.header;
                for span in movie.spans.iter().filter(|s| s.top == i) {
                    movie.copy(cursor, span.offset - cursor, &mut out)?;
                    if span.track == movie.video {
                        let track = &movie.tracks[span.track];
                        let mut at = span.offset;
                        for sample in track.samples(span.chunk) {
                            movie.load(at, track.sizes[sample], &mut data)?;
                            let unit = hevc::stamp(&data, audit.length, light)?;
                            out.write_all(unit.bytes.as_deref().unwrap_or(&data))?;
                            at += u64::from(track.sizes[sample]);
                        }
                    } else {
                        movie.copy(span.offset, span.len, &mut out)?;
                    }
                    cursor = span.offset + span.len;
                }
                movie.copy(cursor, top.start + top.size - cursor, &mut out)?;
            }
            _ => movie.copy(top.start, top.size, &mut out)?,
        }
    }
    out.into_inner()
        .map_err(|e| e.into_error())?
        .sync_all()
        .with_context(|| format!("flush {}", staged.display()))
}

fn skeleton(movie: &Movie) -> Result<Vec<u8>> {
    let mut moov = movie.moov.clone();
    for (t, trak) in mp4::traks_mut(&mut moov)?.enumerate() {
        let stbl = mp4::stbl_mut(trak)?;
        let video = t == movie.video;
        stbl.children_mut()?
            .retain(|c| !matches!(&c.kind, b"stco" | b"co64") && !(video && &c.kind == b"stsz"));
        if video {
            let entry = &mut stbl.only_mut(b"stsd")?.children_mut()?[0];
            entry
                .children_mut()?
                .retain(|c| !LIGHT_BOXES.contains(&&c.kind));
            let config = entry.only_mut(b"hvcC")?;
            config.head = hevc::strip_config(&config.head)?;
        }
    }
    Ok(moov.encode())
}

fn check(source: &Movie, staged: &Path, light: &Light) -> Result<()> {
    let copy = Movie::open(staged)?;
    let audit = audit(&copy, light)?;
    report(&audit.faults, light)?;
    ensure!(
        skeleton(source)? == skeleton(&copy)?,
        "stamping changed boxes beyond light metadata, sample sizes and chunk offsets"
    );
    ensure!(
        source
            .top
            .iter()
            .map(|t| t.kind)
            .eq(copy.top.iter().map(|t| t.kind)),
        "stamping reordered the top-level boxes"
    );
    for (a, b) in source.top.iter().zip(&copy.top) {
        if !matches!(&a.kind, b"moov" | b"mdat") {
            ensure!(
                a.size == b.size && source.same(a.start, &copy, b.start, a.size)?,
                "stamping changed the top-level {} box",
                a.kind.escape_ascii()
            );
        }
    }
    let (mut mine, mut theirs) = (Vec::new(), Vec::new());
    for (t, (a, b)) in source.tracks.iter().zip(&copy.tracks).enumerate() {
        let (from, to) = (a.places(), b.places());
        ensure!(
            from.len() == to.len(),
            "stamping changed the sample count of track {t}"
        );
        for (s, (&(at, size), &(bt, bsize))) in from.iter().zip(&to).enumerate() {
            let kept = if t == source.video {
                source.load(at, size, &mut mine)?;
                copy.load(bt, bsize, &mut theirs)?;
                hevc::strip(&mine, audit.length)? == hevc::strip(&theirs, audit.length)?
            } else {
                size == bsize && source.same(at, &copy, bt, u64::from(size))?
            };
            ensure!(
                kept,
                "stamping changed sample {s} of track {t} beyond light metadata"
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) const X265_CLL: &str = "4e019004000003000080";
    pub(super) const X265_MDCV: &str =
        "4e01891821349baa199608fc8a4839083d13404200989680000003000180";
    pub(super) const CLL_873_214: &str = "4e019004036900d680";
    const FFMPEG_MDCV: &str = "21349baa199608fc8a4839083d1340420098968000000001";
    pub(super) const IDR: &str = "2801af094000000301";
    pub(super) const CRA: &str = "2a01af11";
    pub(super) const TRAIL: &str = "0201d02f00";
    pub(super) const AUD: &str = "460150";

    pub(super) fn hex(text: &str) -> Vec<u8> {
        (0..text.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
            .collect()
    }

    pub(super) fn info() -> Vec<u8> {
        let mut nal = vec![0x4e, 0x01, 0x05, 0x14];
        nal.extend([0xAA; 16]);
        nal.extend(b"x265");
        nal.push(0x80);
        nal
    }

    fn au(nals: &[Vec<u8>]) -> Vec<u8> {
        nals.iter()
            .flat_map(|n| (n.len() as u32).to_be_bytes().into_iter().chain(n.clone()))
            .collect()
    }

    fn bx(kind: &Kind, parts: &[&[u8]]) -> Vec<u8> {
        let body = parts.concat();
        let mut out = mp4::header(kind, mp4::boxed(body.len() as u64));
        out.extend(body);
        out
    }

    fn full(kind: &Kind, parts: &[&[u8]]) -> Vec<u8> {
        bx(kind, &[&[0; 4], &parts.concat()])
    }

    fn words(values: impl IntoIterator<Item = u32>) -> Vec<u8> {
        values.into_iter().flat_map(u32::to_be_bytes).collect()
    }

    fn hvcc(sei: &[Vec<u8>]) -> Vec<u8> {
        let mut out = vec![
            1, 1, 0x60, 0, 0, 0, 0x90, 0, 0, 0, 0, 0, 0x5d, 0xf0, 0, 0xfc, 0xfd,
        ];
        out.extend([0xfa, 0xfa, 0, 0, 0x0f, 1 + u8::from(!sei.is_empty())]);
        out.extend([0x80 | 32, 0, 1, 0, 6]);
        out.extend(hex("40010c01ffff"));
        if !sei.is_empty() {
            out.extend([0x80 | 39, 0, sei.len() as u8]);
            for nal in sei {
                out.extend((nal.len() as u16).to_be_bytes());
                out.extend(nal);
            }
        }
        out
    }

    fn colr() -> Vec<u8> {
        bx(b"colr", &[b"nclx", &[0, 9, 0, 16, 0, 9, 0]])
    }

    fn clli(cll: u16, fall: u16) -> Vec<u8> {
        bx(b"clli", &[&cll.to_be_bytes(), &fall.to_be_bytes()])
    }

    fn mdcv() -> Vec<u8> {
        bx(b"mdcv", &[&hex(FFMPEG_MDCV)])
    }

    struct Spec {
        entry: &'static Kind,
        hvcc: Vec<u8>,
        extras: Vec<Vec<u8>>,
        video: Vec<Vec<u8>>,
        audio: Vec<Vec<u8>>,
        wide: bool,
        moov_last: bool,
    }

    impl Spec {
        fn x265() -> Self {
            let key = |slice: &str| au(&[hex(X265_CLL), hex(X265_MDCV), info(), hex(slice)]);
            Self {
                entry: b"hvc1",
                hvcc: hvcc(&[hex(X265_CLL), hex(X265_MDCV), info()]),
                extras: vec![colr(), clli(1000, 400), mdcv(), bx(b"btrt", &[&[7; 12]])],
                video: vec![
                    key(IDR),
                    au(&[hex(TRAIL)]),
                    au(&[hex(TRAIL)]),
                    key(CRA),
                    au(&[hex(TRAIL)]),
                ],
                audio: vec![vec![0x21; 7], vec![0x22; 5], vec![0x23; 9]],
                wide: false,
                moov_last: false,
            }
        }

        fn bare() -> Self {
            Self {
                hvcc: hvcc(&[]),
                extras: vec![colr()],
                video: vec![
                    au(&[hex(AUD), hex(IDR)]),
                    au(&[hex(AUD), hex(TRAIL)]),
                    au(&[hex(AUD), hex(CRA)]),
                ],
                ..Self::x265()
            }
        }

        fn build(&self, bend: impl Fn(&mut Vec<u64>, &mut Vec<u64>)) -> Vec<u8> {
            let mut payload = Vec::new();
            let (mut video, mut audio) = (Vec::new(), Vec::new());
            for (k, pair) in self.video.chunks(2).enumerate() {
                video.push(payload.len() as u64);
                payload.extend(pair.concat());
                if let Some(sample) = self.audio.get(k) {
                    audio.push(payload.len() as u64);
                    payload.extend(sample);
                }
            }
            for sample in self.audio.iter().skip(video.len()) {
                audio.push(payload.len() as u64);
                payload.extend(sample);
            }
            let ftyp = bx(b"ftyp", &[b"isom", &[0, 0, 2, 0], b"isomiso2mp41"]);
            let free = bx(b"free", &[]);
            let moov = |base: u64| {
                let shift = |o: &[u64]| o.iter().map(|x| x + base).collect::<Vec<_>>();
                let (mut v, mut a) = (shift(&video), shift(&audio));
                bend(&mut v, &mut a);
                let mut head = vec![0; 78];
                head[24..28].copy_from_slice(&[1, 64, 0, 180]);
                let mut entry_parts: Vec<&[u8]> = vec![&head];
                let config = bx(b"hvcC", &[&self.hvcc]);
                entry_parts.push(&config);
                entry_parts.extend(self.extras.iter().map(Vec::as_slice));
                let video_entry = bx(self.entry, &entry_parts);
                let audio_entry = bx(b"mp4a", &[&[0; 28], &bx(b"esds", &[&[3, 1, 4]])]);
                let pairs = (self.video.len() / 2) as u32;
                let mut stsc = Vec::new();
                if pairs > 0 {
                    stsc.push((1, 2));
                }
                if self.video.len() % 2 == 1 {
                    stsc.push((pairs + 1, 1));
                }
                let video_sizes: Vec<u32> = self.video.iter().map(|s| s.len() as u32).collect();
                let audio_sizes: Vec<u32> = self.audio.iter().map(|s| s.len() as u32).collect();
                bx(
                    b"moov",
                    &[
                        &full(b"mvhd", &[&[5; 96]]),
                        &self.trak(b"vide", &video_entry, &video_sizes, &stsc, &v),
                        &self.trak(b"soun", &audio_entry, &audio_sizes, &[(1, 1)], &a),
                        &bx(b"udta", &[&bx(b"meta", &[&[1, 2, 3]])]),
                    ],
                )
            };
            let size = moov(0).len() as u64;
            let mdat = mp4::header(b"mdat", mp4::boxed(payload.len() as u64));
            let base = (ftyp.len() + free.len() + mdat.len()) as u64;
            let parts: Vec<Vec<u8>> = if self.moov_last {
                vec![
                    ftyp.clone(),
                    free.clone(),
                    mdat,
                    payload.clone(),
                    moov(base),
                ]
            } else {
                vec![
                    ftyp.clone(),
                    moov(base + size),
                    free.clone(),
                    mdat,
                    payload.clone(),
                ]
            };
            parts.concat()
        }

        fn trak(
            &self,
            handler: &Kind,
            entry: &[u8],
            sizes: &[u32],
            stsc: &[(u32, u32)],
            offsets: &[u64],
        ) -> Vec<u8> {
            let chunk_offsets = if self.wide {
                full(
                    b"co64",
                    &[
                        &words([offsets.len() as u32]),
                        &offsets
                            .iter()
                            .flat_map(|o| o.to_be_bytes())
                            .collect::<Vec<_>>(),
                    ],
                )
            } else {
                full(
                    b"stco",
                    &[
                        &words([offsets.len() as u32]),
                        &words(offsets.iter().map(|&o| o as u32)),
                    ],
                )
            };
            let stbl = bx(
                b"stbl",
                &[
                    &full(b"stsd", &[&words([1]), entry]),
                    &full(b"stts", &[&words([1, sizes.len() as u32, 1000])]),
                    &full(
                        b"stsc",
                        &[
                            &words([stsc.len() as u32]),
                            &words(stsc.iter().flat_map(|&(f, n)| [f, n, 1])),
                        ],
                    ),
                    &full(
                        b"stsz",
                        &[
                            &words([0, sizes.len() as u32]),
                            &words(sizes.iter().copied()),
                        ],
                    ),
                    &chunk_offsets,
                ],
            );
            let hdlr = full(b"hdlr", &[&[0; 4], handler, &[0; 13]]);
            let minf = bx(b"minf", &[&full(b"vmhd", &[&[0; 8]]), &stbl]);
            let mdia = bx(b"mdia", &[&full(b"mdhd", &[&[4; 20]]), &hdlr, &minf]);
            bx(b"trak", &[&full(b"tkhd", &[&[6; 80]]), &mdia])
        }
    }

    struct Dir(PathBuf);

    impl Dir {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir()
                .join(format!("aion-hdr-metadata-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn movie(&self, bytes: &[u8]) -> PathBuf {
            let path = self.0.join("movie.tmp.mp4");
            fs::write(&path, bytes).unwrap();
            path
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn samples(path: &Path, track: usize) -> Vec<Vec<u8>> {
        let movie = Movie::open(path).unwrap();
        movie.tracks[track]
            .places()
            .into_iter()
            .map(|(at, size)| {
                let mut data = Vec::new();
                movie.load(at, size, &mut data).unwrap();
                data
            })
            .collect()
    }

    fn entry_of(path: &Path) -> Node {
        Movie::open(path).unwrap().entry().unwrap().clone()
    }

    fn error(result: Result<()>) -> String {
        format!("{:#}", result.unwrap_err())
    }

    #[test]
    fn mastering_target_matches_ffmpeg_and_light_must_fit_sixteen_bits() {
        let light = Light::new(65535, 0).unwrap();
        assert_eq!(light.mastering.to_vec(), hex(FFMPEG_MDCV));
        assert_eq!(light.content, [0xff, 0xff, 0, 0]);
        assert_eq!(
            describe(Tag::Mastering, &light.mastering),
            super::super::MASTER
        );
        assert!(error(Light::new(65536, 0).map(drop)).contains("MaxCLL 65536"));
        assert!(error(Light::new(0, 70000).map(drop)).contains("MaxFALL 70000"));
        for text in [
            "G(1,2)",
            "G(1,2)B(1,2)R(1,2)WP(1,2)L(1,2)X",
            "G(1;2)B(1,2)R(1,2)WP(1,2)L(1,2)",
        ] {
            assert!(mastering(text).is_err(), "{text}");
        }
    }

    #[test]
    fn stamping_rewrites_every_stale_site_and_preserves_everything_else() {
        let dir = Dir::new("stale");
        let spec = Spec::x265();
        let path = dir.movie(&spec.build(|_, _| {}));
        let before = fs::read(&path).unwrap();
        let reason = error(verify(&path, 873, 214));
        for part in [
            "in 4 places",
            "hvcC carries content light level MaxCLL 0 / MaxFALL 0",
            "sample entry carries content light level MaxCLL 1000 / MaxFALL 400",
            "video sample 0 carries content light level MaxCLL 0 / MaxFALL 0",
            "video sample 3 carries",
        ] {
            assert!(reason.contains(part), "{reason} lacks {part}");
        }
        stamp(&path, 873, 214).unwrap();
        verify(&path, 873, 214).unwrap();
        assert!(error(verify(&path, 874, 214)).contains("MaxCLL 873 / MaxFALL 214"));
        let after = fs::read(&path).unwrap();
        assert_eq!(after.len() + 3, before.len());
        assert_eq!(after[..28], before[..28]);
        let key = |slice: &str| au(&[hex(CLL_873_214), hex(X265_MDCV), info(), hex(slice)]);
        let mut expected = spec.video.clone();
        expected[0] = key(IDR);
        expected[3] = key(CRA);
        assert_eq!(samples(&path, 0), expected);
        assert_eq!(samples(&path, 1), spec.audio);
        let entry = entry_of(&path);
        let kinds: Vec<Kind> = entry.children().iter().map(|c| c.kind).collect();
        assert_eq!(kinds, [*b"hvcC", *b"colr", *b"clli", *b"mdcv", *b"btrt"]);
        assert_eq!(entry.only(b"clli").unwrap().head, [0x03, 0x69, 0x00, 0xd6]);
        assert_eq!(
            entry.only(b"hvcC").unwrap().head,
            hvcc(&[hex(CLL_873_214), hex(X265_MDCV), info()])
        );
        stamp(&path, 873, 214).unwrap();
        assert_eq!(fs::read(&path).unwrap(), after);
        assert!(!dir.0.join("movie.tmp.mp4.stamp").exists());
    }

    #[test]
    fn streams_without_light_gain_it_in_irap_pictures_and_the_sample_entry() {
        let dir = Dir::new("bare");
        let spec = Spec::bare();
        let path = dir.movie(&spec.build(|_, _| {}));
        let reason = error(verify(&path, 412, 97));
        assert!(reason.contains("in 6 places"), "{reason}");
        assert!(reason.contains("sample entry lacks mastering display colour volume"));
        assert!(reason.contains("video sample 0 lacks content light level"));
        stamp(&path, 412, 97).unwrap();
        verify(&path, 412, 97).unwrap();
        let light = Light::new(412, 97).unwrap();
        let sei = hevc::stamp(&au(&[hex(IDR)]), 4, &light)
            .unwrap()
            .bytes
            .unwrap();
        let sei = sei[..sei.len() - 4 - hex(IDR).len()].to_vec();
        let samples = samples(&path, 0);
        assert_eq!(
            samples[0],
            [au(&[hex(AUD)]), sei.clone(), au(&[hex(IDR)])].concat()
        );
        assert_eq!(samples[1], spec.video[1]);
        assert_eq!(samples[2], [au(&[hex(AUD)]), sei, au(&[hex(CRA)])].concat());
        let kinds: Vec<Kind> = entry_of(&path).children().iter().map(|c| c.kind).collect();
        assert_eq!(kinds, [*b"hvcC", *b"colr", *b"clli", *b"mdcv"]);
    }

    #[test]
    fn damaged_container_tags_fail_verification_and_are_replaced() {
        let mut flipped = mdcv();
        flipped[9] ^= 1;
        let foreign = full(b"CoLL", &[&[0, 1, 0, 1]]);
        let smdm = full(b"SmDm", &[&[0; 24]]);
        let cases: [(Vec<Vec<u8>>, &str); 5] = [
            (
                vec![colr(), clli(873, 214), flipped],
                "mastering display colour volume G(8501,39850)",
            ),
            (
                vec![colr(), bx(b"clli", &[&[3, 0x69]]), mdcv()],
                "content light level of 2 bytes",
            ),
            (
                vec![colr(), clli(873, 214), mdcv(), clli(873, 214)],
                "repeats content light level",
            ),
            (
                vec![colr(), smdm, clli(873, 214), mdcv(), foreign],
                "carries a CoLL box",
            ),
            (
                vec![bx(b"btrt", &[&[1; 12]])],
                "lacks mastering display colour volume",
            ),
        ];
        for (k, (extras, reason)) in cases.into_iter().enumerate() {
            let dir = Dir::new(&format!("container-{k}"));
            let spec = Spec {
                hvcc: hvcc(&[]),
                extras,
                video: vec![au(&[hex(CLL_873_214), hex(X265_MDCV), hex(IDR)])],
                ..Spec::x265()
            };
            let path = dir.movie(&spec.build(|_, _| {}));
            let found = error(verify(&path, 873, 214));
            assert!(found.contains(reason), "{found} lacks {reason}");
            stamp(&path, 873, 214).unwrap();
            verify(&path, 873, 214).unwrap();
            let entry = entry_of(&path);
            let kinds: Vec<Kind> = entry.children().iter().map(|c| c.kind).collect();
            let light: Vec<&Kind> = kinds.iter().filter(|k| LIGHT_BOXES.contains(k)).collect();
            assert_eq!(light, [b"clli", b"mdcv"], "case {k}");
            assert_eq!(samples(&path, 0), spec.video);
            assert_eq!(samples(&path, 1), spec.audio);
        }
    }

    #[test]
    fn movies_with_trailing_moov_or_wide_chunk_offsets_are_relaid() {
        for (k, (wide, moov_last)) in [(true, false), (false, true), (true, true)]
            .into_iter()
            .enumerate()
        {
            let dir = Dir::new(&format!("layout-{k}"));
            let spec = Spec {
                wide,
                moov_last,
                ..Spec::bare()
            };
            let path = dir.movie(&spec.build(|_, _| {}));
            stamp(&path, 1000, 300).unwrap();
            verify(&path, 1000, 300).unwrap();
            let movie = Movie::open(&path).unwrap();
            assert!(movie.tracks.iter().all(|t| t.wide == wide));
            let kinds: Vec<Kind> = movie.top.iter().map(|t| t.kind).collect();
            assert_eq!(kinds.last() == Some(b"moov"), moov_last);
            assert_eq!(samples(&path, 1), spec.audio);
            assert_eq!(samples(&path, 0)[1], spec.video[1]);
        }
    }

    #[test]
    fn offset_widths_grow_until_every_table_fits() {
        let limit = u64::from(u32::MAX);
        let (wide, layout) = widths(vec![false, false, true], |wide| {
            let grow = 4 * wide.iter().filter(|&&w| w).count() as u64;
            Ok(Layout {
                sizes: Vec::new(),
                offsets: vec![vec![limit - 3 + grow], vec![limit - 6 + grow], vec![9]],
            })
        })
        .unwrap();
        assert_eq!(wide, [true, true, true]);
        assert_eq!(layout.offsets, [vec![limit + 9], vec![limit + 6], vec![9]]);
        let (wide, _) = widths(vec![false], |_| {
            Ok(Layout {
                sizes: Vec::new(),
                offsets: vec![vec![limit]],
            })
        })
        .unwrap();
        assert_eq!(wide, [false]);
    }

    #[test]
    fn damaged_streams_are_refused_without_touching_the_movie() {
        let dir = Dir::new("refuse");
        let mut spec = Spec::x265();
        spec.video[3] = au(&[hex("4e01900900"), hex(CRA)]);
        let path = dir.movie(&spec.build(|_, _| {}));
        let before = fs::read(&path).unwrap();
        let reason = error(stamp(&path, 873, 214));
        assert!(
            reason.contains("video sample 3") && reason.contains("overruns its NAL unit"),
            "{reason}"
        );
        assert!(error(verify(&path, 873, 214)).contains("video sample 3"));
        assert_eq!(fs::read(&path).unwrap(), before);
        assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);
    }

    #[test]
    fn unsupported_or_inconsistent_layouts_are_rejected() {
        let leading = Spec {
            video: vec![
                au(&[hex(TRAIL)]),
                au(&[hex(X265_CLL), hex(X265_MDCV), hex(IDR)]),
            ],
            ..Spec::x265()
        };
        let hev1 = Spec {
            entry: b"hev1",
            ..Spec::x265()
        };
        let x265 = Spec::x265();
        let cases: Vec<(Vec<u8>, &str)> = vec![
            (
                leading.build(|_, _| {}),
                "video sample 0 is not an IRAP picture",
            ),
            (hev1.build(|_, _| {}), "video sample entry is hev1"),
            (
                x265.build(|v, _| v[1] += 1_000_000),
                "lies outside every mdat box",
            ),
            (x265.build(|v, a| a[0] = v[0] + 1), "chunks overlap"),
            (
                [bx(b"moof", &[]), x265.build(|_, _| {})].concat(),
                "unsupported top-level moof box",
            ),
            (x265.build(|_, _| {})[..60].to_vec(), "overruns the file"),
        ];
        for (k, (bytes, reason)) in cases.into_iter().enumerate() {
            let dir = Dir::new(&format!("reject-{k}"));
            let path = dir.movie(&bytes);
            for found in [
                error(verify(&path, 873, 214)),
                error(stamp(&path, 873, 214)),
            ] {
                assert!(found.contains(reason), "{found} lacks {reason}");
            }
            assert_eq!(fs::read(&path).unwrap(), bytes);
        }
    }
}

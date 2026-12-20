use anyhow::{Context, Result, bail, ensure};
use std::{
    fs::File,
    io::{self, Read, Seek, SeekFrom, Write},
    ops::Range,
    path::Path,
};

pub(super) type Kind = [u8; 4];

const MOOV_LIMIT: u64 = 1 << 28;
const SAMPLE_LIMIT: u32 = 1 << 28;
const COMPARE: usize = 1 << 16;
const TOP: [&Kind; 7] = [
    b"ftyp", b"moov", b"mdat", b"free", b"skip", b"wide", b"uuid",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Node {
    pub(super) kind: Kind,
    pub(super) head: Vec<u8>,
    pub(super) children: Option<Vec<Node>>,
}

impl Node {
    pub(super) fn leaf(kind: Kind, payload: Vec<u8>) -> Self {
        Self {
            kind,
            head: payload,
            children: None,
        }
    }

    pub(super) fn len(&self) -> u64 {
        boxed(self.head.len() as u64 + self.children().iter().map(Node::len).sum::<u64>())
    }

    pub(super) fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        self.put(&mut out);
        out
    }

    fn put(&self, out: &mut Vec<u8>) {
        out.extend(header(&self.kind, self.len()));
        out.extend_from_slice(&self.head);
        for child in self.children() {
            child.put(out);
        }
    }

    pub(super) fn children(&self) -> &[Node] {
        self.children.as_deref().unwrap_or_default()
    }

    pub(super) fn children_mut(&mut self) -> Result<&mut Vec<Node>> {
        let kind = self.kind;
        self.children
            .as_mut()
            .with_context(|| format!("{} box holds no child boxes", kind.escape_ascii()))
    }

    pub(super) fn has(&self, kind: &Kind) -> bool {
        self.children().iter().any(|c| &c.kind == kind)
    }

    pub(super) fn only(&self, kind: &Kind) -> Result<&Node> {
        let mut found = self.children().iter().filter(|c| &c.kind == kind);
        let one = found.next().with_context(|| missing(&self.kind, kind))?;
        ensure!(found.next().is_none(), repeated(&self.kind, kind));
        Ok(one)
    }

    pub(super) fn only_mut(&mut self, kind: &Kind) -> Result<&mut Node> {
        let parent = self.kind;
        let mut found = self.children_mut()?.iter_mut().filter(|c| &c.kind == kind);
        let one = found.next().with_context(|| missing(&parent, kind))?;
        ensure!(found.next().is_none(), repeated(&parent, kind));
        Ok(one)
    }
}

fn missing(parent: &Kind, kind: &Kind) -> String {
    format!(
        "{} box lacks a {} box",
        parent.escape_ascii(),
        kind.escape_ascii()
    )
}

fn repeated(parent: &Kind, kind: &Kind) -> String {
    format!(
        "{} box holds several {} boxes",
        parent.escape_ascii(),
        kind.escape_ascii()
    )
}

pub(super) fn boxed(body: u64) -> u64 {
    body + if body + 8 > u64::from(u32::MAX) {
        16
    } else {
        8
    }
}

pub(super) fn header(kind: &Kind, size: u64) -> Vec<u8> {
    let mut out = Vec::with_capacity(16);
    match u32::try_from(size) {
        Ok(size) => {
            out.extend(size.to_be_bytes());
            out.extend(kind);
        }
        Err(_) => {
            out.extend(1u32.to_be_bytes());
            out.extend(kind);
            out.extend(size.to_be_bytes());
        }
    }
    out
}

fn head_len(parent: &Kind, kind: &Kind) -> Option<usize> {
    match (parent, kind) {
        (b"moov", b"trak") | (b"trak", b"mdia") | (b"mdia", b"minf") | (b"minf", b"stbl") => {
            Some(0)
        }
        (b"stbl", b"stsd") => Some(8),
        (b"stsd", b"hvc1") => Some(78),
        _ => None,
    }
}

fn size_of(bytes: &[u8]) -> Result<(Kind, usize, u64)> {
    ensure!(bytes.len() >= 8, "truncated box header");
    let kind = [bytes[4], bytes[5], bytes[6], bytes[7]];
    match u32_at(bytes, 0) {
        1 => {
            ensure!(bytes.len() >= 16, "truncated 64-bit box header");
            Ok((kind, 16, u64_at(bytes, 8)))
        }
        size => Ok((kind, 8, u64::from(size))),
    }
}

pub(super) fn parse(data: &[u8], parent: &Kind) -> Result<Vec<Node>> {
    let mut nodes = Vec::new();
    let mut rest = data;
    while !rest.is_empty() {
        let (kind, header, size) = size_of(rest)?;
        let size = usize::try_from(size)
            .ok()
            .filter(|&s| s >= header && s <= rest.len());
        let size = size.with_context(|| {
            format!(
                "{} box overruns its {} box",
                kind.escape_ascii(),
                parent.escape_ascii()
            )
        })?;
        let (whole, tail) = rest.split_at(size);
        let body = &whole[header..];
        nodes.push(match head_len(parent, &kind) {
            Some(n) => {
                ensure!(body.len() >= n, "truncated {} box", kind.escape_ascii());
                Node {
                    kind,
                    head: body[..n].to_vec(),
                    children: Some(parse(&body[n..], &kind)?),
                }
            }
            None => Node::leaf(kind, body.to_vec()),
        });
        rest = tail;
    }
    Ok(nodes)
}

pub(super) fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

fn u64_at(bytes: &[u8], at: usize) -> u64 {
    u64::from(u32_at(bytes, at)) << 32 | u64::from(u32_at(bytes, at + 4))
}

fn table(payload: &[u8], at: usize, width: usize) -> Result<Vec<&[u8]>> {
    ensure!(payload.len() >= at + 4, "truncated sample table");
    let count = u32_at(payload, at) as usize;
    let body = &payload[at + 4..];
    ensure!(
        count.checked_mul(width) == Some(body.len()),
        "sample table length disagrees with its {count} entries"
    );
    Ok(body.chunks_exact(width).collect())
}

pub(super) fn offsets_box(offsets: &[u64], wide: bool) -> Result<Node> {
    let mut payload = vec![0; 4];
    payload.extend((offsets.len() as u32).to_be_bytes());
    for &offset in offsets {
        if wide {
            payload.extend(offset.to_be_bytes());
        } else {
            payload.extend(u32::try_from(offset)?.to_be_bytes());
        }
    }
    Ok(Node::leaf(if wide { *b"co64" } else { *b"stco" }, payload))
}

pub(super) fn sizes_box(sizes: &[u32]) -> Node {
    let mut payload = vec![0; 8];
    payload.extend((sizes.len() as u32).to_be_bytes());
    for size in sizes {
        payload.extend(size.to_be_bytes());
    }
    Node::leaf(*b"stsz", payload)
}

pub(super) fn traks_mut(moov: &mut Node) -> Result<impl Iterator<Item = &mut Node>> {
    Ok(moov
        .children_mut()?
        .iter_mut()
        .filter(|c| &c.kind == b"trak"))
}

fn stbl(trak: &Node) -> Result<&Node> {
    trak.only(b"mdia")?.only(b"minf")?.only(b"stbl")
}

pub(super) fn stbl_mut(trak: &mut Node) -> Result<&mut Node> {
    trak.only_mut(b"mdia")?.only_mut(b"minf")?.only_mut(b"stbl")
}

#[derive(Debug)]
pub(super) struct Top {
    pub(super) kind: Kind,
    pub(super) start: u64,
    pub(super) header: u64,
    pub(super) size: u64,
}

impl Top {
    fn payload(&self) -> Range<u64> {
        self.start + self.header..self.start + self.size
    }
}

#[derive(Debug)]
pub(super) struct Track {
    pub(super) handler: Kind,
    pub(super) wide: bool,
    pub(super) chunks: Vec<u64>,
    firsts: Vec<usize>,
    pub(super) sizes: Vec<u32>,
}

impl Track {
    fn parse(trak: &Node, end: u64) -> Result<Self> {
        let mdia = trak.only(b"mdia")?;
        let handler = mdia.only(b"hdlr")?.head.get(8..12);
        let handler = handler
            .and_then(|h| h.try_into().ok())
            .context("truncated hdlr box")?;
        let stbl = stbl(trak)?;
        ensure!(
            !stbl.has(b"saio"),
            "auxiliary sample offsets are not supported"
        );
        let (wide, chunks) = match (stbl.has(b"stco"), stbl.has(b"co64")) {
            (true, false) => (false, table(&stbl.only(b"stco")?.head, 4, 4)?),
            (false, true) => (true, table(&stbl.only(b"co64")?.head, 4, 8)?),
            _ => bail!("track needs exactly one stco or co64 box"),
        };
        let chunks: Vec<u64> = chunks
            .into_iter()
            .map(|e| {
                if wide {
                    u64_at(e, 0)
                } else {
                    u64::from(u32_at(e, 0))
                }
            })
            .collect();
        let stsz = &stbl.only(b"stsz")?.head;
        ensure!(stsz.len() >= 12, "truncated stsz box");
        let sizes = match u32_at(stsz, 4) {
            0 => table(stsz, 8, 4)?
                .into_iter()
                .map(|e| u32_at(e, 0))
                .collect(),
            size => {
                let count = u32_at(stsz, 8);
                ensure!(
                    stsz.len() == 12 && u64::from(size) * u64::from(count) <= end,
                    "stsz box claims more sample bytes than the file holds"
                );
                vec![size; count as usize]
            }
        };
        let stsc = table(&stbl.only(b"stsc")?.head, 4, 12)?;
        let firsts = firsts(&stsc, chunks.len(), sizes.len())?;
        Ok(Self {
            handler,
            wide,
            chunks,
            firsts,
            sizes,
        })
    }

    pub(super) fn samples(&self, chunk: usize) -> Range<usize> {
        self.firsts[chunk]..self.firsts[chunk + 1]
    }

    pub(super) fn places(&self) -> Vec<(u64, u32)> {
        let mut places = Vec::with_capacity(self.sizes.len());
        for (chunk, &offset) in self.chunks.iter().enumerate() {
            let mut at = offset;
            for sample in self.samples(chunk) {
                places.push((at, self.sizes[sample]));
                at += u64::from(self.sizes[sample]);
            }
        }
        places
    }
}

fn firsts(entries: &[&[u8]], chunks: usize, samples: usize) -> Result<Vec<usize>> {
    let mut firsts = vec![0];
    for (i, entry) in entries.iter().enumerate() {
        let first = u32_at(entry, 0) as usize;
        let per = u32_at(entry, 4) as usize;
        let next = entries
            .get(i + 1)
            .map_or(chunks + 1, |e| u32_at(e, 0) as usize);
        ensure!(
            first == firsts.len() && first < next && next <= chunks + 1 && per > 0,
            "malformed stsc entry {i}"
        );
        for _ in first..next {
            let total = firsts[firsts.len() - 1] + per;
            ensure!(
                total <= samples,
                "stsc box claims more samples than stsz holds"
            );
            firsts.push(total);
        }
    }
    ensure!(
        firsts.len() == chunks + 1 && firsts[chunks] == samples,
        "stsc box disagrees with the chunk and sample counts"
    );
    Ok(firsts)
}

#[derive(Debug)]
pub(super) struct Span {
    pub(super) top: usize,
    pub(super) track: usize,
    pub(super) chunk: usize,
    pub(super) offset: u64,
    pub(super) len: u64,
}

fn spans(top: &[Top], tracks: &[Track]) -> Result<Vec<Span>> {
    let mut spans = Vec::new();
    for (t, track) in tracks.iter().enumerate() {
        for (chunk, &offset) in track.chunks.iter().enumerate() {
            let len = track
                .samples(chunk)
                .map(|s| u64::from(track.sizes[s]))
                .sum::<u64>();
            let end = offset.checked_add(len).context("chunk overflows")?;
            let at = top
                .iter()
                .position(|b| {
                    &b.kind == b"mdat" && b.payload().start <= offset && end <= b.payload().end
                })
                .with_context(|| format!("track {t} chunk {chunk} lies outside every mdat box"))?;
            spans.push(Span {
                top: at,
                track: t,
                chunk,
                offset,
                len,
            });
        }
    }
    spans.sort_by_key(|s| (s.offset, s.len));
    for pair in spans.windows(2) {
        ensure!(
            pair[0].offset + pair[0].len <= pair[1].offset,
            "chunks overlap at byte {}",
            pair[1].offset
        );
    }
    Ok(spans)
}

#[derive(Debug)]
pub(super) struct Layout {
    pub(super) sizes: Vec<u64>,
    pub(super) offsets: Vec<Vec<u64>>,
}

pub(super) struct Movie {
    file: File,
    pub(super) top: Vec<Top>,
    pub(super) moov: Node,
    pub(super) tracks: Vec<Track>,
    pub(super) video: usize,
    pub(super) spans: Vec<Span>,
}

impl Movie {
    pub(super) fn open(path: &Path) -> Result<Self> {
        let file = File::open(path).with_context(|| format!("open {}", path.display()))?;
        let end = file.metadata()?.len();
        let mut top = Vec::new();
        let mut at = 0;
        while at < end {
            let mut bytes = [0; 16];
            let n = (end - at).min(16) as usize;
            read_at(&file, at, &mut bytes[..n])?;
            let (kind, header, size) = size_of(&bytes[..n])?;
            let size = if size == 0 { end - at } else { size };
            ensure!(
                size >= header as u64 && size <= end - at,
                "{} box at byte {at} overruns the file",
                kind.escape_ascii()
            );
            ensure!(
                TOP.contains(&&kind),
                "unsupported top-level {} box",
                kind.escape_ascii()
            );
            top.push(Top {
                kind,
                start: at,
                header: header as u64,
                size,
            });
            at += size;
        }
        let mut moovs = top.iter().filter(|t| &t.kind == b"moov");
        let moov = moovs.next().context("movie has no moov box")?;
        ensure!(moovs.next().is_none(), "movie has several moov boxes");
        let range = moov.payload();
        ensure!(
            range.end - range.start <= MOOV_LIMIT,
            "moov box exceeds {MOOV_LIMIT} bytes"
        );
        let mut body = vec![0; (range.end - range.start) as usize];
        read_at(&file, range.start, &mut body)?;
        let moov = Node {
            kind: *b"moov",
            head: Vec::new(),
            children: Some(parse(&body, b"moov")?),
        };
        ensure!(!moov.has(b"mvex"), "fragmented MP4 is not supported");
        let tracks = moov
            .children()
            .iter()
            .filter(|c| &c.kind == b"trak")
            .map(|t| Track::parse(t, end))
            .collect::<Result<Vec<_>>>()?;
        let mut videos = (0..tracks.len()).filter(|&t| &tracks[t].handler == b"vide");
        let video = videos.next().context("movie has no video track")?;
        ensure!(videos.next().is_none(), "movie has several video tracks");
        let spans = spans(&top, &tracks)?;
        let movie = Self {
            file,
            top,
            moov,
            tracks,
            video,
            spans,
        };
        movie.entry()?;
        Ok(movie)
    }

    pub(super) fn entry(&self) -> Result<&Node> {
        let mut traks = self.moov.children().iter().filter(|c| &c.kind == b"trak");
        let trak = traks
            .nth(self.video)
            .context("movie lacks its video trak")?;
        let stsd = stbl(trak)?.only(b"stsd")?;
        ensure!(
            stsd.head[4..] == 1u32.to_be_bytes() && stsd.children().len() == 1,
            "video track must hold exactly one sample description"
        );
        let entry = &stsd.children()[0];
        ensure!(
            &entry.kind == b"hvc1",
            "video sample entry is {}, expected hvc1",
            entry.kind.escape_ascii()
        );
        Ok(entry)
    }

    pub(super) fn load(&self, at: u64, size: u32, buf: &mut Vec<u8>) -> Result<()> {
        ensure!(
            size <= SAMPLE_LIMIT,
            "sample of {size} bytes exceeds {SAMPLE_LIMIT}"
        );
        buf.resize(size as usize, 0);
        read_at(&self.file, at, buf)
    }

    pub(super) fn copy(&self, at: u64, len: u64, out: &mut impl Write) -> Result<()> {
        let mut file = &self.file;
        file.seek(SeekFrom::Start(at))?;
        ensure!(
            io::copy(&mut file.take(len), out)? == len,
            "short read at byte {at}"
        );
        Ok(())
    }

    pub(super) fn same(&self, at: u64, other: &Movie, other_at: u64, len: u64) -> Result<bool> {
        let mut mine = vec![0; COMPARE];
        let mut theirs = vec![0; COMPARE];
        let mut done = 0;
        while done < len {
            let n = (len - done).min(COMPARE as u64) as usize;
            read_at(&self.file, at + done, &mut mine[..n])?;
            read_at(&other.file, other_at + done, &mut theirs[..n])?;
            if mine[..n] != theirs[..n] {
                return Ok(false);
            }
            done += n as u64;
        }
        Ok(true)
    }

    pub(super) fn layout(&self, video: &[u32], moov: u64) -> Result<Layout> {
        let mut offsets: Vec<Vec<u64>> = self
            .tracks
            .iter()
            .map(|t| vec![0; t.chunks.len()])
            .collect();
        let mut sizes = Vec::with_capacity(self.top.len());
        let mut at = 0u64;
        for (i, top) in self.top.iter().enumerate() {
            let size = match &top.kind {
                b"moov" => moov,
                b"mdat" => {
                    let payload = top.payload();
                    let mut cursor = payload.start;
                    let mut body = 0;
                    let mut placed = Vec::new();
                    for span in self.spans.iter().filter(|s| s.top == i) {
                        body += span.offset - cursor;
                        placed.push((span, body));
                        body += if span.track == self.video {
                            let track = &self.tracks[span.track];
                            track.samples(span.chunk).map(|s| u64::from(video[s])).sum()
                        } else {
                            span.len
                        };
                        cursor = span.offset + span.len;
                    }
                    body += payload.end - cursor;
                    let size = boxed(body);
                    for (span, relative) in placed {
                        offsets[span.track][span.chunk] = at + size - body + relative;
                    }
                    size
                }
                _ => top.size,
            };
            sizes.push(size);
            at = at.checked_add(size).context("stamped movie overflows")?;
        }
        Ok(Layout { sizes, offsets })
    }
}

fn read_at(mut file: &File, at: u64, buf: &mut [u8]) -> Result<()> {
    file.seek(SeekFrom::Start(at))?;
    file.read_exact(buf)
        .with_context(|| format!("read {} bytes at byte {at}", buf.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(first: u32, per: u32) -> Vec<u8> {
        [first, per, 1]
            .iter()
            .flat_map(|v| v.to_be_bytes())
            .collect()
    }

    #[test]
    fn box_headers_widen_only_past_four_gibibytes() {
        let limit = u64::from(u32::MAX);
        assert_eq!(boxed(limit - 8), limit);
        assert_eq!(boxed(limit - 7), limit + 9);
        assert_eq!(
            header(b"mdat", limit),
            [0xff, 0xff, 0xff, 0xff, b'm', b'd', b'a', b't']
        );
        let wide = header(b"mdat", limit + 9);
        assert_eq!(wide[..8], [0, 0, 0, 1, b'm', b'd', b'a', b't']);
        assert_eq!(u64_at(&wide, 8), limit + 9);
        assert_eq!(size_of(&wide).unwrap(), (*b"mdat", 16, limit + 9));
    }

    #[test]
    fn only_the_sample_description_path_is_descended() {
        let mut stsd = header(b"stsd", 8 + 8 + 8 + 78);
        stsd.extend([0, 0, 0, 0, 0, 0, 0, 1]);
        stsd.extend(header(b"hvc1", 8 + 78));
        stsd.extend([0; 78]);
        let mut stbl = header(b"stbl", 8 + stsd.len() as u64 + 12);
        stbl.extend(&stsd);
        stbl.extend(header(b"stco", 12));
        stbl.extend([0, 0, 0, 0]);
        let nodes = parse(&stbl, b"minf").unwrap();
        let stbl_node = &nodes[0];
        let hvc1 = &stbl_node.only(b"stsd").unwrap().children()[0];
        assert_eq!((hvc1.head.len(), hvc1.children().len()), (78, 0));
        assert!(stbl_node.only(b"stco").unwrap().children.is_none());
        assert_eq!(stbl_node.encode(), stbl);
        let nested = parse(&stbl, b"udta").unwrap();
        assert!(nested[0].children.is_none());
    }

    #[test]
    fn overrunning_and_zero_sized_child_boxes_are_rejected() {
        let mut long = header(b"free", 16);
        long.extend([0; 4]);
        let zero = [0, 0, 0, 0, b'f', b'r', b'e', b'e'];
        for data in [&long[..], &zero[..], &[0, 0, 0, 9, b'f'][..]] {
            assert!(parse(data, b"moov").is_err());
        }
    }

    #[test]
    fn sample_to_chunk_tables_expand_and_validate() {
        let table = [entry(1, 2), entry(3, 1)];
        let rows: Vec<&[u8]> = table.iter().map(|e| &e[..]).collect();
        assert_eq!(firsts(&rows, 4, 6).unwrap(), [0, 2, 4, 5, 6]);
        assert_eq!(firsts(&[], 0, 0).unwrap(), [0]);
        for (table, chunks, samples) in [
            (vec![entry(2, 1)], 2, 2),
            (vec![entry(1, 0)], 2, 0),
            (vec![entry(1, 1), entry(1, 1)], 2, 2),
            (vec![entry(1, 2)], 2, 3),
            (vec![entry(1, 2)], 2, 5),
            (vec![entry(1, 1), entry(4, 1)], 2, 2),
            (vec![], 1, 0),
        ] {
            let rows: Vec<&[u8]> = table.iter().map(|e| &e[..]).collect();
            assert!(firsts(&rows, chunks, samples).is_err(), "{table:?}");
        }
    }

    #[test]
    fn sample_tables_must_match_their_counts() {
        let mut stco = vec![0, 0, 0, 0, 0, 0, 0, 2];
        stco.extend([0, 0, 0, 9]);
        assert!(table(&stco, 4, 4).is_err());
        stco.extend([0, 0, 0, 12]);
        assert_eq!(
            table(&stco, 4, 4).unwrap(),
            [&[0, 0, 0, 9][..], &[0, 0, 0, 12][..]]
        );
        let node = offsets_box(&[9, 12], false).unwrap();
        assert_eq!((node.kind, node.head), (*b"stco", stco));
        assert!(offsets_box(&[1 << 32], false).is_err());
        assert_eq!(offsets_box(&[1 << 32], true).unwrap().len(), 8 + 8 + 8);
    }
}

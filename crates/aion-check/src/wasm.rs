pub(crate) struct Export {
    pub(crate) name: String,
    pub(crate) kind: u8,
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn byte(&mut self) -> Option<u8> {
        let b = *self.bytes.get(self.at)?;
        self.at += 1;
        Some(b)
    }

    fn leb(&mut self) -> Option<usize> {
        let mut value = 0usize;
        for shift in (0..35).step_by(7) {
            let b = self.byte()?;
            value |= usize::from(b & 0x7f) << shift;
            if b & 0x80 == 0 {
                return Some(value);
            }
        }
        None
    }

    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.at.checked_add(n)?;
        let out = self.bytes.get(self.at..end)?;
        self.at = end;
        Some(out)
    }
}

const MAGIC: &[u8] = b"\0asm\x01\0\0\0";
const ORDER: &[u8] = &[1, 2, 3, 4, 5, 6, 7, 8, 9, 12, 10, 11];

fn limits(r: &mut Reader<'_>) -> Option<()> {
    let flags = r.byte()?;
    r.leb()?;
    if flags & 1 != 0 {
        r.leb()?;
    }
    Some(())
}

fn imports(body: &[u8], counts: &mut [usize; 4]) -> Option<()> {
    let mut r = Reader { bytes: body, at: 0 };
    for _ in 0..r.leb()? {
        for _ in 0..2 {
            let len = r.leb()?;
            r.take(len)?;
        }
        let kind = r.byte()?;
        match kind {
            0 => {
                r.leb()?;
            }
            1 => {
                r.byte()?;
                limits(&mut r)?;
            }
            2 => limits(&mut r)?,
            3 => {
                r.take(2)?;
            }
            _ => return None,
        }
        counts[usize::from(kind)] += 1;
    }
    (r.at == body.len()).then_some(())
}

pub(crate) fn exports(bytes: &[u8]) -> Option<Vec<Export>> {
    let mut r = Reader {
        bytes: bytes.strip_prefix(MAGIC)?,
        at: 0,
    };
    let mut counts = [0usize; 4];
    let mut code = 0;
    let mut defined = 0;
    let mut last = None;
    let mut table = None;
    while r.at < r.bytes.len() {
        let id = r.byte()?;
        let size = r.leb()?;
        let body = r.take(size)?;
        if id == 0 {
            continue;
        }
        let rank = ORDER.iter().position(|&o| o == id)?;
        if last.is_some_and(|l| l >= rank) {
            return None;
        }
        last = Some(rank);
        let count = || Reader { bytes: body, at: 0 }.leb();
        match id {
            2 => imports(body, &mut counts)?,
            3 => {
                defined = count()?;
                counts[0] += defined;
            }
            4 => counts[1] += count()?,
            5 => counts[2] += count()?,
            6 => counts[3] += count()?,
            7 => table = Some(body),
            10 => code = count()?,
            _ => {}
        }
    }
    let mut s = Reader {
        bytes: table.unwrap_or(&[0]),
        at: 0,
    };
    let mut out: Vec<Export> = Vec::new();
    for _ in 0..s.leb()? {
        let len = s.leb()?;
        let name = String::from_utf8(s.take(len)?.to_vec()).ok()?;
        let kind = s.byte()?;
        let index = s.leb()?;
        if kind > 3 || index >= counts[usize::from(kind)] || out.iter().any(|e| e.name == name) {
            return None;
        }
        out.push(Export { name, kind });
    }
    (s.at == s.bytes.len() && code == defined).then_some(out)
}

pub(crate) struct Export {
    pub(crate) name: String,
    pub(crate) kind: u8,
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Reader<'_> {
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

    fn take(&mut self, n: usize) -> Option<&[u8]> {
        let end = self.at.checked_add(n)?;
        let out = self.bytes.get(self.at..end)?;
        self.at = end;
        Some(out)
    }
}

const MAGIC: &[u8] = b"\0asm\x01\0\0\0";
const EXPORT_SECTION: u8 = 7;

pub(crate) fn exports(bytes: &[u8]) -> Option<Vec<Export>> {
    let mut r = Reader {
        bytes: bytes.strip_prefix(MAGIC)?,
        at: 0,
    };
    let mut out = Vec::new();
    while r.at < r.bytes.len() {
        let id = r.byte()?;
        let size = r.leb()?;
        let body = r.take(size)?;
        if id != EXPORT_SECTION {
            continue;
        }
        let mut s = Reader { bytes: body, at: 0 };
        for _ in 0..s.leb()? {
            let len = s.leb()?;
            let name = String::from_utf8(s.take(len)?.to_vec()).ok()?;
            let kind = s.byte()?;
            s.leb()?;
            out.push(Export { name, kind });
        }
    }
    Some(out)
}

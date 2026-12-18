#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Probe<T> {
    Known(T),
    Unknown(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Memory {
    Exact(u64),
    AtLeast(u64),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    pub model: Probe<String>,
    pub memory: Probe<Memory>,
    pub cpu: Probe<String>,
    pub gpu: Probe<String>,
}

const GIB: u128 = 1 << 30;

fn gigabytes(bytes: u64) -> String {
    let tenths = (u128::from(bytes) * 10 + GIB / 2) / GIB;
    match tenths % 10 {
        0 => format!("{}", tenths / 10),
        tenth => format!("{}.{tenth}", tenths / 10),
    }
}

fn named(probe: &Probe<String>, prefix: &str, what: &str) -> String {
    match probe {
        Probe::Known(name) => format!("{prefix}{name}"),
        Probe::Unknown(_) => format!("{what} unknown"),
    }
}

impl Device {
    pub fn line(&self) -> String {
        let memory = match self.memory {
            Probe::Known(Memory::Exact(bytes)) => format!("{} GB RAM", gigabytes(bytes)),
            Probe::Known(Memory::AtLeast(bytes)) => format!("≥ {} GB RAM", gigabytes(bytes)),
            Probe::Unknown(_) => "RAM unknown".to_string(),
        };
        [
            named(&self.model, "", "model"),
            memory,
            named(&self.cpu, "CPU ", "CPU"),
            named(&self.gpu, "GPU ", "GPU"),
        ]
        .join(" · ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known(name: &str) -> Probe<String> {
        Probe::Known(name.to_string())
    }

    #[test]
    fn the_line_names_every_field_and_marks_unknown_ones() {
        let mac = Device {
            model: known("Mac16,5"),
            memory: Probe::Known(Memory::Exact(36 << 30)),
            cpu: known("Apple M4 Max"),
            gpu: known("Apple M4 Max"),
        };
        assert_eq!(
            mac.line(),
            "Mac16,5 · 36 GB RAM · CPU Apple M4 Max · GPU Apple M4 Max"
        );
        let page = Device {
            model: Probe::Unknown("not exposed"),
            memory: Probe::Known(Memory::AtLeast(1 << 29)),
            cpu: Probe::Unknown("not exposed"),
            gpu: known("ANGLE (Apple, Metal)"),
        };
        assert_eq!(
            page.line(),
            "model unknown · ≥ 0.5 GB RAM · CPU unknown · GPU ANGLE (Apple, Metal)"
        );
        let none = Device {
            model: Probe::Unknown("a"),
            memory: Probe::Unknown("b"),
            cpu: Probe::Unknown("c"),
            gpu: Probe::Unknown("d"),
        };
        assert_eq!(
            none.line(),
            "model unknown · RAM unknown · CPU unknown · GPU unknown"
        );
    }

    #[test]
    fn memory_rounds_to_a_tenth_of_a_gigabyte() {
        for (bytes, text) in [
            (8u64 << 30, "8"),
            ((8u64 << 30) + (1 << 20), "8"),
            (3 << 29, "1.5"),
            (u64::MAX, "17179869184"),
            (0, "0"),
        ] {
            assert_eq!(gigabytes(bytes), text, "{bytes}");
        }
    }
}

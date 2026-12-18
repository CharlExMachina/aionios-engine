use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Probe<T> {
    Known(T),
    Unknown(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Memory {
    Exact(u64),
    AtLeast(u64),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Device {
    pub model: Probe<String>,
    pub memory: Probe<Memory>,
    pub cpu: Probe<String>,
    pub gpu: Probe<String>,
}

const GIB: u128 = 1 << 30;

fn gigabytes(bytes: u64, places: usize, nearest: bool) -> String {
    let scale = 10u128.pow(places as u32);
    let half = if nearest { GIB / 2 } else { 0 };
    let units = (u128::from(bytes) * scale + half) / GIB;
    let fraction = format!("{:0places$}", units % scale);
    match fraction.trim_end_matches('0') {
        "" => format!("{}", units / scale),
        fraction => format!("{}.{fraction}", units / scale),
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
            Probe::Known(Memory::Exact(bytes)) => format!("{} GB RAM", gigabytes(bytes, 1, true)),
            Probe::Known(Memory::AtLeast(bytes)) => {
                format!("≥ {} GB RAM", gigabytes(bytes, 2, false))
            }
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
    fn the_record_serialises_each_field_with_its_value_or_reason() {
        let page = Device {
            model: Probe::Unknown("browsers do not expose the device model"),
            memory: Probe::Known(Memory::AtLeast(1 << 28)),
            cpu: Probe::Unknown("browsers do not expose the CPU model"),
            gpu: known("ANGLE (Apple, Metal)"),
        };
        assert_eq!(
            serde_json::to_value(&page).unwrap(),
            serde_json::json!({
                "model": {"unknown": "browsers do not expose the device model"},
                "memory": {"known": {"at_least": 268435456}},
                "cpu": {"unknown": "browsers do not expose the CPU model"},
                "gpu": {"known": "ANGLE (Apple, Metal)"},
            })
        );
        assert_eq!(
            serde_json::to_value(Probe::Known(Memory::Exact(36 << 30))).unwrap(),
            serde_json::json!({"known": {"exact": 38654705664u64}})
        );
    }

    #[test]
    fn exact_memory_rounds_to_the_nearest_tenth_of_a_gigabyte() {
        for (bytes, text) in [
            (8u64 << 30, "8"),
            ((8u64 << 30) + (1 << 20), "8"),
            ((8u64 << 30) - (1 << 20), "8"),
            (3 << 29, "1.5"),
            (1 << 28, "0.3"),
            (u64::MAX, "17179869184"),
            (0, "0"),
        ] {
            assert_eq!(gigabytes(bytes, 1, true), text, "{bytes}");
        }
    }

    #[test]
    fn a_lower_bound_keeps_its_bucket_and_never_rounds_up() {
        for (bytes, text) in [
            (1u64 << 28, "0.25"),
            (1 << 29, "0.5"),
            (8 << 30, "8"),
            ((1 << 30) - 1, "0.99"),
            (u64::MAX, "17179869183.99"),
        ] {
            assert_eq!(gigabytes(bytes, 2, false), text, "{bytes}");
        }
        let page = Device {
            model: Probe::Unknown("not exposed"),
            memory: Probe::Known(Memory::AtLeast(1 << 28)),
            cpu: Probe::Unknown("not exposed"),
            gpu: Probe::Unknown("not exposed"),
        };
        assert!(page.line().contains("≥ 0.25 GB RAM"), "{}", page.line());
    }
}

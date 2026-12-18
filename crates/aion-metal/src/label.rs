use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_graphics::CGColor;
use objc2_foundation::{NSDictionary, NSNull, NSString};
use objc2_quartz_core::{CAAction, CAAutoresizingMask, CALayer, CATextLayer};
use std::cell::Cell;

const INSET: f64 = 8.;
const PAD: (f64, f64) = (6., 3.);
const TYPE_POINTS: f64 = 11.;
const SEPARATOR: &str = "·";
const STILL: &[&str] = &[
    "bounds",
    "position",
    "frame",
    "contents",
    "contentsScale",
    "onOrderIn",
    "onOrderOut",
    "sublayers",
];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LabelState {
    pub text: String,
    pub left: f64,
    pub right: f64,
    pub bottom: f64,
    pub top: f64,
    pub scale: f64,
}

pub(crate) struct Label {
    words: String,
    width: Cell<f64>,
    backing: Retained<CALayer>,
    text: Retained<CATextLayer>,
}

fn show_text(layer: &CATextLayer, text: &str) {
    unsafe {
        layer.setString(Some(&NSString::from_str(text)));
    }
}

fn hold_still(layer: &CALayer) {
    let keys: Vec<Retained<NSString>> = STILL.iter().map(|k| NSString::from_str(k)).collect();
    let keys: Vec<&NSString> = keys.iter().map(|k| &**k).collect();
    let null = NSNull::null();
    let none: Vec<&ProtocolObject<dyn CAAction>> =
        vec![ProtocolObject::from_ref(&*null); keys.len()];
    layer.setActions(Some(&NSDictionary::from_slices(&keys, &none)));
}

fn breaks(words: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for word in words.split(' ') {
        match out.last_mut() {
            Some(last) if word == SEPARATOR => {
                last.push(' ');
                last.push_str(word);
            }
            _ => out.push(word.to_string()),
        }
    }
    out
}

impl Label {
    pub(crate) fn attach(host: &CALayer, words: &str, scale: f64) -> Label {
        let text = CATextLayer::new();
        hold_still(&text);
        text.setFontSize(TYPE_POINTS);
        text.setForegroundColor(Some(&CGColor::new_generic_gray(1., 1.)));
        let backing = CALayer::new();
        hold_still(&backing);
        backing.setBackgroundColor(Some(&CGColor::new_generic_gray(0., 0.55)));
        backing.setCornerRadius(4.);
        backing.setAutoresizingMask(
            CAAutoresizingMask::LayerMinXMargin | CAAutoresizingMask::LayerMaxYMargin,
        );
        backing.addSublayer(&text);
        let label = Label {
            words: words.to_string(),
            width: Cell::new(f64::NAN),
            backing,
            text,
        };
        label.fit(host);
        label.rescale(scale);
        host.addSublayer(&label.backing);
        label
    }

    fn measure(&self, text: &str) -> CGSize {
        show_text(&self.text, text);
        self.text.preferredFrameSize()
    }

    fn wrap(&self, room: f64) -> String {
        let fits = |text: &str| self.measure(text).width <= room;
        let mut lines: Vec<String> = Vec::new();
        let mut line = String::new();
        for word in breaks(&self.words) {
            let joined = if line.is_empty() {
                word.clone()
            } else {
                format!("{line} {word}")
            };
            if fits(&joined) {
                line = joined;
                continue;
            }
            if !line.is_empty() {
                lines.push(std::mem::take(&mut line));
            }
            if fits(&word) {
                line = word;
                continue;
            }
            for ch in word.chars() {
                let next = format!("{line}{ch}");
                if line.is_empty() || fits(&next) {
                    line = next;
                } else {
                    lines.push(std::mem::take(&mut line));
                    if ch != ' ' {
                        line.push(ch);
                    }
                }
            }
        }
        lines.push(line);
        lines.join("\n")
    }

    pub(crate) fn fit(&self, host: &CALayer) {
        let room = host.bounds();
        if room.size.width == self.width.get() {
            return;
        }
        self.width.set(room.size.width);
        let lines = self.wrap(room.size.width - 2. * (INSET + PAD.0));
        let size = self.measure(&lines);
        self.text
            .setFrame(CGRect::new(CGPoint::new(PAD.0, PAD.1), size));
        let size = CGSize::new(size.width + 2. * PAD.0, size.height + 2. * PAD.1);
        self.backing.setFrame(CGRect::new(
            CGPoint::new(
                room.origin.x + room.size.width - size.width - INSET,
                room.origin.y + INSET,
            ),
            size,
        ));
    }

    pub(crate) fn rescale(&self, scale: f64) {
        self.backing.setContentsScale(scale);
        self.text.setContentsScale(scale);
    }

    pub(crate) fn state(&self, host: &CALayer) -> LabelState {
        let text = self
            .text
            .string()
            .and_then(|s| s.downcast::<NSString>().ok())
            .map(|s| s.to_string())
            .unwrap_or_default();
        let room = host.bounds();
        let at = self.backing.frame();
        LabelState {
            text,
            left: at.origin.x - room.origin.x,
            right: room.origin.x + room.size.width - at.origin.x - at.size.width,
            bottom: at.origin.y - room.origin.y,
            top: room.origin.y + room.size.height - at.origin.y - at.size.height,
            scale: self.text.contentsScale(),
        }
    }
}

impl Drop for Label {
    fn drop(&mut self) {
        self.backing.removeFromSuperlayer();
    }
}

#[cfg(test)]
mod tests {
    use super::{INSET, Label};
    use aion_present::device::{Device, Memory, Probe};
    use objc2_core_foundation::{CGPoint, CGRect, CGSize};
    use objc2_quartz_core::CALayer;

    fn holds(text: &str, want: &str) -> bool {
        let mut rest = want;
        for line in text.lines() {
            let Some(after) = rest.strip_prefix(line) else {
                return false;
            };
            rest = after.strip_prefix(' ').unwrap_or(after);
        }
        rest.is_empty()
    }

    fn shown(gpu: &str, width: f64) -> (String, super::LabelState) {
        let dev = aion_build::dev().expect("aion-metal tests build aion-build with dev");
        let device = Device {
            model: Probe::Known("Mac16,5".to_string()),
            memory: Probe::Known(Memory::Exact(48 << 30)),
            cpu: Probe::Known("Apple M4 Max".to_string()),
            gpu: Probe::Known(gpu.to_string()),
        };
        let want = aion_build::label(dev, &device.line());
        let host = CALayer::new();
        host.setBounds(CGRect::new(CGPoint::new(0., 0.), CGSize::new(width, 200.)));
        let label = Label::attach(&host, &want, 2.);
        let state = label.state(&host);
        assert!(
            holds(&state.text, &want)
                && state.left >= INSET
                && state.right == INSET
                && state.bottom == INSET
                && state.top >= 0.,
            "{state:?} for {want:?} in {width}"
        );
        (want, state)
    }

    #[test]
    fn a_name_wider_than_the_window_breaks_between_measured_characters() {
        let token = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789".repeat(2);
        let (_, narrow) = shown(&token, 320.);
        assert!(
            !narrow.text.lines().any(|l| l.contains(&token)),
            "{narrow:?}"
        );
        shown(&token, 480.);
    }

    #[test]
    fn a_line_of_short_names_breaks_only_between_words() {
        let gpu = "Apple M4 Max GPU with an unusually long marketing name";
        let (want, narrow) = shown(gpu, 320.);
        let (_, wide) = shown(gpu, 720.);
        assert_eq!(narrow.text.replace('\n', " "), want);
        assert!(
            narrow.text.lines().count() > wide.text.lines().count(),
            "{narrow:?} then {wide:?}"
        );
    }
}

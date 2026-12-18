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
        let mut lines: Vec<String> = Vec::new();
        for word in breaks(&self.words) {
            match lines.last_mut() {
                Some(line) if self.measure(&format!("{line} {word}")).width <= room => {
                    line.push(' ');
                    line.push_str(&word);
                }
                _ => lines.push(word),
            }
        }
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

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_graphics::CGColor;
use objc2_foundation::{NSDictionary, NSNull, NSString};
use objc2_quartz_core::{CAAction, CAAutoresizingMask, CALayer, CATextLayer};

const INSET: f64 = 8.;
const PAD: (f64, f64) = (6., 3.);
const TYPE_POINTS: f64 = 11.;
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
    pub right: f64,
    pub bottom: f64,
    pub scale: f64,
}

pub(crate) struct Label {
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

impl Label {
    pub(crate) fn attach(host: &CALayer, words: &str, scale: f64) -> Label {
        let text = CATextLayer::new();
        hold_still(&text);
        show_text(&text, words);
        text.setFontSize(TYPE_POINTS);
        text.setForegroundColor(Some(&CGColor::new_generic_gray(1., 1.)));
        let size = text.preferredFrameSize();
        text.setFrame(CGRect::new(CGPoint::new(PAD.0, PAD.1), size));
        let backing = CALayer::new();
        hold_still(&backing);
        backing.setBackgroundColor(Some(&CGColor::new_generic_gray(0., 0.55)));
        backing.setCornerRadius(4.);
        backing.setAutoresizingMask(
            CAAutoresizingMask::LayerMinXMargin | CAAutoresizingMask::LayerMaxYMargin,
        );
        let room = host.bounds();
        let size = CGSize::new(size.width + 2. * PAD.0, size.height + 2. * PAD.1);
        backing.setFrame(CGRect::new(
            CGPoint::new(
                room.origin.x + room.size.width - size.width - INSET,
                room.origin.y + INSET,
            ),
            size,
        ));
        backing.addSublayer(&text);
        let label = Label { backing, text };
        label.rescale(scale);
        host.addSublayer(&label.backing);
        label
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
            right: room.origin.x + room.size.width - at.origin.x - at.size.width,
            bottom: at.origin.y - room.origin.y,
            scale: self.text.contentsScale(),
        }
    }
}

impl Drop for Label {
    fn drop(&mut self) {
        self.backing.removeFromSuperlayer();
    }
}

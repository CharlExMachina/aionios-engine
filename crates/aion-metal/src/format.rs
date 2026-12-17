use aion_present::verify::PixelFormat;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Rgba16Float,
    Rgba32Float,
    Rgba8Unorm,
    Bgra8Unorm,
    R8Unorm,
    Depth32Float,
}

impl Format {
    pub const fn bytes_per_pixel(self) -> u32 {
        match self {
            Self::Rgba16Float => 8,
            Self::Rgba32Float => 16,
            Self::Rgba8Unorm | Self::Bgra8Unorm | Self::Depth32Float => 4,
            Self::R8Unorm => 1,
        }
    }

    pub const fn readback(self) -> Option<PixelFormat> {
        match self {
            Self::Rgba16Float => Some(PixelFormat::Rgba16Float),
            Self::Rgba32Float => Some(PixelFormat::Rgba32Float),
            Self::Rgba8Unorm => Some(PixelFormat::Rgba8),
            Self::Bgra8Unorm => Some(PixelFormat::Bgra8),
            Self::R8Unorm | Self::Depth32Float => None,
        }
    }

    pub const fn depth(self) -> bool {
        matches!(self, Self::Depth32Float)
    }

    #[cfg(target_os = "macos")]
    pub(crate) const fn metal(self) -> objc2_metal::MTLPixelFormat {
        use objc2_metal::MTLPixelFormat as P;
        match self {
            Self::Rgba16Float => P::RGBA16Float,
            Self::Rgba32Float => P::RGBA32Float,
            Self::Rgba8Unorm => P::RGBA8Unorm,
            Self::Bgra8Unorm => P::BGRA8Unorm,
            Self::R8Unorm => P::R8Unorm,
            Self::Depth32Float => P::Depth32Float,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readable_formats_decode_with_their_own_pixel_size() {
        for f in [
            Format::Rgba16Float,
            Format::Rgba32Float,
            Format::Rgba8Unorm,
            Format::Bgra8Unorm,
        ] {
            assert_eq!(f.readback().unwrap().bytes_per_pixel(), f.bytes_per_pixel());
            assert!(!f.depth());
        }
        assert_eq!(Format::R8Unorm.readback(), None);
        assert_eq!(Format::Depth32Float.readback(), None);
        assert!(Format::Depth32Float.depth());
    }
}

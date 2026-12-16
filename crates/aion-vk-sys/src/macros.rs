pub(crate) unsafe trait AllZeroBytesValid: Sized {}

pub(crate) fn all_zero_bytes<T: AllZeroBytesValid>() -> T {
    unsafe { core::mem::zeroed() }
}

macro_rules! vk_handle {
    ($name:ident, $objtype:expr) => {
        #[repr(transparent)]
        #[derive(Copy, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
        pub struct $name(pub u64);
        impl $name {
            pub const fn null() -> Self {
                Self(0)
            }
            pub const fn is_null(self) -> bool {
                self.0 == 0
            }
        }
        unsafe impl $crate::VkHandle for $name {
            const OBJECT_TYPE: $crate::VkObjectType = $objtype;
            fn as_raw(self) -> u64 {
                self.0
            }
        }
        impl core::fmt::Debug for $name {
            fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                write!(f, "{}(0x{:x})", stringify!($name), self.0)
            }
        }
    };
}

macro_rules! vk_dispatchable_handle {
    ($name:ident, $objtype:expr) => {
        #[repr(transparent)]
        #[derive(Copy, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(pub *mut core::ffi::c_void);
        impl $name {
            pub const fn null() -> Self {
                Self(core::ptr::null_mut())
            }
            pub fn is_null(self) -> bool {
                self.0.is_null()
            }
        }
        impl Default for $name {
            fn default() -> Self {
                Self::null()
            }
        }
        unsafe impl Send for $name {}
        unsafe impl Sync for $name {}
        unsafe impl $crate::VkHandle for $name {
            const OBJECT_TYPE: $crate::VkObjectType = $objtype;
            fn as_raw(self) -> u64 {
                self.0 as usize as u64
            }
        }
        impl core::fmt::Debug for $name {
            fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                write!(f, "{}({:p})", stringify!($name), self.0)
            }
        }
    };
}

macro_rules! vk_enum {
    ($name:ident) => {
        #[repr(transparent)]
        #[derive(Copy, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
        pub struct $name(pub i32);
        impl core::fmt::Debug for $name {
            fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                match self.name() {
                    Some(n) => f.write_str(n),
                    None => write!(f, "{}({})", stringify!($name), self.0),
                }
            }
        }
    };
}

macro_rules! vk_bitmask {
    ($name:ident: $inner:ty) => {
        #[repr(transparent)]
        #[derive(Copy, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
        pub struct $name(pub $inner);
        impl $name {
            pub const fn empty() -> Self {
                Self(0)
            }
            pub const fn bits(self) -> $inner {
                self.0
            }
            pub const fn is_empty(self) -> bool {
                self.0 == 0
            }
            pub const fn contains(self, other: Self) -> bool {
                self.0 & other.0 == other.0
            }
            pub const fn intersects(self, other: Self) -> bool {
                self.0 & other.0 != 0
            }
        }
        impl core::ops::BitOr for $name {
            type Output = Self;
            fn bitor(self, rhs: Self) -> Self {
                Self(self.0 | rhs.0)
            }
        }
        impl core::ops::BitOrAssign for $name {
            fn bitor_assign(&mut self, rhs: Self) {
                self.0 |= rhs.0;
            }
        }
        impl core::ops::BitAnd for $name {
            type Output = Self;
            fn bitand(self, rhs: Self) -> Self {
                Self(self.0 & rhs.0)
            }
        }
        impl core::ops::BitAndAssign for $name {
            fn bitand_assign(&mut self, rhs: Self) {
                self.0 &= rhs.0;
            }
        }
        impl core::ops::BitXor for $name {
            type Output = Self;
            fn bitxor(self, rhs: Self) -> Self {
                Self(self.0 ^ rhs.0)
            }
        }
        impl core::ops::Not for $name {
            type Output = Self;
            fn not(self) -> Self {
                Self(!self.0)
            }
        }
        impl core::fmt::Debug for $name {
            fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                write!(f, "{}(0x{:x})", stringify!($name), self.0)
            }
        }
    };
}

macro_rules! vk_zeroed_default {
    ($name:ident) => {
        unsafe impl $crate::macros::AllZeroBytesValid for $name {}
        impl Default for $name {
            fn default() -> Self {
                $crate::macros::all_zero_bytes()
            }
        }
    };
}

macro_rules! vk_tagged {
    ($name:ident, $stype:expr $(; $($field:ident = $init:expr),+)?) => {
        unsafe impl $crate::macros::AllZeroBytesValid for $name {}
        impl Default for $name {
            fn default() -> Self {
                Self {
                    sType: $stype,
                    $($($field: $init,)+)?
                    ..$crate::macros::all_zero_bytes()
                }
            }
        }
        unsafe impl $crate::VkTaggedStructure for $name {
            const STRUCTURE_TYPE: $crate::VkStructureType = $stype;
        }
    };
}

macro_rules! vk_extends {
    ($name:ident, $base:ident) => {
        unsafe impl $crate::VkExtends<$base> for $name {}
    };
}

macro_rules! vk_union_debug {
    ($name:ident) => {
        impl core::fmt::Debug for $name {
            fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                f.write_str(concat!(stringify!($name), " { .. }"))
            }
        }
    };
}

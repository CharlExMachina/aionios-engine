//! Macros the generated code expands. Kept here so the generated files stay
//! short and every derive or trait impl is written once.

/// A non-dispatchable handle: a 64-bit opaque value on every platform.
macro_rules! vk_handle {
    ($(#[$doc:meta])* $name:ident, $objtype:expr) => {
        $(#[$doc])*
        #[repr(transparent)]
        #[derive(Copy, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
        pub struct $name(pub u64);
        impl $name {
            /// The null handle (`VK_NULL_HANDLE`).
            pub const fn null() -> Self {
                Self(0)
            }
            /// True for `VK_NULL_HANDLE`.
            pub const fn is_null(self) -> bool {
                self.0 == 0
            }
        }
        // SAFETY: `VkObjectType` and the raw value match the handle type.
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

/// A dispatchable handle: a pointer-sized opaque value.
macro_rules! vk_dispatchable_handle {
    ($(#[$doc:meta])* $name:ident, $objtype:expr) => {
        $(#[$doc])*
        #[repr(transparent)]
        #[derive(Copy, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(pub *mut core::ffi::c_void);
        impl $name {
            /// The null handle (`NULL`).
            pub const fn null() -> Self {
                Self(core::ptr::null_mut())
            }
            /// True for `NULL`.
            pub fn is_null(self) -> bool {
                self.0.is_null()
            }
        }
        impl Default for $name {
            fn default() -> Self {
                Self::null()
            }
        }
        // SAFETY: a handle is an opaque identifier. Vulkan's external
        // synchronization rules apply to calls, not to moving the value.
        unsafe impl Send for $name {}
        // SAFETY: as above.
        unsafe impl Sync for $name {}
        // SAFETY: `VkObjectType` and the raw value match the handle type.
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

/// A C enum as a newtype over `i32`, printed by C name when known.
macro_rules! vk_enum {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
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

/// A bitmask as a newtype over `VkFlags` or `VkFlags64`, with set operators.
macro_rules! vk_bitmask {
    ($(#[$doc:meta])* $name:ident: $inner:ty) => {
        $(#[$doc])*
        #[repr(transparent)]
        #[derive(Copy, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
        pub struct $name(pub $inner);
        impl $name {
            /// No bits set.
            pub const fn empty() -> Self {
                Self(0)
            }
            /// The raw bits.
            pub const fn bits(self) -> $inner {
                self.0
            }
            /// True when no bit is set.
            pub const fn is_empty(self) -> bool {
                self.0 == 0
            }
            /// True when every bit of `other` is set in `self`.
            pub const fn contains(self, other: Self) -> bool {
                self.0 & other.0 == other.0
            }
            /// True when `self` and `other` share at least one bit.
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

/// `Default` for a struct or union without `sType`: all fields zero / null /
/// `None`, except the listed fields (embedded structs that need their own
/// `Default`; never used for unions).
macro_rules! vk_zeroed_default {
    ($name:ident) => {
        impl Default for $name {
            fn default() -> Self {
                // SAFETY: every field is an integer, float, raw pointer,
                // `Option<fn>`, handle, newtype or union/array of those, for
                // which all-zero bytes are a valid value.
                unsafe { core::mem::zeroed() }
            }
        }
    };
    ($name:ident; $($field:ident = $init:expr),+) => {
        impl Default for $name {
            fn default() -> Self {
                Self {
                    $($field: $init,)+
                    // SAFETY: see the first arm.
                    ..unsafe { core::mem::zeroed() }
                }
            }
        }
    };
}

/// `Default` (zeroed, with `sType` set) and `VkTaggedStructure` for a struct
/// that starts with `sType`/`pNext`. Listed fields are embedded structs that
/// need their own `Default` (an embedded tagged struct gets its own `sType`).
macro_rules! vk_tagged {
    ($name:ident, $stype:expr $(; $($field:ident = $init:expr),+)?) => {
        impl Default for $name {
            fn default() -> Self {
                Self {
                    sType: $stype,
                    $($($field: $init,)+)?
                    // SAFETY: see `vk_zeroed_default`.
                    ..unsafe { core::mem::zeroed() }
                }
            }
        }
        // SAFETY: the struct is `#[repr(C)]` and starts with `sType` then `pNext`.
        unsafe impl $crate::VkTaggedStructure for $name {
            const STRUCTURE_TYPE: $crate::VkStructureType = $stype;
        }
    };
}

/// `$name` may appear in the `pNext` chain of `$base` (`structextends`).
macro_rules! vk_extends {
    ($name:ident, $base:ident) => {
        // SAFETY: taken from the registry's `structextends` attribute.
        unsafe impl $crate::VkExtends<$base> for $name {}
    };
}

/// Unions cannot derive `Debug`; print the type name only.
macro_rules! vk_union_debug {
    ($name:ident) => {
        impl core::fmt::Debug for $name {
            fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                f.write_str(concat!(stringify!($name), " { .. }"))
            }
        }
    };
}

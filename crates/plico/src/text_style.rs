//! Shared, compile-time text setters for builders and reactive property editors.

pub(crate) const FAMILY: u8 = 1;
pub(crate) const SIZE: u8 = 2;
pub(crate) const WEIGHT: u8 = 4;
pub(crate) const COLOR: u8 = 8;

pub(crate) fn empty_declarations(value: &u8) -> bool {
    *value == 0
}

impl crate::Style {
    #[doc(hidden)]
    pub fn declare_font_family(&mut self, value: crate::FontFamily) {
        self.font_family = value;
        self.text_declarations |= FAMILY;
    }
    #[doc(hidden)]
    pub fn declare_font_size(&mut self, value: u16) {
        self.font_size = value;
        self.text_declarations |= SIZE;
    }
    #[doc(hidden)]
    pub fn declare_font_weight(&mut self, value: u16) {
        self.font_weight = value;
        self.text_declarations |= WEIGHT;
    }
    #[doc(hidden)]
    pub fn declare_foreground(&mut self, value: crate::Color) {
        self.foreground = value;
        self.text_declarations |= COLOR;
    }
}

/// Generate the common text-style methods with an owned or borrowed receiver.
/// Field names match `Style`; validation remains at the Engine mutation boundary.
#[doc(hidden)]
#[macro_export]
macro_rules! __plico_text_style_methods {
    ($mode:ident $path:tt) => {
        $crate::__plico_text_style_methods!(@catalog $mode $path;
            /// Set the foreground color token.
            color($crate::Color) => declare_foreground;
            /// Set the font size in logical pixels. Zero is invalid.
            font_size(u16) => declare_font_size;
            /// Set the font weight, in the inclusive range 100–900.
            weight(u16) => declare_font_weight;
            /// Select a portable generic font family.
            font_family($crate::FontFamily) => declare_font_family;
            /// Set opacity in the inclusive range 0–1. Non-finite values are invalid.
            opacity(f32) => opacity;
        );
    };
    (@catalog $mode:ident $path:tt; $(
        $(#[$doc:meta])* $name:ident($ty:ty) => $field:ident;
    )*) => {
        $(
            $crate::__plico_text_style_methods!(
                @method $mode $path [$(#[$doc])*] $name($ty) => $field
            );
        )*
    };
    (@set $style:expr, opacity, $value:expr) => { $style.opacity = $value };
    (@set $style:expr, $setter:ident, $value:expr) => { $style.$setter($value) };
    (@method owned ($($path:ident).+) [$(#[$doc:meta])*] $name:ident($ty:ty) => $field:ident) => {
        $(#[$doc])*
        #[inline(always)]
        pub fn $name(mut self, value: $ty) -> Self {
            $crate::__plico_text_style_methods!(@set self.$($path).+, $field, value);
            self
        }
    };
    (@method borrowed ($($path:ident).+) [$(#[$doc:meta])*] $name:ident($ty:ty) => $field:ident) => {
        $(#[$doc])*
        #[inline(always)]
        pub fn $name(&mut self, value: $ty) -> &mut Self {
            $crate::__plico_text_style_methods!(@set self.$($path).+, $field, value);
            self
        }
    };
}

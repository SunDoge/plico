// Single-field setters shared by window options, widget builders and render settings.
// The short form assigns the sole argument to the method's namesake field.
// Parameterless helpers must supply the destination and value explicitly.
// Keep multi-field updates and stateful logic in ordinary methods.
#[doc(hidden)]
#[macro_export]
macro_rules! builder_setters {
    ($(
        $(#[$attr:meta])*
        $name:ident($($arg:ident: $ty:ty),*) $(=> $($field:ident).+ = $value:expr)?;
    )*) => {
        $(
            $(#[$attr])*
            pub fn $name(mut self $(, $arg: $ty)*) -> Self {
                $crate::builder_setters!(@assign self, $name, ($($arg),*) $(, $($field).+ = $value)?);
                self
            }
        )*
    };
    (@assign $this:ident, $name:ident, ($arg:ident)) => {
        $this.$name = $arg
    };
    (@assign $this:ident, $name:ident, $_args:tt, $($field:ident).+ = $value:expr) => {
        $this.$($field).+ = $value
    };
}

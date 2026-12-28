// Single-field setters shared by window options, widget builders and render settings.
// The short form assigns the sole argument to the method's namesake field.
// Parameterless helpers must supply the destination and value explicitly.
// Keep multi-field updates and stateful logic in ordinary methods.
#[doc(hidden)]
#[macro_export]
macro_rules! builder_setters {
    // A composite control may expose part of its inner builder's interface.
    // Forward by value so validation and on-demand binding remain there.
    (via $field:ident {
        $($(#[$attr:meta])* $name:ident($($arg:ident: $ty:ty),*) $(as $method:ident)?;)*
    }) => {
        $(
            $(#[$attr])*
            pub fn $name(mut self $(, $arg: $ty)*) -> Self {
                self.$field = $crate::builder_setters!(@call self.$field, ($($arg),*), $name $(, $method)?);
                self
            }
        )*
    };
    (@call $value:expr, $args:tt, $name:ident, $method:ident) => { $value.$method $args };
    (@call $value:expr, $args:tt, $name:ident) => { $value.$name $args };
    (pub($scope:ident) { $($methods:tt)* }) => {
        $crate::builder_setters!(@define (pub($scope)) $($methods)*);
    };
    (@define ($vis:vis) $(
        $(#[$attr:meta])*
        $name:ident($($arg:ident: $ty:ty),*) $(=> $($field:ident).+ = $value:expr)?;
    )*) => {
        $(
            $(#[$attr])*
            $vis fn $name(mut self $(, $arg: $ty)*) -> Self {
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
    (@$invalid:ident $($input:tt)*) => {
        compile_error!("invalid builder setter");
    };
    ($($methods:tt)*) => {
        $crate::builder_setters!(@define (pub) $($methods)*);
    };
}

// Read-only projections. The default returns the namesake field. Use `=>`
// to borrow or delegate, and keep computations in ordinary methods.
#[doc(hidden)]
#[macro_export]
macro_rules! field_getters {
    (const $receiver:tt; $($fields:tt)*) => {
        $crate::field_getters!(@emit [const] $receiver $($fields)*);
    };
    ($receiver:tt; $($fields:tt)*) => {
        $crate::field_getters!(@emit [] $receiver $($fields)*);
    };
    (@emit $qual:tt $receiver:tt $($(#[$attr:meta])* $name:ident: $ty:ty $(=> $value:expr)?,)*) => {
        $($crate::field_getters!(@field [$(#[$attr])*] $qual $receiver $name: $ty $(=> $value)?);)*
    };
    (@field [$($attr:tt)*] [$($qual:tt)*] ($($this:tt)*) $name:ident: $ty:ty $(=> $value:expr)?) => {
        $($attr)*
        #[inline]
        pub $($qual)* fn $name($($this)*) -> $ty {
            $crate::field_getters!(@get ($($this)*) $name $(=> $value)?)
        }
    };
    (@get $receiver:tt $name:ident => $value:expr) => { $value };
    (@get (&$this:ident) $name:ident) => { $this.$name };
    (@get ($this:ident) $name:ident) => { $this.$name };
}

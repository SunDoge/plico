/// Embed an SVG file relative to the caller. Generated icon sets can also
/// declare independent constants sharing an XML prefix and suffix. Only
/// referenced icons reach the application binary.
#[macro_export]
macro_rules! svg_asset {
    ($path:literal) => {
        $crate::SvgAsset::new(include_str!($path))
    };
    (@lucide_open) => {
        r#"<svg
  xmlns="http://www.w3.org/2000/svg"
  width="24"
  height="24"
  viewBox="0 0 24 24"
  fill="none"
  stroke="currentColor"
  stroke-width="2"
  stroke-linecap="round"
  stroke-linejoin="round"
>
"#
    };
    (@lucide_close) => {
        "</svg>\n"
    };
    (lucide; $($name:ident => $body:literal,)+) => {
        $(pub const $name: $crate::SvgAsset = $crate::SvgAsset::new(concat!(
            $crate::svg_asset!(@lucide_open), $body, $crate::svg_asset!(@lucide_close)
        ));)+
    };
}

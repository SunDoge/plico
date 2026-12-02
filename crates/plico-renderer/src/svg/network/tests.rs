use super::*;

fn parse(body: &str) -> Result<SvgImage, NetworkSvgError> {
    SvgImage::parse_network(
        format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 80 40">{body}</svg>"#)
            .as_bytes(),
    )
}

#[test]
fn gradients_clips_and_local_shapes_render_at_the_declared_size() {
    let image = parse(r##"<defs>
        <linearGradient id="paint"><stop stop-color="blue"/><stop offset="1" stop-color="white"/></linearGradient>
        <clipPath id="bounds"><rect width="32" height="32"/></clipPath>
        <path id="mark" d="M0 0h40v20H0Z"/>
        </defs><use href="#mark" fill="url(#paint)" clip-path="url(#bounds)"/>"##).unwrap();
    assert_eq!(image.size(), [80., 40.]);
    assert!(image.document().0.root().has_children());
}

#[test]
fn network_documents_reject_embedded_content_and_external_references() {
    for body in [
        r#"<image href="fixture.png"/>"#,
        r#"<image href="data:image/png;base64,"/>"#,
        r#"<use href="icons.svg#name"/>"#,
        r#"<foreignObject/>"#,
        r#"<filter id="f"/>"#,
        r##"<g id="group"/><use href="#group"/>"##,
    ] {
        assert!(
            matches!(parse(body), Err(NetworkSvgError::Unsupported { .. })),
            "{body}"
        );
    }
    assert!(SvgImage::parse_network(br#"<!DOCTYPE svg [<!ENTITY name "fixture">]><svg xmlns="http://www.w3.org/2000/svg"/>"#).is_err());
    assert!(SvgImage::parse_network(b"<html/>").is_err());
}

#[test]
fn rejects_over_budget_input_and_canvas_dimensions() {
    assert!(matches!(
        SvgImage::parse_network(&vec![b' '; MAX_BYTES + 1]),
        Err(NetworkSvgError::Limit)
    ));
    let nested = format!("{}{}", "<g>".repeat(MAX_DEPTH), "</g>".repeat(MAX_DEPTH));
    assert!(matches!(parse(&nested), Err(NetworkSvgError::Limit)));
    assert!(parse(&"<path/>".repeat(MAX_NODES as usize)).is_err());
    assert!(matches!(
        SvgImage::parse_network(
            br#"<svg xmlns="http://www.w3.org/2000/svg" width="4097" height="10"/>"#
        ),
        Err(NetworkSvgError::Limit)
    ));
}

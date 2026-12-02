//! Resource-limited SVG decoding for bytes supplied by an untrusted image host.
use super::{SvgImage, usvg};
use std::collections::HashMap;
use usvg::roxmltree::{Document, Node, ParsingOptions};

const MAX_BYTES: usize = 1024 * 1024;
const MAX_NODES: u32 = 8192;
const MAX_DEPTH: usize = 64;
const MAX_SIDE: f32 = 4096.;

/// A network SVG exceeded its display budget or used an unsupported SVG feature.
#[derive(Debug, snafu::Snafu)]
pub enum NetworkSvgError {
    /// The input, XML tree, or intrinsic canvas is too large.
    #[snafu(display("network SVG exceeds its resource budget"))]
    Limit,
    /// This feature cannot be rendered in a self-contained network image.
    #[snafu(display("unsupported network SVG feature: {feature}"))]
    Unsupported {
        /// Name of the rejected feature.
        feature: &'static str,
    },
    /// The input is not a well-formed SVG document.
    #[snafu(display("invalid network SVG: {source}"))]
    Invalid {
        /// Underlying SVG parse error.
        source: usvg::Error,
    },
}

fn geometry(name: &str) -> bool {
    matches!(
        name,
        "path" | "rect" | "circle" | "ellipse" | "line" | "polyline" | "polygon"
    )
}

impl SvgImage {
    /// Parse a self-contained network graphic. Supports geometry, groups, gradients,
    /// clipping and references to local shapes. Images, external references, CSS
    /// stylesheets and features requiring offscreen effect surfaces are rejected.
    pub fn parse_network(bytes: &[u8]) -> Result<Self, NetworkSvgError> {
        use NetworkSvgError::{Invalid, Limit, Unsupported};
        if bytes.len() > MAX_BYTES {
            return Err(Limit);
        }
        let xml = std::str::from_utf8(bytes).map_err(|_| Invalid {
            source: usvg::Error::NotAnUtf8Str,
        })?;
        let options = ParsingOptions {
            nodes_limit: MAX_NODES,
            allow_dtd: false,
            ..Default::default()
        };
        let doc =
            Document::parse_with_options(xml, options).map_err(|e| Invalid { source: e.into() })?;
        let root = doc.root_element().tag_name();
        if root.name() != "svg" || root.namespace() != Some("http://www.w3.org/2000/svg") {
            return Err(Unsupported {
                feature: "non-SVG document",
            });
        }
        let mut ids = HashMap::new();
        let mut uses = Vec::new();
        let mut paint_servers = 0;
        for node in doc.descendants().filter(Node::is_element) {
            if node.ancestors().take(MAX_DEPTH + 1).count() > MAX_DEPTH {
                return Err(Limit);
            }
            let name = node.tag_name().name();
            if matches!(name, "linearGradient" | "radialGradient" | "clipPath") {
                paint_servers += 1;
                if paint_servers > MAX_DEPTH {
                    return Err(Limit);
                }
            }
            if node.ancestors().any(|a| a.tag_name().name() == "clipPath")
                && (node.attribute("clip-path").is_some()
                    || node.attribute("style").is_some()
                    || node.attribute("clipPathUnits") == Some("objectBoundingBox")
                    || name == "use")
            {
                return Err(Unsupported {
                    feature: "indirect clipping",
                });
            }
            if !geometry(name)
                && !matches!(
                    name,
                    "svg"
                        | "g"
                        | "defs"
                        | "desc"
                        | "title"
                        | "linearGradient"
                        | "radialGradient"
                        | "stop"
                        | "clipPath"
                        | "use"
                )
            {
                return Err(Unsupported { feature: "element" });
            }
            if let Some(id) = node.attribute("id")
                && ids.insert(id, node).is_some()
            {
                return Err(Unsupported {
                    feature: "duplicate ID",
                });
            }
            for attr in node.attributes().filter(|a| a.name() == "href") {
                let Some(fragment) = attr.value().strip_prefix('#') else {
                    return Err(Unsupported {
                        feature: "external resource",
                    });
                };
                if name == "use" {
                    uses.push(fragment);
                }
            }
        }
        // Expanding one geometry per use bounds the normalized tree linearly.
        let mut expanded_bytes = bytes.len();
        for id in uses {
            let Some(shape) = ids
                .get(id)
                .filter(|s| geometry(s.tag_name().name()) && !s.children().any(|c| c.is_element()))
            else {
                return Err(Unsupported {
                    feature: "non-geometry use",
                });
            };
            expanded_bytes += shape.range().len();
            if expanded_bytes > MAX_BYTES {
                return Err(Limit);
            }
        }
        let options = usvg::Options {
            image_href_resolver: usvg::ImageHrefResolver {
                resolve_data: Box::new(|_, _, _| None),
                resolve_string: Box::new(|_, _| None),
            },
            ..Default::default()
        };
        let tree = usvg::Tree::from_xmltree(&doc, &options).map_err(|source| Invalid { source })?;
        let size = tree.size();
        if size.width().max(size.height()) > MAX_SIDE {
            return Err(Limit);
        }
        if !tree.filters().is_empty() || !tree.masks().is_empty() || !tree.patterns().is_empty() {
            return Err(Unsupported {
                feature: "offscreen effects",
            });
        }
        Ok(Self::from_tree(tree))
    }
}

#[cfg(test)]
mod tests;

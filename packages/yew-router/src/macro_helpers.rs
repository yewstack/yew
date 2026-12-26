pub use urlencoding::{decode as decode_for_url, encode as encode_for_url};

pub fn encode_path_for_url(path: &str) -> String {
    path.split('/')
        .map(encode_for_url)
        .collect::<Vec<_>>()
        .join("/")
}

use std::collections::HashMap;

use matchit::InsertError;

use crate::Routable;

// re-export Router because the macro needs to access it
pub type Router = matchit::Router<String>;

/// Percent-encodes every segment of `path` the same way, whether or not it is encoded already.
///
/// Browsers report `/über` as `/%C3%BCber`, so paths can only be compared in a common form.
fn normalize_path(path: &str) -> String {
    path.split('/')
        .map(|segment| match decode_for_url(segment) {
            Ok(decoded) => encode_for_url(&decoded).into_owned(),
            // Not valid UTF-8 once decoded, so there is nothing to normalize.
            Err(_) => segment.to_owned(),
        })
        .collect::<Vec<_>>()
        .join("/")
}

/// Same as [`normalize_path`], but leaves the `{param}` and `{*param}` parts of a route alone.
fn normalize_route(route: &str) -> String {
    let mut normalized = String::with_capacity(route.len());
    let mut rest = route;
    while let Some((start, end)) = rest
        .find('{')
        .and_then(|start| Some((start, start + rest[start..].find('}')? + 1)))
    {
        normalized.push_str(&normalize_path(&rest[..start]));
        normalized.push_str(&rest[start..end]);
        rest = &rest[end..];
    }
    normalized.push_str(&normalize_path(rest));
    normalized
}

/// Build a `matchit::Router` from a `Routable` type.
pub fn build_router<R: Routable>() -> Router {
    let mut router = Router::new();
    for path in R::routes() {
        match router.insert(normalize_route(path), path.to_string()) {
            // The macro rejects conflicting routes, so a conflict here means that the same route
            // is also declared in its encoded form. The first one is used for both.
            Ok(()) | Err(InsertError::Conflict { .. }) => {}
            Err(e) => panic!("failed to insert route {path:?}: {e}"),
        }
    }

    router
}

/// Use a `matchit::Router` to match the route of a `Routable`
pub fn recognize_with_router<R: Routable>(router: &Router, pathname: &str) -> Option<R> {
    let pathname = normalize_path(pathname);

    match router.at(&pathname) {
        Ok(matched) => {
            let params: HashMap<&str, &str> = matched.params.iter().collect();
            R::from_path(matched.value, &params).or_else(R::not_found_route)
        }
        Err(_) => R::not_found_route(),
    }
}

// TODO: remove the cfg after wasm-bindgen-test stops emitting the function unconditionally
#![cfg(all(target_arch = "wasm32", any(target_os = "unknown", target_os = "none")))]

use wasm_bindgen_test::{wasm_bindgen_test as test, wasm_bindgen_test_configure};
use yew_router::prelude::*;

wasm_bindgen_test_configure!(run_in_browser);

#[test]
fn router_always_404() {
    #[derive(Routable, Debug, Clone, PartialEq)]
    enum AppRoute {
        #[at("/")]
        Home,
        #[at("/{id}")]
        Article { id: u64 },
        #[at("/404")]
        #[not_found]
        NotFound,
    }

    assert_eq!(
        Some(AppRoute::NotFound),
        AppRoute::recognize("/not/matched/route")
    );
    assert_eq!(
        Some(AppRoute::NotFound),
        AppRoute::recognize("/not-matched-route")
    );
}

#[test]
fn router_trailing_slash() {
    #[derive(Routable, Debug, Clone, PartialEq)]
    enum AppRoute {
        #[at("/")]
        Home,
        #[at("/category/{name}/")]
        Category { name: String },
        #[at("/{id}")]
        Article { id: u64 },
        #[at("/404")]
        #[not_found]
        NotFound,
    }

    assert_eq!(
        Some(AppRoute::Category {
            name: "cooking-recipes".to_string()
        }),
        AppRoute::recognize("/category/cooking-recipes/")
    );

    // Without trailing slash does NOT match a route defined with trailing slash
    assert_eq!(
        Some(AppRoute::NotFound),
        AppRoute::recognize("/category/cooking-recipes")
    );
}

#[test]
fn router_url_encoding() {
    #[derive(Routable, Debug, Clone, PartialEq)]
    enum AppRoute {
        #[at("/")]
        Root,
        #[at("/search/{query}")]
        Search { query: String },
    }

    assert_eq!(
        yew_router::__macro::decode_for_url("/search/a%2Fb/").unwrap(),
        "/search/a/b/"
    );

    assert_eq!(
        Some(AppRoute::Search {
            query: "a/b".to_string()
        }),
        AppRoute::recognize("/search/a%2Fb")
    );
}

#[test]
fn router_wildcard_encoding() {
    #[derive(Routable, Debug, Clone, PartialEq)]
    enum AppRoute {
        #[at("/")]
        Root,
        #[at("/file/{*path}")]
        File { path: String },
        #[at("/user/{id}")]
        User { id: String },
    }

    let route = AppRoute::File {
        path: "docs/guides/getting-started.md".to_string(),
    };
    assert_eq!(route.to_path(), "/file/docs/guides/getting-started.md");

    assert_eq!(
        Some(AppRoute::File {
            path: "docs/guides/getting-started.md".to_string()
        }),
        AppRoute::recognize("/file/docs/guides/getting-started.md")
    );

    let route_special = AppRoute::File {
        path: "docs/my file (1)/notes.txt".to_string(),
    };
    assert_eq!(
        route_special.to_path(),
        "/file/docs/my%20file%20%281%29/notes.txt"
    );

    assert_eq!(
        Some(AppRoute::File {
            path: "docs/my file (1)/notes.txt".to_string()
        }),
        AppRoute::recognize("/file/docs/my%20file%20%281%29/notes.txt")
    );

    let user_route = AppRoute::User {
        id: "a/b".to_string(),
    };
    assert_eq!(user_route.to_path(), "/user/a%2Fb");
}

#[test]
fn router_static_segment_encoding() {
    #[derive(Routable, Debug, Clone, PartialEq)]
    enum AppRoute {
        #[at("/über uns")]
        About,
        #[at("/@{name}/プロフィール")]
        Profile { name: String },
        #[at("/%E6%97%A5%E6%9C%AC")]
        AlreadyEncoded,
        #[at("/{slug}")]
        Page { slug: String },
        #[at("/404")]
        #[not_found]
        NotFound,
    }

    // Browsers report the encoded path
    assert_eq!(
        Some(AppRoute::About),
        AppRoute::recognize("/%C3%BCber%20uns")
    );
    assert_eq!(
        Some(AppRoute::About),
        AppRoute::recognize("/%c3%bcber%20uns")
    );
    assert_eq!(Some(AppRoute::About), AppRoute::recognize("/über uns"));

    // Parameters next to static text are still decoded exactly once
    let profile = AppRoute::Profile {
        name: "50%2F/é".to_string(),
    };
    assert_eq!(profile.to_path(), "/@50%252F%2F%C3%A9/プロフィール");
    assert_eq!(
        Some(profile),
        AppRoute::recognize(
            "/@50%252F%2F%C3%A9/%E3%83%97%E3%83%AD%E3%83%95%E3%82%A3%E3%83%BC%E3%83%AB"
        )
    );

    // Routes that are declared in their encoded form keep working
    assert_eq!(
        Some(AppRoute::AlreadyEncoded),
        AppRoute::recognize("/%E6%97%A5%E6%9C%AC")
    );

    assert_eq!(
        Some(AppRoute::Page {
            slug: "größe".to_string()
        }),
        AppRoute::recognize("/gr%C3%B6%C3%9Fe")
    );

    // Not valid UTF-8
    assert_eq!(Some(AppRoute::NotFound), AppRoute::recognize("/%FF"));
}

#[test]
fn router_static_segment_declared_in_both_forms() {
    #[derive(Routable, Debug, Clone, PartialEq)]
    enum AppRoute {
        #[at("/über")]
        Plain,
        #[at("/%C3%BCber")]
        Encoded,
    }

    assert_eq!(Some(AppRoute::Plain), AppRoute::recognize("/%C3%BCber"));
    assert_eq!(Some(AppRoute::Plain), AppRoute::recognize("/über"));
}

#[test]
fn router_nested() {
    #[derive(Routable, Debug, Clone, PartialEq)]
    enum MainRoute {
        #[at("/")]
        Home,
        #[at("/settings")]
        SettingsRoot,
        #[at("/settings/{*_rest}")]
        Settings { _rest: String },
        #[at("/404")]
        #[not_found]
        NotFound,
    }

    #[derive(Routable, Debug, Clone, PartialEq)]
    enum SettingsRoute {
        #[at("/settings")]
        Profile,
        #[at("/settings/friends")]
        Friends,
        #[at("/settings/theme")]
        Theme,
        #[at("/settings/404")]
        #[not_found]
        NotFound,
    }

    // Static /settings matches the root variant
    assert_eq!(
        Some(MainRoute::SettingsRoot),
        MainRoute::recognize("/settings")
    );

    // Trailing slash is now distinct from no trailing slash
    assert_eq!(
        Some(MainRoute::NotFound),
        MainRoute::recognize("/settings/")
    );

    // Subpaths match the wildcard variant
    assert_eq!(
        Some(MainRoute::Settings {
            _rest: "friends".to_string()
        }),
        MainRoute::recognize("/settings/friends")
    );
    assert_eq!(
        Some(MainRoute::Settings {
            _rest: "theme".to_string()
        }),
        MainRoute::recognize("/settings/theme")
    );

    // Unknown subpath still matches wildcard on the outer router
    assert_eq!(
        Some(MainRoute::Settings {
            _rest: "unknown".to_string()
        }),
        MainRoute::recognize("/settings/unknown")
    );

    // Inner router resolves its own routes
    assert_eq!(
        Some(SettingsRoute::Profile),
        SettingsRoute::recognize("/settings")
    );
    assert_eq!(
        Some(SettingsRoute::Friends),
        SettingsRoute::recognize("/settings/friends")
    );
    assert_eq!(
        Some(SettingsRoute::Theme),
        SettingsRoute::recognize("/settings/theme")
    );

    // Inner router falls back to not_found for unknown subpaths
    assert_eq!(
        Some(SettingsRoute::NotFound),
        SettingsRoute::recognize("/settings/unknown")
    );

    // Unrelated paths hit the outer not_found
    assert_eq!(
        Some(MainRoute::NotFound),
        MainRoute::recognize("/other/path")
    );
}

#[test]
fn router_trailing_slash_distinct_routes() {
    #[derive(Routable, Debug, Clone, PartialEq)]
    enum AppRoute {
        #[at("/")]
        Home,
        #[at("/about")]
        AboutNoSlash,
        #[at("/about/")]
        AboutWithSlash,
        #[at("/404")]
        #[not_found]
        NotFound,
    }

    // Each form matches only its own variant
    assert_eq!(Some(AppRoute::AboutNoSlash), AppRoute::recognize("/about"));
    assert_eq!(
        Some(AppRoute::AboutWithSlash),
        AppRoute::recognize("/about/")
    );

    // to_path preserves trailing slash from the route definition
    assert_eq!("/about", AppRoute::AboutNoSlash.to_path());
    assert_eq!("/about/", AppRoute::AboutWithSlash.to_path());
}

#[test]
fn router_root_not_affected() {
    #[derive(Routable, Debug, Clone, PartialEq)]
    enum AppRoute {
        #[at("/")]
        Home,
        #[at("/other")]
        Other,
    }

    assert_eq!(Some(AppRoute::Home), AppRoute::recognize("/"));
}

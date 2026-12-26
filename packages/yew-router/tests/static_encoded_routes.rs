// TODO: remove the cfg after wasm-bindgen-test stops emitting the function unconditionally
#![cfg(all(target_arch = "wasm32", any(target_os = "unknown", target_os = "none")))]

use std::time::Duration;

use yew::platform::time::sleep;
use yew::prelude::*;
use yew_router::prelude::*;

mod utils;
use utils::*;
use wasm_bindgen_test::{wasm_bindgen_test as test, wasm_bindgen_test_configure};
wasm_bindgen_test_configure!(run_in_browser);

#[derive(Routable, Debug, Clone, PartialEq)]
enum AppRoute {
    #[at("/")]
    Root,
    #[at("/über/{name}")]
    About { name: String },
    #[at("/404")]
    #[not_found]
    NotFound,
}

#[component(Root)]
fn root() -> Html {
    let switch = move |route: AppRoute| match route {
        AppRoute::Root => html! {
            <Link<AppRoute> to={AppRoute::About { name: "a/b".to_string() }}>{"Click me"}</Link<AppRoute>>
        },
        AppRoute::About { name } => html! { <p id="page">{ format!("about {name}") }</p> },
        AppRoute::NotFound => html! { <p id="page">{ "not found" }</p> },
    };
    html! {
        <BrowserRouter>
            <Switch<AppRoute> render={switch} />
        </BrowserRouter>
    }
}

#[test]
async fn link_to_non_ascii_route() {
    yew::Renderer::<Root>::with_root(gloo::utils::document().get_element_by_id("output").unwrap())
        .render();
    sleep(Duration::ZERO).await;
    click("a");
    sleep(Duration::ZERO).await;
    assert_eq!(
        gloo::utils::window().location().pathname().unwrap(),
        "/%C3%BCber/a%2Fb"
    );
    assert_eq!(obtain_result_by_id("page"), "about a/b");
}

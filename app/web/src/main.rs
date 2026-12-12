//! The mkcursor app. The same build runs in browsers and, inside a Tauri
//! shell, on the desktop (`app/desktop`). It reads the images people draw in
//! their own tools and compiles them with the `mkcursor` crate; it never
//! edits art.

mod app;
mod files;
mod host;
mod model;
mod state;
mod views;

fn main() {
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(app::App);
}

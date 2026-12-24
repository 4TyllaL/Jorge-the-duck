#![cfg_attr(not(test), windows_subsystem = "windows")]

mod a11y;
mod audio;
mod bubble;
mod config;
mod debug_mode;
mod diagnostics;
mod dialogue;
mod duck;
mod flyout;
mod gfx;
mod input;
mod instance;
mod menu;
mod persistence;
mod physics;
mod roam;
mod sprite;
mod system;
mod tray;
mod win;
mod window;

fn main() {
    window::run();
}

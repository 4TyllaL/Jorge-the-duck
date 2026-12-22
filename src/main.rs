#![cfg_attr(not(test), windows_subsystem = "windows")]

mod audio;
mod bubble;
mod config;
mod debug_mode;
mod dialogue;
mod duck;
mod flyout;
mod gfx;
mod input;
mod menu;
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

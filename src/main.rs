#![cfg_attr(not(test), windows_subsystem = "windows")]

mod a11y;
mod audio;
mod bubble;
mod clipboard;
mod config;
mod costume;
mod debug_mode;
mod diagnostics;
mod dialogue;
mod duck;
mod flyout;
mod gfx;
mod hotkey;
mod input;
mod instance;
mod menu;
mod note;
mod pause;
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

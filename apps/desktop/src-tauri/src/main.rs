// Evita a janela de console extra no Windows em builds de release. Não remova.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    dubsim_desktop_lib::run()
}

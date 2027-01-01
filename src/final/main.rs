//! jazz: the desktop program (SDL2 window, terminal, headless tests).
use jazz_game::{configure, extract, list, port};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(|a| a.as_str()) == Some("--extract") {
        extract::run(&args[2..]);
    }
    baseline::app::run(baseline::app::Integration {
        list,
        configure,
        install: |m| {
            m.trap = Some(port::trap);
            port::install(m);
        },
        report: port::report,
        own_drivers: true,
        call_near: Some(port::call_near),
        call_far: Some(port::call_far),
        nested: |m| port::state(m).is_some_and(|p| p.call_depth > 0),
    });
}

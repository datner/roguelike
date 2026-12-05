//! Windowed frontend entry point: CLI args and wiring.

use std::path::PathBuf;
use std::process::ExitCode;

use front::title::Setup;
use gui::app::App;

struct Args {
    seed: Option<u64>,
    data_dir: PathBuf,
    /// Plays this character straight away instead of opening on the menu.
    character: Option<String>,
    saves_dir: Option<PathBuf>,
    /// Starts with every motion off.
    still: bool,
    /// Starts with the sound muted.
    mute: bool,
    /// A throwaway game beside a bottom's guardian.
    bottom: bool,
}

fn default_data_dir() -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../data"))
}

fn parse_args() -> Args {
    let mut parsed = Args {
        seed: None,
        data_dir: default_data_dir(),
        character: None,
        saves_dir: None,
        still: false,
        mute: false,
        bottom: false,
    };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--seed" => {
                if let Some(value) = args.next() {
                    parsed.seed = value.parse::<u64>().ok();
                }
            }
            "--data" => {
                if let Some(value) = args.next() {
                    parsed.data_dir = PathBuf::from(value);
                }
            }
            "--character" => {
                if let Some(value) = args.next() {
                    parsed.character = Some(value);
                }
            }
            "--saves" => {
                if let Some(value) = args.next() {
                    parsed.saves_dir = Some(PathBuf::from(value));
                }
            }
            "--still" => parsed.still = true,
            "--mute" => parsed.mute = true,
            "--bottom" => parsed.bottom = true,
            _ => {}
        }
    }
    parsed
}

fn main() -> ExitCode {
    let args = parse_args();
    let Some(saves_dir) = args.saves_dir.or_else(front::saves::default_dir) else {
        eprintln!("No data directory on this platform; pass --saves <dir>.");
        return ExitCode::FAILURE;
    };
    let setup = Setup {
        data_dir: args.data_dir,
        saves_dir,
        seed: args.seed,
    };
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Those Who Came")
            .with_inner_size([1360.0, 920.0]),
        ..Default::default()
    };
    let (character, still, mute) = (args.character, args.still, args.mute);
    let bottom = args.bottom;
    let ran = eframe::run_native(
        "Those Who Came",
        options,
        Box::new(|creation| {
            gui::theme::apply(&creation.egui_ctx);
            let mut app = App::new(setup, character);
            if bottom {
                app.open_bottom();
            }
            app.set_still(still);
            app.set_sound(gui::sound::device::open(mute));
            Ok(Box::new(app))
        }),
    );
    match ran {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("Window error: {err}");
            ExitCode::FAILURE
        }
    }
}

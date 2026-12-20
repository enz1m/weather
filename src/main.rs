#![forbid(unsafe_code)]
mod about;
mod app;
mod art;
mod center;
mod coast;
mod deadline;
mod i18n;
mod layout;
mod metrics;
mod model;
mod provider;
mod storage;
#[cfg(test)]
mod tests;
mod view;
const APP_ID: &str = "dev.enzim.Weather";
fn main() -> iced::Result {
    let localizer = i18n::from_environment();
    localizer.clone().scope(|| run(localizer))
}

fn run(localizer: enzui_core::localization::Localizer) -> iced::Result {
    use enzui_widgets::{
        app_shell::{DesktopApplicationIdentity, ShellLayout},
        single_instance::{InstanceStart, SingleInstance},
    };

    let mut theme = None;
    let mut offline = false;
    let mut standalone = false;
    let mut reduced = false;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--offline" => offline = true,
            "--standalone" => standalone = true,
            "--check-local" => {
                center::diagnose();
                return Ok(());
            }
            "--light" => theme = Some(false),
            "--dark" => theme = Some(true),
            "--reduce-motion" => reduced = true,
            "--version" => {
                println!("enzim-weather {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            "--check" => {
                if !provider::available()
                    || jiff::tz::TimeZone::get("Europe/Oslo").is_err()
                    || !art::Art::all_animated()
                {
                    eprintln!(
                        "{}",
                        i18n::tr("Check curl HTTPS support, timezone data and scene assets.")
                    );
                    std::process::exit(1)
                }
                println!("{}", i18n::cli_ready(env!("CARGO_PKG_VERSION")));
                return Ok(());
            }
            "-h" | "--help" => {
                println!(
                    "{}",
                    i18n::tr(
                        "Usage: enzim-weather [--offline] [--standalone] [--light | --dark] [--reduce-motion] [--check | --check-local | --version]"
                    )
                );
                return Ok(());
            }
            _ => {
                eprintln!("{}", i18n::tr("Unknown option. Use enzim-weather --help."));
                std::process::exit(2)
            }
        }
    }
    let owner = match SingleInstance::start(APP_ID) {
        InstanceStart::Forwarded => return Ok(()),
        InstanceStart::Owner(o, _) => std::sync::Mutex::new(Some(o)),
    };
    let has = |name: &str| std::env::var_os(name).is_some_and(|s| !s.is_empty());
    if !(has("WAYLAND_DISPLAY") || has("WAYLAND_SOCKET") || cfg!(feature = "x11") && has("DISPLAY"))
    {
        eprintln!(
            "{}",
            i18n::tr(
                "Weather needs a graphical session. Use enzim-weather --check for a headless self-check."
            )
        );
        std::process::exit(1)
    }
    let id = DesktopApplicationIdentity::new(APP_ID).expect("valid Weather identity");
    let window = id.apply_to_window_settings(iced::window::Settings {
        size: app::SIZE,
        min_size: Some(app::MIN),
        exit_on_close_request: false,
        ..id.window_settings(ShellLayout::TitlebarContent)
    });
    enzui_widgets::app_setup::run_with_services(
        iced::application(
            move || {
                let instance = owner
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .take()
                    .unwrap_or_else(SingleInstance::standalone);
                let (mut weather, task) = app::Weather::new(instance, theme, reduced, offline);
                weather.local.standalone = standalone;
                (weather, task)
            },
            app::Weather::update,
            view::root,
        )
        .fonts(art::POSTCARD_FONTS)
        .title(|_: &app::Weather| i18n::tr("Weather"))
        .theme(app::Weather::theme)
        .subscription(app::Weather::subscription)
        .window(window),
        enzui_widgets::app_setup::AppServices::default().localizer(localizer),
    )
}

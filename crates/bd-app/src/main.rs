//! BD Maker : studio de bandes dessinées assisté par IA.

mod app;
mod images;
mod page_view;
mod palette;
mod recent;
mod theme;
mod view;

use app::App;

fn main() -> iced::Result {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "warn,bd_app=info,bd_store=info".into()),
        )
        .init();

    iced::application(App::boot, App::update, App::view)
        .title(App::title)
        .subscription(App::subscription)
        .theme(|_: &App| theme::theme())
        .font(theme::INTER_REGULAR)
        .font(theme::INTER_SEMIBOLD)
        .font(theme::INTER_BOLD)
        .default_font(theme::FONT)
        .window_size((1360.0, 860.0))
        .exit_on_close_request(false)
        .run()
}

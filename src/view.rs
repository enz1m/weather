//! The illustrated sky is local artwork. Temperature, condition and controls are native widgets.
use crate::{
    app::{Credit, Msg, Page, Weather},
    i18n::{self, tr},
    layout::{ForecastLayout, Mode, SPLIT_GAP, gutter},
    metrics::Mark,
    model::*,
};
use enzui_core::{
    action_overflow::Descriptor,
    semantics::{Role, Semantics, Toggle},
};
use enzui_widgets::{
    action_bar::ActionItem,
    app_shell::{ShellLayout, ShellTokens, enz_app_shell},
    button::{ButtonKind as Kind, ButtonSize, enz_button},
    enz_text::{TextTone, enz_text},
    focus_button::{FocusStatus, focus_button},
    icon::{IconTone, enz_icon, enz_icon_from_handle},
    link::{LinkSize, enz_link},
    list_row_surface::enz_list_row_surface,
    scroll_view::enz_scroll_view,
    text_field::TextFieldSize,
    theme_lookup::palette,
    title_bar::enz_title_bar,
    toolbar_icon::{ToolbarIconTokens, enz_toolbar_icon},
    view_switcher::{SwitcherPage, enz_view_switcher},
    view_that_fits::enz_view_that_fits,
    window_title::WindowTitleTokens,
};
use iced::{
    Alignment, Color, Element, Fill, Font, Length,
    advanced::widget::Id,
    font,
    widget::{Space, button, column, container, row, rule, stack, svg, text},
};
type El<'a> = Element<'a, Msg>;
/// A text size of this app at the desktop text size.
fn px(size: f32) -> f32 {
    enzui_theme::text_scale::effective().apply_px(size)
}
fn title<'a>(s: impl Into<String>, size: f32) -> El<'a> {
    text(s.into())
        .size(px(size))
        .font(Font {
            weight: font::Weight::Semibold,
            ..Font::default()
        })
        .wrapping(text::Wrapping::None)
        .ellipsis(text::Ellipsis::End)
        .into()
}
fn sub<'a>(s: impl Into<String>) -> El<'a> {
    text(s.into())
        .size(px(12.))
        .style(|t| text::Style {
            color: Some(palette(t).text_muted),
        })
        .into()
}
fn fine<'a>(s: impl Into<String>) -> El<'a> {
    text(s.into())
        .size(px(11.))
        .wrapping(text::Wrapping::None)
        .ellipsis(text::Ellipsis::End)
        .style(|t| text::Style {
            color: Some(palette(t).text_muted),
        })
        .into()
}
fn panel<'a>(content: impl Into<El<'a>>) -> El<'a> {
    container(content)
        .width(Fill)
        .padding([9., 11.])
        .style(|t| container::Style {
            background: Some(palette(t).surface.into()),
            border: iced::border::rounded(15.),
            ..Default::default()
        })
        .into()
}
fn btn<'a>(s: impl Into<String>, id: &'static str, msg: Msg, accent: bool) -> El<'a> {
    enz_button(s.into(), msg)
        .kind(if accent { Kind::Accent } else { Kind::Ghost })
        .size(ButtonSize::Lg)
        .id(Id::new(id))
        .into_element()
}
fn icon<'a>(glyph: &'static str, label: &str, id: &'static str, msg: Msg, on: bool) -> El<'a> {
    enz_toolbar_icon(glyph, msg)
        .aria_label(label.to_owned())
        .tooltip("")
        .enabled(on)
        .id(Id::new(id))
        .into_element()
}
fn credit<'a>(a: &Weather, c: Credit, name: impl Into<String>, id: &'static str) -> El<'a> {
    enz_link(name, c.url(), move |_| Msg::Link(c))
        .size(LinkSize::Sm)
        .enabled(!a.offline)
        .id(Id::new(id))
        .into_element()
}
fn footer(a: &Weather) -> El<'_> {
    container(
        row![
            credit(a, Credit::Api, "Open-Meteo", "source"),
            fine("·"),
            credit(a, Credit::Locations, "GeoNames", "locations"),
            fine("·"),
            credit(a, Credit::Licence, "CC BY 4.0", "licence")
        ]
        .align_y(Alignment::Center)
        .spacing(7)
        .mirrored(i18n::rtl()),
    )
    .center_x(Fill)
    .padding([6, 0])
    .into()
}
fn pinned<'a>(id: &'static str, control: impl Fn() -> El<'a> + 'a) -> ActionItem<'a, Msg> {
    ActionItem::new(Descriptor::new(id).pinned(), move || {
        container(control()).center(32.).into()
    })
}

fn location_line(city: &str, country: Option<&str>, elide_city: bool) -> El<'static> {
    let tokens = WindowTitleTokens::default();
    let city = enz_text(city.to_owned())
        .size_px(tokens.title_size)
        .weight_rung(enzui_theme::WeightRung::Bold)
        .single_line_elided();
    let mut line = row![if elide_city { city.full_width() } else { city }]
        .spacing(7.)
        .align_y(Alignment::Center);
    if let Some(country) = country {
        line = line.push(
            enz_text(country.to_owned())
                .size_px(tokens.subtitle_size)
                .weight_rung(enzui_theme::WeightRung::Medium)
                .tone(TextTone::Muted)
                .single_line_elided(),
        );
    }
    line.into()
}

pub fn root(a: &Weather) -> El<'_> {
    crate::about::INFO.host(a.about_open, main_view(a), Msg::AppAbout)
}
fn main_view(a: &Weather) -> El<'_> {
    enz_app_shell(move || body(a))
        .layout(ShellLayout::TitlebarContent)
        .tokens(ShellTokens::default().gap(0.))
        .titlebar(move || {
            let mut items = Vec::new();
            if a.page == Page::Home
                && let Some(place) = &a.saved.current
            {
                items.push(pinned("weather.favorite", move || {
                    favorite(a, a.favorite(place.id))
                }));
                items.push(pinned("weather.refresh", move || {
                    if a.job.is_some() {
                        icon(
                            "x",
                            &tr("Cancel forecast refresh"),
                            "cancel",
                            Msg::Cancel,
                            true,
                        )
                    } else {
                        icon(
                            "refresh-cw",
                            &tr("Refresh forecast"),
                            "refresh",
                            Msg::Refresh,
                            !a.offline,
                        )
                    }
                }));
                items.push(pinned("weather.places", move || {
                    icon(
                        "search",
                        &tr("Find a city"),
                        "open-places",
                        Msg::Places,
                        true,
                    )
                }));
            }
            items.extend([
                ActionItem::icon(
                    "weather.units",
                    "thermometer",
                    tr(if a.saved.us {
                        "Use °C & km/h"
                    } else {
                        "Use °F & mph"
                    }),
                    Msg::Units,
                ),
                ActionItem::icon(
                    "weather.motion",
                    "wind",
                    tr(if a.saved.reduced {
                        "Follow system motion"
                    } else {
                        "Reduce motion"
                    }),
                    Msg::Reduce,
                ),
                ActionItem::icon(
                    "weather.info",
                    "info",
                    tr(if a.local.state == crate::center::State::Active {
                        "Data & privacy · Agent access on"
                    } else {
                        "Data & privacy"
                    }),
                    Msg::Info,
                ),
            ]);
            items.push(crate::about::INFO.action(Msg::AppAbout(
                enzui_widgets::about_dialog::AboutAction::Show,
            )));
            let mut bar = enz_title_bar()
                .actions(items, Msg::Menu)
                .action_inline_limit(0)
                .overflow_open(a.menu)
                .action_dismiss(Msg::HideMenu)
                .action_menu_id_prefix("weather-menu")
                .action_overflow_trigger_id(Id::new("weather-overflow"))
                .id("weather-titlebar");

            if a.can_go_back() {
                bar = bar.leading(
                    enz_toolbar_icon("navigation.back", Msg::Back)
                        .size(30., 16.)
                        .hover_fill_inset(2.)
                        .aria_label(tr("Back"))
                        .tooltip("")
                        .id(Id::new("back"))
                        .into_element(),
                );
            }

            match (a.page, &a.saved.current) {
                (Page::Home, Some(p)) => {
                    let location = enz_view_that_fits(vec![
                        Box::new(move || location_line(&p.name, Some(&p.country), false)),
                        Box::new(move || location_line(&p.name, p.short_country(), false)),
                        Box::new(move || location_line(&p.name, p.short_country(), true)),
                    ])
                    .into_element();
                    let location = container(location)
                        .id(Id::new("location-title"))
                        .width(Fill);
                    bar = bar.push(
                        iced::widget::tooltip(
                            location,
                            container(text(format!("{}, {}", p.name, p.country)).size(px(12.)))
                                .width(Length::Shrink.max(260.))
                                .padding(8.),
                            iced::widget::tooltip::Position::Bottom,
                        )
                        .style(container::rounded_box),
                    );
                    bar.fluid_content(62.).into_element()
                }
                (Page::Info, _) => bar.title(tr("Data & privacy")).into_element(),
                (_, _) => bar.title(tr("Find a city")).into_element(),
            }
        })
        .on_close(Msg::Close)
        .on_window_gesture(Msg::Window)
        .into_element()
}

fn body(a: &Weather) -> El<'_> {
    let mut main = column![].spacing(9).width(Fill);
    if a.store_warning {
        main = main.push(sub(tr("Session only · local storage unavailable")))
    }
    if a.offline {
        main = main.push(sub(tr("Offline mode · saved forecasts only")))
    }
    let layout = ForecastLayout::new(a.window);
    let content_width = if a.page == Page::Home {
        layout.total
    } else {
        ForecastLayout::page_width(a.window)
    };
    main = main.push(match a.page {
        Page::Places => places(a),
        Page::Info => info(a),
        Page::Home => home(a, layout),
    });
    let content = container(container(main).width(Length::Fill.max(content_width))).center_x(Fill);
    let id = match a.page {
        Page::Home => "forecast-view",
        Page::Info => "info-view",
        Page::Places => "places-view",
    };
    let scroll = enz_scroll_view(content)
        .id(Id::new(id))
        .insets(
            gutter(),
            gutter(),
            if a.page == Page::Home { 1. } else { 6. },
            5.,
        )
        .into_element();
    column![scroll, footer(a)].height(Fill).into()
}
fn center_panel(a: &Weather) -> Option<El<'_>> {
    use crate::center::State;
    let (label, button, enable) = match a.local.state {
        State::Hidden => return None,
        State::Off => (tr("Agent access · Off"), tr("Allow requests"), true),
        State::Connecting => (tr("Connecting…"), tr("Cancel"), false),
        State::Active => (tr("Agent access · On"), tr("Turn off"), false),
        State::Lost => (tr("Disconnected"), tr("Retry"), true),
    };
    let action = btn(button, "agent-access", Msg::Share(enable), false);
    Some(panel(column![
        row![title(label,14.),Space::new().width(Fill),action].align_y(Alignment::Center),
        sub(tr("MCP Center asks before each read. Agents get this forecast, not place names or coordinates. They may send it elsewhere.")),
        sub(tr("Access ends when you switch places or quit."))
    ].spacing(5)))
}
fn info(a: &Weather) -> El<'_> {
    let clear = if a.confirm {
        let actions = row![
            btn(tr("Cancel"), "keep", Msg::Confirm(false), false),
            btn(tr("Clear all"), "forget", Msg::Forget, true)
        ]
        .spacing(8);
        panel(
            column![
                sub(tr(
                    "Remove all saved places and forecasts from this device?"
                )),
                actions,
            ]
            .spacing(7),
        )
    } else {
        btn(
            tr("Clear saved places & forecasts…"),
            "clear",
            Msg::Confirm(true),
            false,
        )
    };
    column![].extend(center_panel(a)).extend([
        title(tr("Forecasts by Open-Meteo"),15.),
        sub(tr("Model estimates, not station readings. Values are rounded and converted locally. Times follow the forecast location. Place names come from GeoNames. Data: CC BY 4.0.")),
        sub(tr("The free service is for noncommercial use. This is not an emergency alert service.")),
        credit(a, Credit::Terms, tr("Service terms"), "terms"),
        rule::horizontal(1).into(),
        title(tr("Only when you ask"),15.),
        sub(tr("Search sends the city name. Choosing a place or refreshing sends its coordinates rounded to two decimals. No GPS, IP lookup or analytics. The service sees your connection address.")),
        sub(tr(if a.local.state == crate::center::State::Hidden {"Cities and forecasts stay on this device. Refresh manually. A forecast is marked old 30 minutes after download or 45 minutes after model time, whichever comes first. Expired data is hidden."}else{"Weather stores forecasts locally. Refresh manually. A forecast is marked old 30 minutes after download or 45 minutes after model time, whichever comes first. Expired data is hidden."})),
        sub(tr("Ctrl+F  Find city     Ctrl+R  Refresh     Ctrl+U  Units")),
        clear,
    ]).spacing(11).into()
}
pub(super) fn scene<'a>(a: &'a Weather, k: &str, day: bool, w: f32, label: &str) -> El<'a> {
    crate::coast::view(a.art.scene(k, day), k, w, label, a.animate(), a.reduce())
}
fn places(a: &Weather) -> El<'_> {
    let empty = a.results.is_none() && a.saved.favorites.is_empty() && a.saved.current.is_none();
    let mut all = column![].spacing(11);
    if empty {
        let w = ForecastLayout::page_width(a.window);
        let daylight = !palette(&a.theme()).is_dark();
        let pic = scene(
            a,
            "fair",
            daylight,
            w,
            &tr(if daylight {
                "Sun and cloud over the lake"
            } else {
                "Moon and cloud over the lake"
            }),
        );
        let front = container(
            column![
                postcard(
                    tr("Weather"),
                    if w < 345. { 25. } else { 31. },
                    true,
                    daylight
                ),
                postcard(tr("Choose a city"), 15., false, daylight)
            ]
            .spacing(3),
        )
        .padding([0, 18])
        .center_y(w * 340. / 760.)
        .width(Fill);
        all = all.push(stack![pic, front]);
    }
    if !a.offline {
        let action = if a.job.is_some() {
            enz_toolbar_icon("x", Msg::Cancel)
                .aria_label(tr("Cancel city search"))
                .tooltip("")
                .id(Id::new("cancel"))
        } else {
            // The field already carries the magnifier.
            let go = if i18n::rtl() {
                "arrow-left"
            } else {
                "arrow-right"
            };
            enz_toolbar_icon(go, Msg::Submit)
                .aria_label(tr("Search for this city"))
                .tooltip("")
                .id(Id::new("submit"))
        }
        .size(30., 16.)
        .hover_fill_inset(2.)
        .into_element();
        let field = enzui_widgets::search_field::enz_search_field(&a.query, Msg::Query)
            .placeholder(tr("City name"))
            .id(Id::new("query"))
            .responsive(false)
            .size(TextFieldSize::Lg)
            .on_submit(if a.job.is_some() {
                Msg::Cancel
            } else {
                Msg::Submit
            })
            .into_element();
        all = all.push(
            container(row![field, action].spacing(4).align_y(Alignment::Center))
                .id(Id::new("search-frame"))
                .width(Fill),
        );
        if empty {
            all=all.push(sub(tr("Search sends a city name to Open-Meteo. Choose a result to share its rounded city coordinates.")))
        }
        if a.job.is_some() {
            all = all.push(sub(tr("Looking up places…")))
        }
    }
    if let Some(note) = &a.note {
        all = all.push(sub(note))
    }
    let search = a.results.is_some();
    let items = a.results.as_deref().unwrap_or(&a.saved.favorites);
    if items.is_empty() {
        if search {
            all = all.push(panel(
                column![
                    title(tr("No places found"), 15.),
                    sub(tr("Check the spelling or try a nearby city."))
                ]
                .spacing(4),
            ))
        } else if a.offline {
            all = all.push(sub(tr(
                "No saved places. Restart without --offline to search.",
            )))
        }
    } else if a.job.is_none() {
        all = all.push(title(
            tr(if search { "Choose a city" } else { "Saved" }),
            14.,
        ));
        let mut list = column![].spacing(3);
        for p in items {
            let content = row![
                column![title(&p.name, 15.), sub(p.area())]
                    .width(Fill)
                    .spacing(2),
                enz_icon("navigation.forward")
                    .size(14.)
                    .tint_theme_tone(IconTone::Muted)
                    .into_element()
            ]
            .align_y(Alignment::Center)
            .mirrored(i18n::rtl())
            .spacing(6)
            .padding([6., 0.]);
            let city = enz_list_row_surface(content, Msg::Select(p.clone()))
                .id(Id::from(format!("place-{}", p.id)))
                .label(i18n::forecast_for(&p.name, &p.area()))
                .outer_gutter(0.)
                .content_padding(5.)
                .content_height(true)
                .into_element();
            list = list.push(if search {
                city
            } else {
                // Remove and select are siblings, so neither captures the other's press.
                row![
                    city,
                    enz_toolbar_icon("star-off", Msg::Remove(p.id))
                        .aria_label(i18n::unsave(&p.name))
                        .tooltip(tr("Remove from favorites"))
                        .id(Id::from(format!("remove-{}", p.id)))
                        .into_element(),
                ]
                .align_y(Alignment::Center)
                .spacing(4)
                .into()
            });
        }
        all = all.push(panel(list));
        if search {
            all = all.push(sub(tr(
                "Selecting a city sends its rounded coordinates to Open-Meteo.",
            )))
        }
    }
    all.into()
}
fn postcard<'a>(s: impl Into<String>, size: f32, bold: bool, day: bool) -> El<'a> {
    text(s.into())
        .size(size)
        .color(if day {
            Color::from_rgb8(35, 51, 72)
        } else {
            Color::from_rgb8(253, 247, 235)
        })
        .font(Font {
            family: font::Family::Name("Fredoka"),
            weight: if bold {
                font::Weight::Semibold
            } else {
                font::Weight::Medium
            },
            ..Font::default()
        })
        .line_height(text::LineHeight::Relative(1.12))
        .into()
}

fn favorite<'a>(a: &'a Weather, saved: bool) -> El<'a> {
    let shape = if saved {
        enz_icon_from_handle(a.art.star_filled())
            .size(17.)
            .into_element()
    } else {
        enz_icon("star").size(17.).into_element()
    };
    let label = tr(if saved {
        "Remove from favorites"
    } else {
        "Save place"
    });
    let star = focus_button(shape, Msg::Star)
        .outset_focus_ring(true)
        .reduced_motion(a.reduce())
        .id(Id::new("star"))
        .padding(6.5)
        .semantics(
            Semantics::new(Role::Button)
                .label(label.clone())
                .toggled(if saved { Toggle::True } else { Toggle::False })
                .default_action(),
        )
        .style_focus(|t, state| {
            let tokens = ToolbarIconTokens::from_palette(&palette(t));
            let ink = match state {
                FocusStatus::Pressed => tokens.pressed_background,
                FocusStatus::Hovered => tokens.hover_background,
                _ => Color::TRANSPARENT,
            };
            button::Style {
                background: Some(ink.into()),
                border: iced::border::rounded(15.),
                text_color: tokens.icon_color,
                ..Default::default()
            }
        });
    iced::widget::tooltip(
        star,
        container(text(label).size(px(12.))).padding(5),
        iced::widget::tooltip::Position::Top,
    )
    .style(iced::widget::container::rounded_box)
    .into()
}

fn home(a: &Weather, layout: ForecastLayout) -> El<'_> {
    if a.saved.current.is_none() {
        return places(a);
    }
    let active = a.job.is_some();
    let mut all = column![].spacing(9);
    if let Some(note) = &a.note {
        all = all.push(sub(note))
    }
    let cache = a.saved.selected();
    let Some(s) = cache.filter(|s| s.age(a.now) < EXPIRED) else {
        let label = if active {
            tr("Getting the weather…")
        } else if cache.is_some() {
            tr("Forecast expired")
        } else {
            tr("No forecast yet")
        };
        let mut flow = column![title(label, 17.)].spacing(8);
        if !active {
            flow = flow
                .push(sub(if a.offline {
                    tr("Connect to refresh this city.")
                } else {
                    tr("Refresh, or use search to choose another city.")
                }))
                .push(btn(tr("Find a city"), "find", Msg::Places, false))
        }
        return all.push(panel(flow)).into();
    };
    let f = &s.forecast;
    let tz = f.tz();
    let is_old = s.age(a.now) >= FRESH;
    let w = layout.current;
    let timestamp = if is_old {
        i18n::old_forecast(&i18n::date_time(f.current.time, &tz))
    } else {
        i18n::forecast_time(
            &i18n::weekday(f.current.time, &tz),
            &i18n::time(f.current.time, &tz),
        )
    };
    let updated = if is_old {
        i18n::saved_at(&i18n::time(s.at, &tz))
    } else {
        i18n::updated_at(&i18n::time(s.at, &tz))
    };
    let status =
        row![fine(timestamp), Space::new().width(Fill), fine(updated)].align_y(Alignment::Center);
    let mut current = if layout.mode != Mode::Tabs || a.tab == 0 {
        column![hero(a, f, w), status, facts(a, f, layout)]
            .spacing(9)
            .width(Fill)
    } else {
        let c = &f.current;
        let summary = i18n::current_summary(
            &temp(c.temperature_2m, a.saved.us),
            if a.saved.us { "F" } else { "C" },
            &condition(c.weather_code, c.is_day == 1).1,
        );
        column![
            container(
                row![
                    container(glyph(a, c.weather_code, c.is_day == 1, 32.))
                        .id(Id::new("condition-glyph")),
                    container(title(summary, 16.)).id(Id::new("condition-text"))
                ]
                .spacing(7)
                .align_y(Alignment::Center)
                .mirrored(i18n::rtl()),
            )
            .id(Id::new("condition-summary")),
            status
        ]
        .spacing(4)
        .width(Fill)
    };
    match layout.mode {
        Mode::Split => {
            current = current.push(hourly(a, f, layout));
            all.push(
                row![
                    container(current).width(layout.current),
                    container(column![title(tr("Seven days"), 16.), week(a, f, layout)].spacing(9))
                        .width(Fill),
                ]
                .spacing(SPLIT_GAP),
            )
            .into()
        }
        Mode::Stack => all
            .push(current)
            .push(hourly(a, f, layout))
            .push(title(tr("Seven days"), 16.))
            .push(week(a, f, layout))
            .into(),
        Mode::Tabs => {
            let switch = enz_view_switcher(
                vec![
                    SwitcherPage::new("hours", tr("Hourly")),
                    SwitcherPage::new("days", tr("7 days")),
                ],
                a.tab,
                Msg::Tab,
            )
            .tab_id_prefix("forecast")
            .size(TextFieldSize::Sm)
            .stretch(true)
            .aria_label(tr("Forecast view"));
            all.push(current)
                .push(switch)
                .push(if a.tab == 0 {
                    hourly(a, f, layout)
                } else {
                    week(a, f, layout)
                })
                .into()
        }
    }
}
fn hero<'a>(a: &'a Weather, f: &Forecast, w: f32) -> El<'a> {
    let c = &f.current;
    let d = &f.daily;
    let us = a.saved.us;
    let day = c.is_day == 1;
    let (k, name) = condition(c.weather_code, day);
    let small = w < 350.;
    let unit = if us { "F" } else { "C" };
    let t = temp(c.temperature_2m, us);
    let scale = (w / 380.).clamp(0.79, 1.45);
    // The picture keeps its size, so the lines beside the temperature grow only as far as they fit.
    let line = scale * px(1.).clamp(1., 1.3);
    let one_line = w * 0.87 / name.chars().count().max(1) as f32;
    let name_size = (20. * line).min(one_line).max(20. * scale);
    let text = column![
        container(
            row![
                container(postcard(t, 51. * scale, true, day)).id(Id::new("temperature-value")),
                container(postcard(unit, 18. * scale, true, day))
                    .padding(iced::Padding::ZERO.top(5. * scale))
                    .id(Id::new("temperature-symbol"))
            ]
            .spacing(2.)
            .align_y(Alignment::Start)
            .mirrored(i18n::rtl()),
        )
        .id(Id::new("temperature-unit")),
        postcard(&name, name_size, true, day),
        postcard(
            i18n::feels_like(&temp(c.apparent_temperature, us)),
            14. * line,
            false,
            day
        ),
        postcard(
            i18n::high_low(
                &temp(d.temperature_2m_max[0], us),
                &temp(d.temperature_2m_min[0], us)
            ),
            13. * line,
            true,
            day
        )
    ]
    .spacing(if small { 3. } else { 5. });
    let front = container(text)
        .padding(iced::Padding::ZERO.left(if small { 13. } else { 19. }))
        .center_y(w * 340. / 760.)
        .width(w * 0.53);
    container(stack![scene(a, k, day, w, &name), front])
        .id(Id::new("postcard"))
        .width(Fill)
        .into()
}
fn facts<'a>(a: &Weather, f: &Forecast, layout: ForecastLayout) -> El<'a> {
    let cell = |key: &'static str, glyph, label: String, data: String| {
        // Larger text already grows the values, so narrow cells start smaller.
        let size = (layout.current / 23. / px(1.)).clamp(14., 18.);
        // Larger text needs the width where the longest value is.
        let portion = if px(1.) > 1. {
            label.chars().count().max(data.chars().count()) as u16
        } else {
            1
        };
        let compact_label = layout.current < 460. && label.chars().count() > 11;
        let icon_size = if compact_label {
            16.
        } else if layout.current < 350. {
            21.
        } else {
            24.
        };
        let label_el: El<'_> = if compact_label {
            text(label)
                .size(px(10.5))
                .wrapping(text::Wrapping::None)
                .style(|t: &iced::Theme| text::Style {
                    color: Some(palette(t).text_muted),
                })
                .into()
        } else {
            fine(label)
        };
        let r = container(
            row![a.art.marks.icon(glyph, icon_size), label_el]
                .spacing(if compact_label { 2 } else { 4 })
                .align_y(Alignment::Center),
        )
        .id(Id::from(format!("metric-{key}-label")));
        let r = container(r).center_x(Fill);
        let val =
            container(container(title(data, size)).id(Id::from(format!("metric-{key}-value"))))
                .center_x(Fill);
        container(column![r, val].spacing(3).width(Fill))
            .width(Length::FillPortion(portion))
            .id(Id::from(format!("metric-{key}")))
    };
    let h = f.current.relative_humidity_2m;
    let (wind_icon, direction) = Mark::wind(f.current.wind_speed_10m, f.current.wind_direction_10m);
    let mut speed = wind(f.current.wind_speed_10m, a.saved.us);
    if let Some(direction) = direction {
        speed.push(' ');
        speed.push_str(&direction);
    }
    let (sun, label, value) = Mark::daylight(f);
    panel(
        container(
            row![
                cell(
                    "humidity",
                    Mark::humidity(h),
                    tr("Humidity"),
                    format!("{h}%")
                ),
                cell("wind", wind_icon, tr("Wind"), speed),
                cell("daylight", sun, label, value)
            ]
            .align_y(Alignment::Center)
            .spacing(3)
            .mirrored(i18n::rtl()),
        )
        .id(Id::new("facts-row")),
    )
}
fn glyph<'a>(a: &Weather, code: u8, day: bool, size: f32) -> El<'a> {
    let (k, _) = condition(code, day);
    svg(a.art.glyph(k, day)).width(size).height(size).into()
}
fn hourly<'a>(a: &Weather, f: &Forecast, layout: ForecastLayout) -> El<'a> {
    let h = &f.hourly;
    let start = f.start() + a.hour;
    let n = a.count();
    let tz = f.tz();
    let mut r = row![].align_y(Alignment::Center);
    let room = layout.hour_room;
    for i in start..start + n {
        let t = i18n::compact_hour(h.time[i], &tz);
        let col = column![
            fine(t),
            glyph(a, h.weather_code[i], h.is_day[i] == 1, layout.hour_glyph),
            title(temp(h.temperature_2m[i], a.saved.us), 15. + room / 37.),
            row![
                a.art
                    .marks
                    .icon(Mark::precip(h.precipitation_probability[i]), 12.),
                sub(chance(h.precipitation_probability[i]))
            ]
            .spacing(2)
            .align_y(Alignment::Center)
        ]
        .align_x(Alignment::Center)
        .spacing(2. + room / 10.);
        let tip = i18n::hourly_tooltip(
            &format!(
                "{} {}",
                i18n::weekday(h.time[i], &tz),
                i18n::time(h.time[i], &tz)
            ),
            &condition(h.weather_code[i], h.is_day[i] == 1).1,
        );
        let hover = iced::widget::tooltip(
            col,
            container(text(tip).size(px(13.))).padding(7),
            iced::widget::tooltip::Position::Top,
        )
        .style(iced::widget::container::rounded_box);
        r = r.push(container(hover).center_x(Fill))
    }
    let date = i18n::weekday(h.time[start], &tz);
    let end = i18n::weekday(h.time[start + n - 1], &tz);
    let range = if date == end {
        date
    } else {
        i18n::hourly_range(&date, &end)
    };
    let offset = fmt(h.time[start], &tz, "%Z");
    let last = fmt(h.time[start + n - 1], &tz, "%Z");
    let range = if offset != last {
        i18n::timezone_range(&range, &offset, &last)
    } else {
        range
    };
    let day = column![title(range, 14.)]
        .width(Fill)
        .align_x(Alignment::Center);
    let controls = container(
        row![
            icon(
                "navigation.back",
                &tr("Previous hours"),
                "prev",
                Msg::Move(false),
                a.hour > 0
            ),
            day,
            icon(
                "navigation.forward",
                &tr("Next hours"),
                "next",
                Msg::Move(true),
                a.hour + n < 24
            )
        ]
        .align_y(Alignment::Center),
    )
    .id(Id::new("hourly-controls"));
    let gap = if layout.mode == Mode::Tabs { 4. } else { 8. };
    container(panel(column![controls, r].spacing(gap + room / 6.)))
        .id(Id::new("hourly-panel"))
        .width(Fill)
        .into()
}
fn week<'a>(a: &Weather, f: &Forecast, layout: ForecastLayout) -> El<'a> {
    let d = &f.daily;
    let mut c = column![].spacing(if layout.mode == Mode::Tabs { 3 } else { 1 });
    let glyph_size = (layout.daily_row * 0.62).clamp(23., 44.);
    let text_size = (12. + (layout.daily_row - 28.) / 10.).clamp(13., 17.);
    let date_width = px((text_size * 4.8).ceil().max(63.));
    let tz = f.tz();
    for i in 0..7 {
        let date = format!(
            "{} {}",
            i18n::weekday(d.time[i] + 43200, &tz),
            i18n::day_number(d.time[i] + 43200, &tz)
        );
        let mut r = row![
            container(title(date, text_size))
                .width(date_width)
                .id(Id::new("daily-date")),
            container(glyph(a, d.weather_code[i], true, glyph_size)).id(Id::new("daily-glyph"))
        ]
        .spacing(5)
        .align_y(Alignment::Center)
        .mirrored(i18n::rtl());
        if layout.daily >= px(357.) {
            r = r.push(container(fine(condition(d.weather_code[i], true).1)).width(Fill))
        } else {
            r = r.push(Space::new().width(Fill))
        }
        r = r
            .push(
                container(
                    row![
                        a.art
                            .marks
                            .icon(Mark::precip(d.precipitation_probability_max[i]), 12.),
                        sub(chance(d.precipitation_probability_max[i]))
                    ]
                    .spacing(2)
                    .align_y(Alignment::Center),
                )
                .align_right(px(43.)),
            )
            .push(container(sub(temp(d.temperature_2m_min[i], a.saved.us))).align_right(px(39.)))
            .push(
                container(title(
                    temp(d.temperature_2m_max[i], a.saved.us),
                    text_size + 1.,
                ))
                .align_right(px(((text_size + 1.) * 3.4).ceil().max(39.))),
            );
        if i > 0 {
            c = c.push(rule::horizontal(1))
        }
        c = c.push(
            container(r)
                .center_y(layout.daily_row)
                .width(Fill)
                .id(Id::from(format!("daily-{i}"))),
        )
    }
    panel(
        column![
            row![
                fine(tr("Day")),
                Space::new().width(Fill),
                fine(i18n::week_columns())
            ],
            c
        ]
        .spacing(6),
    )
}

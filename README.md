# Weather

Find a city, compare hourly conditions and see the week ahead. Save favorite cities and review cached forecasts offline.

<img src="docs/screenshots/oslo.png" width="300" alt="Hourly forecast for Oslo from Open-Meteo"> <img src="docs/screenshots/dark.png" width="300" alt="City search in dark mode">

## Install

With the [enzimOS remote](https://flatpak.enzim.dev/) configured, run `flatpak install enzimos org.enzimos.Weather`.

## Privacy and permissions

Search sends the submitted city name to Open-Meteo. Selecting a result or refreshing sends rounded city coordinates. The provider also sees your IP address. Favorites and forecasts stay in local app storage.

Start with `--offline` to prevent network requests. There is no background polling. The free [Open-Meteo service](https://open-meteo.com/en/terms) is for noncommercial use. The app limits requests to six per minute, 80 per hour and 500 per day per session. A rate-limit response pauses requests for five minutes.

Forecasts by [Open-Meteo](https://open-meteo.com/), places by [GeoNames](https://www.geonames.org/), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Values are rounded and converted locally.

## Build and run

Install Rust through rustup, a C compiler, pkg-config, Wayland development libraries, libxkbcommon and fonts. Forecasts require curl with HTTPS support.

```sh
cargo run --locked
cargo run --locked -- --check
```

See [Contributing](CONTRIBUTING.md) for checks and [the changelog](CHANGELOG.md) for releases.

## License

[MIT](LICENSE)

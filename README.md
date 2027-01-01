# Weather

Find a city, compare hourly conditions and see the week ahead. Save favorite cities and review cached forecasts offline.

[Weather guide](https://enzim.dev/docs/apps/weather)

<table>
  <tr>
    <td align="center"><a href="docs/screenshots/window-light.png"><img src="docs/screenshots/window-light.png" width="260" alt="Weather showing a sunny day, light"></a><br><sub>Light</sub></td>
    <td align="center"><a href="docs/screenshots/window-dark.png"><img src="docs/screenshots/window-dark.png" width="260" alt="Weather showing a sunny day, dark"></a><br><sub>Dark</sub></td>
    <td align="center"><a href="docs/screenshots/storm.png"><img src="docs/screenshots/storm.png" width="260" alt="Weather: a thunderstorm"></a><br><sub>A thunderstorm</sub></td>
  </tr>
</table>

<table>
  <tr>
    <td align="center"><a href="docs/screenshots/desktop-folds.webp"><img src="docs/screenshots/desktop-folds.webp" width="390" alt="Weather and Clock"></a><br><sub>Weather and Clock</sub></td>
    <td align="center"><a href="docs/screenshots/desktop-terracotta.webp"><img src="docs/screenshots/desktop-terracotta.webp" width="390" alt="Weather and Clock, terracotta colours"></a><br><sub>Weather and Clock, terracotta colours</sub></td>
  </tr>
</table>

Click a screenshot to enlarge. The screenshots show example data. Forecasts from Open-Meteo.

## Install

With the [enzim Apps remote](https://flatpak.enzim.dev/) configured, run `flatpak install enzim dev.enzim.Weather`.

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

## Illustration assets

The original **Coast Friends** SVGs are bundled and rendered locally; regenerate the 22 postcard scenes and 22 forecast glyphs with <code>python3 tools/draw-weather.py</code>. Weather uses the enzimOS lock screen’s rounded [Fredoka](https://github.com/enz1m/enzimos-shell/blob/f4787ba3716441b6a7abe241bb293bf507134356/docs/login-personalization.md) only on postcard text. The exact bundled 500/600 faces are from [the shell’s pinned font bundle](https://github.com/enz1m/enzimos-shell/tree/f4787ba3716441b6a7abe241bb293bf507134356/shell/assets/lock-fonts) under the [SIL Open Font License](assets/fonts/Fredoka-OFL.txt). Other text uses the regular framework font; glyphs outside the postcard subset can fall back to installed fonts.

## Community

Questions, ideas or something to show? Join the [enzimOS forum](https://forum.enzim.dev).

## License

[MIT](LICENSE)

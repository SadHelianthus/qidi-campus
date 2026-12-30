<p align="center">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="./docs/cover-dark.webp">
  <img src="./docs/cover-light.webp" width="100%" alt="Qidi campus parcel management, the library by Chunhui Lake">
</picture>
</p>

<div align="center">

[中文](README.md) · [Website](https://sadhelianthus.github.io/qidi-campus/) · [Live demo](https://sadhelianthus.github.io/qidi-campus/demo.html) · [Download](https://github.com/SadHelianthus/qidi-campus/releases/latest)

[![Checks](https://github.com/SadHelianthus/qidi-campus/actions/workflows/check.yml/badge.svg?branch=main)](https://github.com/SadHelianthus/qidi-campus/actions/workflows/check.yml) · [Noncommercial use only](LICENSE)

</div>

**Qidi** is a campus parcel management system that grew out of my graduation project at Hubei Engineering University. It combines a local Rust and SQLite server with a Vue and Three.js interface for six sample pickup stations. The interface and guided tour are in Chinese.

## Follow a parcel

Try the [63-second interactive tour](https://sadhelianthus.github.io/qidi-campus/demo.html#tour) or watch the [52-second silent film](https://sadhelianthus.github.io/qidi-campus/qidi-tour.mp4). The public demo uses browser-side examples, without a login or a live database.

**[Explore the campus](https://sadhelianthus.github.io/qidi-campus/demo.html#campus)** · Switch between daylight and night, walk by the lake, or orbit the library. The geography is approximate and unsuitable for navigation.

<p align="center">
  <img src="docs/campus.png" width="49%" alt="Daylight campus overview">
  <img src="docs/library.webp" width="49%" alt="The library at night">
</p>

**[Inside the warehouse](https://sadhelianthus.github.io/qidi-campus/demo.html#warehouse)** · Select a rack, inspect a slot, and locate a parcel in the 3D warehouse.

<p align="center">
  <img src="docs/warehouse.webp" width="49%" alt="Interactive shelf view">
  <img src="docs/shelves.webp" width="49%" alt="A highlighted parcel on rack B04">
</p>

**[Student wallet](https://sadhelianthus.github.io/qidi-campus/demo.html#student)** · Swipe through pickup cards and compare one-way and round-trip routes. The full application also includes reservations and dorm delivery tracking.

<p align="center">
  <img src="docs/student.png" width="32%" alt="Masked pickup card">
  <img src="docs/multi.png" width="32%" alt="Multi-stop pickup route">
  <img src="docs/delivery.png" width="32%" alt="Dorm delivery progress">
</p>

**[Peak-hour simulation](https://sadhelianthus.github.io/qidi-campus/demo.html#dispatch)** · Compare two strategies on the same arrivals. In the default two-hour scenario with 400 parcels, distributing work across stations raises the simulated intake from 271 to 368. All counts come from a teaching simulation.

<p align="center">
  <img src="docs/command.png" width="49%" alt="Station management dashboard">
  <img src="docs/peak.png" width="49%" alt="Interactive dispatch simulator">
</p>

## Run locally

Get a [release](https://github.com/SadHelianthus/qidi-campus/releases/latest) and check its checksum against SHA256SUMS. Copy the entire folder to a writable directory. Run `Start-Qidi.cmd` on Windows, `启动栖递.command` on macOS or `./start.sh` on Linux. Desktop builds are unsigned and have no Apple notarization. Source builds and Docker are available as alternatives.

For a source build on macOS or Linux, install stable Rust with edition 2024 support, a C/C++ toolchain, Node.js 24 and pnpm 11.25.0. On macOS, install Xcode Command Line Tools with Swift.

```sh
git clone https://github.com/SadHelianthus/qidi-campus.git
cd qidi-campus
./scripts/build.sh
./bin/qidi
```

Or, from the repository root with Docker Compose installed, use `docker compose up --build -d --wait`. Stop it with `docker compose down`. The named volume persists.

Open [localhost](http://127.0.0.1:8787/). Use `admin` / `admin123` for staff and `student` / `student123` for students. These public accounts are for local demos with synthetic data only. Keep the service on loopback. Do not submit real shipping labels, payment details or personal information. Use Ctrl+C to stop the native server.

## Explore the code

- [Architecture](docs/ARCHITECTURE.md) · [Database and ER diagram](docs/DATABASE.md) · [API](docs/API.md)
- [Campus modeling](docs/CAMPUS.md) · [Routing and dispatch](docs/ALGORITHMS.md) · [Deployment](docs/DEPLOYMENT.md)
- [Contributing](CONTRIBUTING.md) · [Roadmap](ROADMAP.md) · [Changelog](CHANGELOG.md) · [Discussions](https://github.com/SadHelianthus/qidi-campus/discussions)
- [Security policy](SECURITY.md) · [Report a vulnerability privately](https://github.com/SadHelianthus/qidi-campus/security/advisories/new)

## License and attribution

This independent educational project is unaffiliated with the university or any carrier. Use, modification and redistribution are subject to the [Qidi Noncommercial License](LICENSE). Commercial use, paid deployment and commercial parcel operations are prohibited. Keep the copyright notice and full license when sharing. Third-party names, map references and dependencies retain their own rights. See [notices](NOTICE.md).

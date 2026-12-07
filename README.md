# GlowSnap

\<p align="center">   \<img src="./packaging/io.github.libreglow\.glowsnap.png" alt="GlowSnap Logo" width="128"> \</p>

\<p align="center">   \<b>A modern open-source screenshot and visual editing tool for Linux.\</b>   \<br>   Capture, customize, and transform your screenshots into beautiful visuals with a simple and elegant workflow. \</p>

\<p align="center">
&#x20; \<img src="[https://img.shields.io/badge/platform-Linux-blue](https://img.shields.io/badge/platform-Linux-blue)">
&#x20; \<img src="[https://img.shields.io/badge/license-MIT-green](https://img.shields.io/badge/license-MIT-green)">
&#x20; \<img src="[https://img.shields.io/badge/status-Stable-blue](https://img.shields.io/badge/status-Stable-blue)">
\</p>

\<p align="center">
&#x20; \<img src="./docs/images/banner.png" alt="GlowSnap Banner">
\</p>

## 1. About

GlowSnap is an open-source Linux productivity tool designed to make screenshots more powerful and beautiful.

It helps you capture your screen, organize your screenshots, record activities, and turn raw captures into polished visuals using modern editing tools and a clean user experience.

Built with simplicity and performance in mind, GlowSnap aims to bring a premium screenshot workflow to Linux.

\<p align="center">
&#x20; \<img src="./docs/images/res.png" alt="GlowSnap">
\</p>

## 2. Features

### Screenshot Studio

- Full-screen screenshots.
- Area selection capture.
- Screenshot gallery.
- Full-screen image viewer.

### Screen Recording

- Full-screen recording.
- Area selection recording.
- Recording gallery.

### Visual Editor

- Free drawing.
- Arrows and shapes.
- Text editing.
- Custom properties.
- Image cropping tools.

## 3. Screenshots

\<p align="center">
&#x20; \<img src="./docs/images/studio.png" width="800" alt="GlowSnap Studio">
\</p>

\<p align="center">
&#x20; \<img src="./docs/images/editor.png" width="800" alt="GlowSnap Editor">
\</p>

## 4. Installation

GlowSnap currently targets Linux.

The application is in active development, and a Flatpak release is planned.

```text
Coming soon on Flathub
```

### Prerequisites

Building requires WebKitGTK 4.1 and GTK3 development libraries.

On supported Debian, Ubuntu, and Fedora systems:

```bash
./scripts/install-deps.sh --install
```

Install frontend dependencies:

```bash
cd frontend && npm ci
```

## 5. Development & Testing

GlowSnap uses automated testing and continuous integration to maintain code quality.

### Run Tests

```bash
./test.sh              # Run all tests
./test.sh frontend     # Frontend only
./test.sh backend      # Backend only
```

### Test Stack

- **Frontend:** TypeScript, Vitest, Testing Library, Vite.
- **Backend:** Go, gofmt, go vet, Go tests.
- **CI:** GitHub Actions.

Test files are organized under `tests/`, with frontend and backend tests separated.

### Build with Docker

GlowSnap provides a multi-stage Dockerfile for reproducible builds and testing.

```bash
docker build -t glowsnap:build .
```

Export the compiled binary:

```bash
docker build --target artifacts -o out/ .
./out/glowsnap --version
```

Docker is intended for building and testing, not running the graphical application.

For a portable Linux distribution package, use:

```bash
./scripts/build-appimage.sh
```

Note: Standard binaries dynamically link against system libraries, while AppImage provides a more self-contained distribution format.

## 6. Technology & Documentation

### Built With

- **Go** — Backend and native system integration.
- **Wails** — Desktop application framework.
- **React + TypeScript** — User interface.
- **Tailwind CSS** — Styling.
- **shadcn/ui** — UI components.
- **Konva** — Canvas-based editing.

### Documentation

Full documentation is available in the `docs/` directory:

| Guide                                                 | Description                                                       |
| ----------------------------------------------------- | ----------------------------------------------------------------- |
| [User Documentation](./docs/user/README.md)           | Installation, features, settings, shortcuts, and troubleshooting. |
| [Developer Documentation](./docs/developer/README.md) | Architecture, source code, testing, building, and releasing.      |

## 7. Contributing, Roadmap & License

Contributions are welcome from developers, designers, testers, and Linux enthusiasts.

Whether you want to report bugs, suggest features, or contribute code, your help is appreciated.

See `CONTRIBUTING.md` for contribution guidelines.

### Future Plans

- Enhanced screenshot capabilities.
- Advanced screen recording.
- More powerful image editing tools.
- Productivity tools ecosystem.
- Additional native Linux integrations.

### Vision

GlowSnap aims to become more than a screenshot tool: a collection of beautiful, simple, and open-source productivity tools designed specifically for Linux users.

### License

GlowSnap is licensed under the **MIT License**.

You are free to use, modify, and distribute the software.

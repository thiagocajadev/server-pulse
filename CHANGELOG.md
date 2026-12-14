# Changelog

## [Unreleased]

## [0.1.0] - 2026-12-14

### Changed

- New page: a summary sentence and six cards (CPU with a 5-minute chart, memory, each core, load average, disk with days up, and the last hour as a heat map), in Space Grotesk and Manrope, with System, Light, Dark and High contrast themes kept in the browser.
- /api/health returns nine fields, all in percent or whole days: cores, CPU taken by the cloud, memory cache, load, disk, days up and the CPU average of each minute of the last hour.
- The container image runs on distroless `cc-debian13` as `nonroot`.
- The panel reads and refreshes every 5 seconds instead of 2.
- A 200 response from /api/health may be kept for 5 seconds by shared caches; errors are never cached.
- The browser enforces the Content Security Policy instead of only reporting it.

### Added

- Pause button, and a pause while the tab is hidden.
- About dialog.
- Security headers on every response, a Content Security Policy with a nonce, a 1 KB body limit, a 10-second timeout and a cap on requests at the same time.
- `server-pulse --healthcheck` for the container's health check.
- License texts for the fonts and icons in `licenses/`.
- Live CPU and memory usage in percent, read from /proc, with loading and error states.
- README in English and Portuguese.
- arm64 container image that runs as a regular user.

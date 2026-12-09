# Changelog

## [Unreleased]

### Changed

- The panel reads and refreshes every 5 seconds instead of 2.
- A 200 response from /api/health may be kept for 5 seconds by shared caches; errors are never cached.

### Added

- Live CPU and memory usage in percent, read from /proc, with loading and error states.
- README in English and Portuguese.
- arm64 container image that runs as a regular user.

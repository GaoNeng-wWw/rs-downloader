# gnw-rs-downloader

**A high-performance, multi-threaded HTTP downloader written in Rust.**

[![License](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/built%20with-Rust-orange.svg)](https://www.rust-lang.org/)

## Features

* **Multi-threaded Engine**: Parallel downloads for maximum bandwidth utilization.
* **User-Friendly UI**: Real-time terminal progress bars and status updates.
* **Persistence**: Automatic progress recording to resume interrupted tasks.
* **Customizable**: Support for custom HTTP headers and configurable job concurrency.

---

## Quick Start

### Installation

Ensure you have the binary in your path, then run it via the terminal.

### Usage

```bash
Usage: gnw-rs-downloader.exe [OPTIONS] [TASKS_FILE]

Arguments:
  [TASKS_FILE]           Path to the JSON task list [default: tasks.json]

Options:
  -j, --jobs <JOBS>      Number of parallel download jobs [default: 4]
  -o, --output <DIR>     Directory to save downloaded files [default: ./downloads]
      --progress-file    File to store download state [default: progress.json]
      --headers-file     File containing custom HTTP headers [default: headers.json]
  -h, --help             Print help information
```

## Configuration

### Tasks Schema

The tasks.json file should contain an array of objects. Each object defines a file to be downloaded.

|Property|Type|Description|Required|
|:--:|:--:|:--:|:--:
|name|string|The local filename to save|Yes
|path|string|The source URL of the file|Yes

### Example

```json
[
  {
    "name": "rust-logo.png",
    "path": "https://www.rust-lang.org/static/images/rust-logo-blk.png"
  },
  {
    "name": "example-data.zip",
    "path": "https://example.com/files/data.zip"
  }
]
```

## Advanced Usage

### Custom Headers

To bypass basic bot detection or provide authentication (e.g., Cookies/Bearer Tokens), create a headers.json:

```json
{
  "User-Agent": "gnw-rs-downloader/1.0",
  "Authorization": "Bearer your_token_here"
}
```

## License

MIT
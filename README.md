<p align="center"><img src="assets/isora.png" width="360" alt="Isora Browser"></p>

<p align="center">A light browser for Windows 11, written in Blood and Rust.</p>

https://github.com/user-attachments/assets/26bfcd97-a370-45fd-9f5e-b81498e06133

The video lasts 36 s and has sound ([file](docs/isora-en.mp4)). The window in it has the look of an earlier build; the photos below show the present one. The memory shown is that of the table below. Suggestions, comments and account buttons were hidden for the filming, and the clip was raised from 30 to 60 frames per second. The music was made for this video; the four seconds of YouTube have their own sound, recorded in Isora, and belong to their owners.

## What it does

- **Two engines.** Simple pages are drawn by Isora's own engine. Everything else, YouTube included, is shown by Chromium through the WebView2 that comes with Windows. You can switch a site from one to the other.
- **Little memory on simple pages.** The Wikipedia article in the video takes about 43 MB, all processes counted.
- **What you expect from a browser.** Tabs, bookmarks, history, downloads, incognito windows, extensions from the Chrome and Edge stores, find in page, printing, saved passwords. It imports bookmarks, history, downloads and extensions from Edge, Chrome, Brave, Vivaldi, Opera and Chromium, bookmarks and history from Firefox, and bookmarks from a file of any other.
- **Three languages.** English, Spanish and Japanese. It starts in that of Windows.

| | |
|---|---|
| ![YouTube in Isora](docs/youtube.jpg) | ![Settings in English](docs/english.jpg) |
| ![Start page](docs/start.jpg) | ![Wikipedia drawn by Isora's own engine](docs/wikipedia.jpg) |
| ![Main menu](docs/menu.jpg) | ![History in Japanese](docs/japanese.jpg) |

## Memory with a YouTube video

Same video, same computer, new profiles and a 1520x1050 window, automatic quality, from minute 1 to minute 3 (the next video of the list started at about 2:15):

| | In use (median) | Range | Asked of Windows |
|---|---|---|---|
| Isora | 112 MB | 95 - 226 MB | 624 - 700 MB |
| Edge | 535 MB | 487 - 586 MB | 714 - 922 MB |

"In use" is what the Task Manager shows, added up for all the processes of each browser: one run with both at once, on one computer, with one video (December 2026). In the first seconds of a video both use more: Isora goes up to about 600 MB for some 10 seconds, and Edge reached 754 MB.

Most of the difference comes from a limit that Isora puts on each process of Chromium some seconds after a page starts: when it needs more, Windows takes back what it touched longest ago, and gives it to other programs if they need it. The limit is three times higher while you use the page, so that it scrolls without stops (YouTube took about 250 MB then), and it goes up by itself when it is too low. It costs some processor: about 1.3 % of the whole computer with this video, against 0.8 % without the limit. What each browser has asked for in all, the last column, is much closer. Your numbers may differ.

## Security

- Pages, pictures, fonts and scripts of Isora's own engine are opened in a separate process inside an AppContainer, without network, files or windows.
- Videos on those pages are handed to Chromium, which has its own sandbox.
- Both programs are built with Control Flow Guard and shadow stacks.

Nobody outside the project has reviewed it. Do not take it as safer than a mainstream browser.

## Install

Download the `.zip` from **Releases**, unpack it and open `ISORA.exe`. Keep `ISORA.celda.exe` in the same folder. The program is not signed, so Windows may warn you the first time.

It needs Windows 11 (x86-64) and WebView2, which Windows 11 already has.

## Android

There is an early test version for Android 9 or later: the `.apk` in **Releases**. Nobody has tried it on a telephone yet, so it may fail. Android asks for permission to install it, as it does not come from a store. [BUILD.md](BUILD.md#android) tells how it is made. Pages are shown there by the web view of Android, and Isora's own engine draws the simple ones you choose.

## Not there yet

It cannot be set as the default browser, it does not update itself, and it has no account to sync with other devices.

How it is built: [BUILD.md](BUILD.md). What it is made with: [THIRD_PARTY.md](THIRD_PARTY.md).

## Licence

**All rights reserved.** Isora is not open source. You may read the code here and use the published programs, without changes, for yourself and not for business. Copying, changing, sharing or reusing any part needs the owner's permission in writing. The terms are in [LICENSE](LICENSE); third-party parts keep their own licences.

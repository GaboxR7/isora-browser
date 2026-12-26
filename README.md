<p align="center"><img src="assets/isora.png" width="360" alt="Isora Browser"></p>

<p align="center">A light browser for Windows 11, written in Blood and Rust.<br><b>English</b> · <a href="#español">Español</a> · <a href="#日本語">日本語</a></p>

[![Isora playing a YouTube video](docs/poster.jpg)](docs/isora-en.mp4)

**[Watch the video](docs/isora-en.mp4)** (36 s, with sound). The window in it has the look of an earlier build; the photos below show the present one. The memory shown is that of the table below. Suggestions, comments and account buttons were hidden for the filming, and the clip was raised from 30 to 60 frames per second. The music was made for this video; the four seconds of YouTube have their own sound, recorded in Isora, and belong to their owners.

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

---

## Español

Navegador ligero para Windows 11, escrito en Blood y Rust. **[Ver el video](docs/isora-es.mp4)** (36 s, con sonido). La ventana sale ahí con el aspecto de una versión anterior; las fotos muestran el actual.

- **Dos motores.** Las páginas sencillas las dibuja el motor propio de Isora. El resto, YouTube incluido, lo muestra Chromium con el WebView2 que trae Windows. Puedes cambiar un sitio de uno a otro.
- **Poca memoria en páginas sencillas.** El artículo de Wikipedia del video ocupa unos 43 MB, contando todos los procesos.
- **Lo que esperas de un navegador.** Pestañas, marcadores, historial, descargas, incógnito, extensiones de las tiendas de Chrome y Edge, buscar en la página, imprimir y contraseñas guardadas. Importa marcadores, historial, descargas y extensiones de Edge, Chrome, Brave, Vivaldi, Opera y Chromium, marcadores e historial de Firefox, y marcadores desde un archivo de cualquier otro.
- **Tres idiomas.** Español, inglés y japonés. Empieza en el de Windows.

Con el mismo video de YouTube, en el mismo equipo, Isora usó unos 112 MB y Edge unos 535 MB (mediana entre los minutos 1 y 3). Al abrir el video los dos usan más. Es una sola máquina y un solo video: los tuyos pueden variar.

**Instalar:** baja el `.zip` de **Releases**, descomprímelo y abre `ISORA.exe`. Deja `ISORA.celda.exe` en la misma carpeta. El programa no está firmado, así que Windows puede avisarte la primera vez.

**Android:** hay una primera versión de prueba para Android 9 o más: el `.apk` de **Releases**. Nadie la ha probado aún en un teléfono, así que puede fallar. Android pide permiso para instalarla, porque no viene de una tienda. [BUILD.md](BUILD.md#android) cuenta cómo se arma.

**Aún no tiene:** opción de navegador predeterminado, actualizaciones automáticas ni cuenta para sincronizar. Nadie externo ha revisado su seguridad.

**Licencia:** todos los derechos reservados. Isora no es de código abierto. Puedes leer el código aquí y usar los programas publicados, sin cambios, para ti y sin fines comerciales. Para copiar, cambiar, compartir o reutilizar cualquier parte hace falta permiso escrito del dueño: [LICENSE](LICENSE).

## 日本語

Blood と Rust で書かれた、Windows 11 向けの軽量ブラウザです。**[動画を見る](docs/isora-ja.mp4)**(36 秒、音声あり) 動画のウィンドウは以前のバージョンの外観です。現在の外観は写真をご覧ください。

- **2 つのエンジン。** シンプルなページは Isora 独自のエンジンで表示し、YouTube を含むその他のページは Windows 付属の WebView2(Chromium)で表示します。サイトごとに切り替えられます。
- **シンプルなページでは省メモリ。** 動画内の Wikipedia の記事は、全プロセス合計で約 43 MB です。
- **基本機能。** タブ、ブックマーク、履歴、ダウンロード、シークレット ウィンドウ、Chrome と Edge のストアの拡張機能、ページ内検索、印刷、パスワードの保存。Edge、Chrome、Brave、Vivaldi、Opera、Chromium からはブックマーク、履歴、ダウンロード、拡張機能を、Firefox からはブックマークと履歴を、その他のブラウザからはファイルでブックマークをインポートできます。
- **3 つの言語。** 日本語、英語、スペイン語。最初は Windows の言語で起動します。

同じ PC で同じ YouTube 動画を再生したときの使用メモリは、Isora が約 112 MB、Edge が約 535 MB でした(再生 1~3 分の中央値)。動画を開いた直後はどちらも多くなります。1 台の PC、1 本の動画での結果であり、環境によって異なります。

**インストール:** **Releases** から `.zip` をダウンロードして展開し、`ISORA.exe` を開いてください。`ISORA.celda.exe` は同じフォルダに置いたままにしてください。署名がないため、初回に Windows の警告が出ることがあります。

**Android:** Android 9 以降向けの初期テスト版があります(**Releases** の `.apk`)。実機ではまだ試していないため、動作しない可能性があります。ストア外のアプリのため、インストール時に許可が必要です。作り方は [BUILD.md](BUILD.md#android) にあります。

**未対応:** 既定のブラウザへの設定、自動更新、アカウントによる同期。第三者によるセキュリティ検証は受けていません。

**ライセンス:** 無断転載・改変・再配布を禁じます(All rights reserved)。Isora はオープンソースではありません。ここでコードを読むことと、公開されたプログラムを変更せずに個人的・非商用で使うことのみ許可します。それ以外の利用には、権利者の書面による許可が必要です。詳細は [LICENSE](LICENSE)(英語)をご覧ください。

//! What Isora says, in Spanish, English and Japanese. The Spanish text is the
//! key, so the code stays readable and a text without translation still shows.

use std::sync::atomic::{AtomicU8, Ordering};
use windows::Win32::Globalization::GetUserDefaultUILanguage;

pub const SPANISH: u8 = 1;
pub const ENGLISH: u8 = 2;
pub const JAPANESE: u8 = 3;

/// The language in use, or 0 if it has to be asked again.
static NOW: AtomicU8 = AtomicU8::new(0);

/// After the setting changed.
pub fn renew() {
    NOW.store(0, Ordering::Relaxed);
}

pub fn language() -> u8 {
    if cfg!(test) {
        return SPANISH;
    }
    let known = NOW.load(Ordering::Relaxed);
    if known != 0 {
        return known;
    }
    let now = match crate::user::setting("idioma").as_str() {
        "es" => SPANISH,
        "en" => ENGLISH,
        "ja" => JAPANESE,
        // That of Windows; English for those that Isora does not speak.
        _ => match unsafe { GetUserDefaultUILanguage() } & 0x3FF {
            0x0A => SPANISH,
            0x11 => JAPANESE,
            _ => ENGLISH,
        },
    };
    NOW.store(now, Ordering::Relaxed);
    now
}

fn said_in(text: &str, language: u8) -> &str {
    if language == SPANISH {
        return text;
    }
    match ALL.iter().find(|w| w.0 == text) {
        Some(w) => if language == ENGLISH { w.1 } else { w.2 },
        None => text,
    }
}

pub fn t(text: &str) -> &str {
    said_in(text, language())
}

/// The same with values where the text has {0}, {1}…
pub fn with(text: &str, values: &[&str]) -> String {
    let mut rest = t(text);
    let mut out = String::new();
    // Once through, so that a value with braces is not taken for a place.
    while let Some(at) = rest.find('{') {
        out.push_str(&rest[..at]);
        let value = rest[at..].find('}').and_then(|end| Some((end, values.get(rest[at + 1..at + end].parse::<usize>().ok()?)?)));
        match value {
            Some((end, value)) => {
                out.push_str(value);
                rest = &rest[at + end + 1..];
            }
            None => {
                out.push('{');
                rest = &rest[at + 1..];
            }
        }
    }
    out + rest
}

/// Puts what is between ‹ and › in the language in use.
pub fn fill(html: &str) -> String {
    fill_in(html, language())
}

fn fill_in(html: &str, language: u8) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(at) = rest.find('‹') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let Some(end) = rest.find('›') else { break };
        let inside = &rest['‹'.len_utf8()..end];
        // Only texts of ours: a page may be called ‹like this›.
        if ALL.iter().any(|w| w.0 == inside) {
            out.push_str(said_in(inside, language));
            rest = &rest[end + '›'.len_utf8()..];
        } else {
            out.push('‹');
            rest = &rest['‹'.len_utf8()..];
        }
    }
    out + rest
}

/// The keys at the right of a menu.
pub fn keys(text: &str) -> String {
    if language() == SPANISH {
        return text.to_string();
    }
    text.replace("Mayús", "Shift").replace("Supr", "Del").replace("Flecha izquierda", "Left").replace("Flecha derecha", "Right")
}

/// Translates a text, or the marked parts of a page if `page` is not 0.
/// Returns the size; it is only written if it fits in `cap`.
///
/// # Safety
/// `text` must point to `len` bytes and `out` have room for `cap`.
#[no_mangle]
pub unsafe extern "C" fn bb_word(text: *const u8, len: u64, page: u32, out: *mut u8, cap: u64) -> u64 {
    let text = std::str::from_utf8(std::slice::from_raw_parts(text, len as usize)).unwrap_or("");
    let said = if page != 0 { fill(text) } else { t(text).to_string() };
    if said.len() as u64 <= cap {
        std::ptr::copy_nonoverlapping(said.as_ptr(), out, said.len());
    }
    said.len() as u64
}

#[rustfmt::skip]
static ALL: &[(&str, &str, &str)] = &[
    // The bar
    ("Nueva pestaña", "New tab", "新しいタブ"),
    ("Cargando…", "Loading…", "読み込み中…"),
    ("Sin título", "Untitled", "無題"),
    ("Incógnito", "Incognito", "シークレット"),
    ("Busca en {0} o escribe una URL", "Search {0} or type a URL", "{0} で検索または URL を入力"),
    (" - Buscar en {0}", " - Search {0}", " - {0} で検索"),
    ("No se pudo reproducir este video", "This video could not be played", "この動画を再生できませんでした"),
    ("Haz clic para verlo", "Click to watch", "クリックして再生"),
    // Menus
    ("Nueva ventana", "New window", "新しいウィンドウ"),
    ("Ventana de incógnito", "Incognito window", "シークレット ウィンドウ"),
    ("Zoom", "Zoom", "ズーム"),
    ("Acercar", "Zoom in", "拡大"),
    ("Alejar", "Zoom out", "縮小"),
    ("Tamaño normal", "Actual size", "標準サイズ"),
    ("Pantalla completa", "Full screen", "全画面表示"),
    ("Marcadores", "Bookmarks", "ブックマーク"),
    ("Quitar esta página", "Remove this page", "このページを削除"),
    ("Guardar esta página", "Save this page", "このページを保存"),
    ("Administrar marcadores", "Manage bookmarks", "ブックマークを管理"),
    ("Administrador de marcadores", "Bookmark manager", "ブックマーク マネージャ"),
    ("Barra de marcadores siempre visible", "Always show bookmarks bar", "ブックマーク バーを常に表示"),
    ("Mostrar siempre la barra de marcadores", "Always show the bookmarks bar", "ブックマーク バーを常に表示する"),
    ("Historial", "History", "履歴"),
    ("Ver todo el historial", "Show all history", "すべての履歴を表示"),
    ("Reabrir pestaña cerrada", "Reopen closed tab", "閉じたタブを開く"),
    ("Cerradas hace poco", "Recently closed", "最近閉じたタブ"),
    ("Últimas páginas", "Recent pages", "最近のページ"),
    ("Descargas", "Downloads", "ダウンロード"),
    ("Extensiones", "Extensions", "拡張機能"),
    ("Gestionar extensiones", "Manage extensions", "拡張機能を管理"),
    ("Visitar la tienda de Chrome", "Visit the Chrome store", "Chrome ストアを開く"),
    ("Buscar en la tienda de Chrome", "Search the Chrome store", "Chrome ストアで探す"),
    ("Buscar en la tienda de Edge", "Search the Edge store", "Edge ストアで探す"),
    ("Buscar en la página", "Find in page", "ページ内を検索"),
    ("Buscar…", "Find…", "検索…"),
    ("Imprimir", "Print", "印刷"),
    ("Imprimir…", "Print…", "印刷…"),
    ("Guardar página", "Save page", "ページを保存"),
    ("Guardar como…", "Save as…", "名前を付けて保存…"),
    ("Más herramientas", "More tools", "その他のツール"),
    ("Administrador de tareas", "Task manager", "タスク マネージャ"),
    ("Herramientas para desarrolladores", "Developer tools", "デベロッパー ツール"),
    ("Ver código fuente", "View source", "ソースを表示"),
    ("Ver código fuente de la página", "View page source", "ページのソースを表示"),
    ("Inspeccionar", "Inspect", "検証"),
    ("Ver este sitio con Chromium", "Show this site with Chromium", "このサイトを Chromium で表示"),
    ("Ver este sitio con el motor ligero", "Show this site with the light engine", "このサイトを軽量エンジンで表示"),
    ("Borrar datos de navegación", "Clear browsing data", "閲覧データを削除"),
    ("Configuración", "Settings", "設定"),
    ("Salir", "Exit", "終了"),
    ("La conexión es segura", "The connection is secure", "この接続は安全です"),
    ("La conexión no es segura: no escribas contraseñas", "The connection is not secure: do not type passwords", "この接続は安全ではありません。パスワードを入力しないでください"),
    ("Una página de Isora", "A page of Isora", "Isora のページ"),
    ("Se ve con el motor ligero", "Shown with the light engine", "軽量エンジンで表示中"),
    ("Se ve con Chromium", "Shown with Chromium", "Chromium で表示中"),
    ("Copiar la dirección", "Copy address", "アドレスをコピー"),
    ("Copiar la dirección del enlace", "Copy link address", "リンクのアドレスをコピー"),
    ("Borrar cookies y datos…", "Clear cookies and data…", "Cookie とデータを削除…"),
    ("Nueva pestaña a la derecha", "New tab to the right", "右側に新しいタブ"),
    ("Volver a cargar", "Reload", "再読み込み"),
    ("Duplicar", "Duplicate", "複製"),
    ("Fijar", "Pin", "固定"),
    ("No fijar", "Unpin", "固定を解除"),
    ("Silenciar", "Mute", "ミュート"),
    ("Activar el sonido", "Unmute", "ミュートを解除"),
    ("Cerrar", "Close", "閉じる"),
    ("Cerrar las otras pestañas", "Close other tabs", "他のタブを閉じる"),
    ("Cerrar las pestañas a la derecha", "Close tabs to the right", "右側のタブを閉じる"),
    ("Abrir en una pestaña nueva", "Open in a new tab", "新しいタブで開く"),
    ("Editar…", "Edit…", "編集…"),
    ("Cortar", "Cut", "切り取り"),
    ("Copiar", "Copy", "コピー"),
    ("Pegar", "Paste", "貼り付け"),
    ("Pegar e ir", "Paste and go", "貼り付けて移動"),
    ("Seleccionar todo", "Select all", "すべて選択"),
    ("Atrás", "Back", "戻る"),
    ("Adelante", "Forward", "進む"),
    ("Abrir", "Open", "開く"),
    ("Opciones", "Options", "オプション"),
    ("Apagar", "Turn off", "オフにする"),
    ("Encender", "Turn on", "オンにする"),
    ("Actualizar", "Update", "更新"),
    ("Quitar de Isora", "Remove from Isora", "Isora から削除"),
    ("Agregar esta extensión a Isora", "Add this extension to Isora", "この拡張機能を Isora に追加"),
    ("Actualizar esta extensión", "Update this extension", "この拡張機能を更新"),
    ("apagada", "off", "オフ"),
    // Pages of the browser
    ("Borrar datos", "Clear data", "データの削除"),
    ("Buscar en historial", "Search history", "履歴を検索"),
    ("Buscar en marcadores", "Search bookmarks", "ブックマークを検索"),
    ("Buscar en descargas", "Search downloads", "ダウンロードを検索"),
    ("Quitar", "Remove", "削除"),
    ("Aquí aparecerán las páginas que visites", "The pages you visit will appear here", "閲覧したページがここに表示されます"),
    ("No hay páginas con esas palabras", "No pages with those words", "該当するページはありません"),
    ("Ver más", "Show more", "もっと見る"),
    ("Nombre", "Name", "名前"),
    ("Dirección", "Address", "アドレス"),
    ("Carpeta (vacío para la barra)", "Folder (empty for the bar)", "フォルダ(空欄でバーに表示)"),
    ("Añadir", "Add", "追加"),
    ("Guardar", "Save", "保存"),
    ("Cancelar", "Cancel", "キャンセル"),
    ("No se pudieron leer los marcadores", "The bookmarks could not be read", "ブックマークを読み込めませんでした"),
    ("Añadir marcador", "Add bookmark", "ブックマークを追加"),
    ("Importar", "Import", "インポート"),
    ("Importar todo", "Import everything", "すべてインポート"),
    ("Importar de otro navegador", "Import from another browser", "ほかのブラウザからインポート"),
    ("Tus cosas", "Your things", "データの引き継ぎ"),
    ("Todo", "Everything", "すべて"),
    ("Marcadores e historial", "Bookmarks and history", "ブックマークと履歴"),
    ("Marcadores, historial, descargas y extensiones", "Bookmarks, history, downloads and extensions", "ブックマーク、履歴、ダウンロード、拡張機能"),
    ("Historial y descargas", "History and downloads", "履歴とダウンロード"),
    ("Extensión", "Extension", "拡張機能"),
    ("Ya está en Isora", "Already in Isora", "Isora に追加済み"),
    ("Navegadores de este equipo", "Browsers on this PC", "この PC のブラウザ"),
    ("No encontré otro navegador con datos.", "No other browser with data was found.", "データのあるほかのブラウザは見つかりませんでした。"),
    ("Cualquier otro navegador", "Any other browser", "その他のブラウザ"),
    ("Archivo de marcadores (HTML)", "Bookmarks file (HTML)", "ブックマーク ファイル (HTML)"),
    ("Casi todos los navegadores lo guardan desde su página de marcadores", "Almost every browser can save it from its bookmarks page", "ほとんどのブラウザはブックマーク画面から保存できます"),
    ("Elegir archivo", "Choose file", "ファイルを選択"),
    ("El otro navegador se queda como está. Las contraseñas y las sesiones no se importan: cada navegador las cifra para que ningún otro programa las lea. Isora ofrece guardar cada contraseña cuando entras en un sitio.", "The other browser stays as it is. Passwords and sessions are not imported: each browser encrypts its own so that no other program can read them. Isora offers to save each password when you sign in to a site.", "元のブラウザの内容は変わりません。パスワードとログイン状態はインポートされません。各ブラウザがほかのプログラムに読まれないように暗号化しているためです。サイトにログインすると、Isora がパスワードの保存を提案します。"),
    ("Ese navegador ya no está ahí.", "That browser is no longer there.", "そのブラウザは見つかりません。"),
    ("Marcadores nuevos: {0}.", "New bookmarks: {0}.", "新しいブックマーク: {0} 件。"),
    ("Páginas nuevas en el historial: {0}.", "New pages in the history: {0}.", "履歴に追加したページ: {0} 件。"),
    ("No se pudo guardar el historial.", "The history could not be saved.", "履歴を保存できませんでした。"),
    ("Descargando las extensiones: enseguida te pregunto si las agrego.", "Downloading the extensions: you will be asked in a moment whether to add them.", "拡張機能をダウンロードしています。追加するかどうかをこのあと確認します。"),
    ("No se agregaron: {0}. Puedes importarlas aquí cuando quieras.", "Not added: {0}. You can import them here whenever you want.", "追加しませんでした: {0}。いつでもここからインポートできます。"),
    ("Ese archivo no tiene marcadores.", "That file has no bookmarks.", "そのファイルにブックマークはありません。"),
    ("«{0}» ya está en Isora y funcionará en la próxima página que abras.", "“{0}” is now in Isora and will work on the next page you open.", "「{0}」を Isora に追加しました。次に開くページから使えます。"),
    ("Ya están en Isora y funcionarán en la próxima página que abras: {0}.", "Now in Isora, and working on the next page you open: {0}.", "Isora に追加しました。次に開くページから使えます: {0}。"),
    ("Volver a intentar", "Try again", "再試行"),
    ("No existe {0}, o no hay conexión. Revisa que la dirección esté bien escrita.", "{0} does not exist, or there is no connection. Check that the address is spelled right.", "{0} が存在しないか、接続がありません。アドレスを確認してください。"),
    ("No hay conexión a Internet. Revisa el cable o el Wi-Fi.", "There is no Internet connection. Check the cable or the Wi-Fi.", "インターネットに接続されていません。ケーブルか Wi-Fi を確認してください。"),
    ("{0} tardó demasiado en responder.", "{0} took too long to answer.", "{0} の応答に時間がかかりすぎました。"),
    ("{0} no acepta la conexión. Puede estar apagado o con problemas.", "{0} does not accept the connection. It may be off or having problems.", "{0} が接続を受け付けません。停止しているか、問題が起きている可能性があります。"),
    ("{0} cortó la conexión.", "{0} closed the connection.", "{0} が接続を切断しました。"),
    ("{0} manda de una dirección a otra sin terminar nunca.", "{0} sends from one address to another without end.", "{0} の転送が繰り返されています。"),
    ("{0} respondió algo que no se entiende.", "{0} sent an answer that cannot be understood.", "{0} の応答を理解できませんでした。"),
    ("Carpetas", "Folders", "フォルダ"),
    ("Editar", "Edit", "編集"),
    ("Eliminar", "Delete", "削除"),
    ("Barra de marcadores", "Bookmarks bar", "ブックマーク バー"),
    ("Para guardar una página, pulsa la estrella de la barra de direcciones", "To save a page, press the star in the address bar", "ページを保存するには、アドレスバーの星を押してください"),
    ("No hay marcadores con esas palabras", "No bookmarks with those words", "該当するブックマークはありません"),
    ("Seguir", "Resume", "再開"),
    ("Pausar", "Pause", "一時停止"),
    ("Mostrar en carpeta", "Show in folder", "フォルダに表示"),
    ("Eliminado", "Deleted", "削除済み"),
    ("Cancelada", "Canceled", "キャンセル済み"),
    ("Aquí aparecerán los archivos que descargues", "The files you download will appear here", "ダウンロードしたファイルがここに表示されます"),
    ("No hay descargas con esas palabras", "No downloads with those words", "該当するダウンロードはありません"),
    ("Borrar la lista", "Clear the list", "リストを消去"),
    ("Aún no tienes extensiones", "You have no extensions yet", "拡張機能はまだありません"),
    ("Tus extensiones", "Your extensions", "インストール済みの拡張機能"),
    ("Tienda de Chrome", "Chrome store", "Chrome ストア"),
    ("Tienda de Edge", "Edge store", "Edge ストア"),
    ("Abre la página de una extensión en su tienda y pulsa el botón de la pieza de puzle para agregarla.", "Open an extension's page in its store and press the puzzle button to add it.", "ストアで拡張機能のページを開き、パズルのボタンを押すと追加できます。"),
    ("Aspecto", "Appearance", "外観"),
    ("Si no, solo aparece en la página de inicio", "Otherwise it only shows on the start page", "オフの場合はスタートページにのみ表示されます"),
    ("Mostrar el botón de inicio", "Show the home button", "ホームボタンを表示する"),
    ("Idioma", "Language", "言語"),
    ("El de Windows", "Same as Windows", "Windows と同じ"),
    ("Buscador", "Search engine", "検索エンジン"),
    ("Al iniciar", "On startup", "起動時"),
    ("Abrir la página Nueva pestaña", "Open the New tab page", "新しいタブ ページを開く"),
    ("Abrir todo como estaba antes de cerrar", "Open everything as it was before closing", "前回閉じたときの状態を開く"),
    ("Autocompletar y contraseñas", "Autofill and passwords", "自動入力とパスワード"),
    ("Ofrecer guardar contraseñas", "Offer to save passwords", "パスワードの保存を提案する"),
    ("Quedan cifradas en este equipo. Vale para las páginas que abras a partir de ahora", "They are encrypted on this computer. Applies to pages you open from now on", "この PC 内で暗号化されます。これから開くページに適用されます"),
    ("Autocompletar formularios", "Autofill forms", "フォームに自動入力する"),
    ("Privacidad", "Privacy", "プライバシー"),
    ("Historial, cookies y archivos en caché", "History, cookies and cached files", "履歴、Cookie、キャッシュされたファイル"),
    ("Borrar datos de navegación, desde siempre", "Clear browsing data, all time", "全期間の閲覧データを削除"),
    ("Borrar", "Clear", "削除する"),
    ("Historial de navegación y de descargas", "Browsing and download history", "閲覧履歴とダウンロード履歴"),
    ("Las listas de esta aplicación, no los archivos", "The lists in this app, not the files", "このアプリの一覧のみ。ファイルは消えません"),
    ("Cookies y datos de los sitios", "Cookies and site data", "Cookie とサイトデータ"),
    ("Cierra tu sesión en casi todos los sitios", "Signs you out of most sites", "ほとんどのサイトからログアウトします"),
    ("Imágenes y archivos en caché", "Cached images and files", "キャッシュされた画像とファイル"),
    ("Algunos sitios tardarán más la próxima vez", "Some sites will load slower next time", "次回、一部のサイトの読み込みが遅くなります"),
    ("Borrar todo lo anterior", "Clear all of the above", "上記をすべて削除"),
    ("No se puede deshacer. Los marcadores, las contraseñas y los archivos descargados se quedan.", "This cannot be undone. Bookmarks, passwords and downloaded files stay.", "元に戻せません。ブックマーク、パスワード、ダウンロードしたファイルは残ります。"),
    ("Traductor", "Translate", "翻訳"),
    ("Estás en modo incógnito. Isora no guardará tu historial, tus cookies ni lo que escribas en formularios.", "You are in incognito mode. Isora will not save your history, your cookies or what you type in forms.", "シークレット モードです。履歴、Cookie、フォームに入力した内容は保存されません。"),
    ("Tu proveedor de internet y los sitios que visites sí pueden ver lo que haces.", "Your internet provider and the sites you visit can still see what you do.", "プロバイダや閲覧先のサイトには、操作の内容が見えることがあります。"),
    ("Antes", "Earlier", "以前"),
    ("Hoy", "Today", "今日"),
    ("Ayer", "Yesterday", "昨日"),
    // Notices
    ("Listo, borrado.", "Done, cleared.", "削除しました。"),
    ("Ese archivo ya no está ahí.", "That file is no longer there.", "そのファイルはもうありません。"),
    ("Esa dirección no sirve para un marcador.", "That address cannot be a bookmark.", "そのアドレスはブックマークにできません。"),
    ("No encontré marcadores de {0} en este equipo.", "No {0} bookmarks were found on this computer.", "この PC に {0} のブックマークは見つかりませんでした。"),
    ("Se añadieron {0} marcadores de {1}.", "{0} bookmarks were added from {1}.", "{1} から {0} 件のブックマークを追加しました。"),
    ("No se pudieron guardar los marcadores.", "The bookmarks could not be saved.", "ブックマークを保存できませんでした。"),
    ("Otros marcadores", "Other bookmarks", "その他のブックマーク"),
    ("Marcadores del móvil", "Mobile bookmarks", "モバイルのブックマーク"),
    ("Hay descargas sin terminar. Si cierras la ventana se cancelan.\n\n¿Cerrar de todos modos?", "There are unfinished downloads. Closing the window cancels them.\n\nClose anyway?", "完了していないダウンロードがあります。ウィンドウを閉じるとキャンセルされます。\n\n閉じますか?"),
    // Extensions
    ("Leer y cambiar lo que ves y escribes en todas las webs", "Read and change what you see and type on every site", "すべてのサイトの表示内容と入力内容の読み取りと変更"),
    ("Leer y cambiar lo que ves en: {0}", "Read and change what you see on: {0}", "次のサイトの表示内容の読み取りと変更: {0}"),
    ("{0} y {1} más", "{0} and {1} more", "{0} 他 {1} 件"),
    ("Ver qué páginas abres", "See which pages you open", "開いたページの確認"),
    ("Leer y cambiar el historial", "Read and change the history", "履歴の読み取りと変更"),
    ("Leer y cambiar las cookies", "Read and change cookies", "Cookie の読み取りと変更"),
    ("Manejar las descargas", "Manage downloads", "ダウンロードの管理"),
    ("Leer lo que copias", "Read what you copy", "コピーした内容の読み取り"),
    ("Bloquear o cambiar lo que cargan las webs", "Block or change what sites load", "サイトが読み込む内容のブロックと変更"),
    ("Hablar con otros programas de tu PC", "Talk to other programs on your PC", "PC 内の他のプログラムとの通信"),
    ("Cambiar por dónde sale tu conexión", "Change where your connection goes through", "接続経路の変更"),
    ("Controlar las páginas por completo", "Fully control pages", "ページの完全な制御"),
    ("Saber dónde estás", "Know where you are", "位置情報の取得"),
    ("Manejar otras extensiones", "Manage other extensions", "他の拡張機能の管理"),
    ("Lo que mandó la tienda no es una extensión que Isora entienda.", "What the store sent is not an extension that Isora understands.", "ストアから届いた内容は Isora で扱える拡張機能ではありません。"),
    ("«{0}» es de un tipo antiguo que Chromium ya no admite.", "\"{0}\" is of an old kind that Chromium no longer supports.", "「{0}」は Chromium が対応を終了した古い形式です。"),
    ("No se pudo descargar la extensión.", "The extension could not be downloaded.", "拡張機能をダウンロードできませんでした。"),
    ("La tienda no da esta extensión para Isora.", "The store does not offer this extension to Isora.", "ストアはこの拡張機能を Isora に提供していません。"),
    ("No se pudo leer la extensión.", "The extension could not be read.", "拡張機能を読み込めませんでした。"),
    ("No pide permisos especiales.", "It asks for no special permissions.", "特別な権限は必要ありません。"),
    ("Podrá:", "It will be able to:", "許可される操作:"),
    ("¿Agregar «{0}» a Isora?", "Add \"{0}\" to Isora?", "「{0}」を Isora に追加しますか?"),
    ("¿Agregar estas {0} extensiones a Isora? Esto es lo que podrá hacer cada una:", "Add these {0} extensions to Isora? This is what each one will be able to do:", "これら {0} 個の拡張機能を Isora に追加しますか? それぞれに許可される操作:"),
    ("Abre antes la página de la extensión en su tienda.", "First open the extension's page in its store.", "先にストアで拡張機能のページを開いてください。"),
    ("No se pudo guardar la extensión.", "The extension could not be saved.", "拡張機能を保存できませんでした。"),
    ("«{0}» ya está en Isora. Las páginas abiertas la usan al recargarlas.", "\"{0}\" is now in Isora. Open pages use it once reloaded.", "「{0}」を Isora に追加しました。開いているページは再読み込みすると反映されます。"),
    ("Chromium no acepta «{0}» fuera de su propio navegador.", "Chromium does not accept \"{0}\" outside its own browser.", "Chromium は自身のブラウザ以外で「{0}」を許可していません。"),
    ("No se pudo agregar la extensión.", "The extension could not be added.", "拡張機能を追加できませんでした。"),
    // When a page fails
    ("No existe", "Not found", "見つかりません"),
    ("Isora no tiene esa página", "Isora does not have that page", "Isora にそのページはありません"),
    ("No se pudo abrir", "Could not open", "開けませんでした"),
    ("No se pudo abrir este sitio", "This site could not be opened", "このサイトを開けませんでした"),
    ("No se pudo abrir la página", "The page could not be opened", "ページを開けませんでした"),
    ("Necesita WebView2, un componente gratuito de Microsoft que suele venir con Windows 11.", "It needs WebView2, a free Microsoft component that usually comes with Windows 11.", "WebView2 が必要です。通常 Windows 11 に含まれる Microsoft の無料コンポーネントです。"),
    ("Si tienes abierta otra ventana de una versión anterior, ciérrala y vuelve a intentarlo.", "If a window of an earlier version is open, close it and try again.", "以前のバージョンのウィンドウが開いている場合は、閉じてからもう一度お試しください。"),
    ("Revisa la dirección o tu conexión.", "Check the address or your connection.", "アドレスか接続を確認してください。"),
    ("Se cortó la descarga.", "The download was interrupted.", "ダウンロードが中断されました。"),
    ("La página es demasiado grande.", "The page is too large.", "ページが大きすぎます。"),
    ("No se pudo conectar. Revisa la dirección o tu conexión.", "Could not connect. Check the address or your connection.", "接続できませんでした。アドレスか接続を確認してください。"),
    ("El servidor no respondió o el certificado no es válido.", "The server did not answer, or its certificate is not valid.", "サーバーが応答しないか、証明書が無効です。"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_marked_text_has_its_translations() {
        for source in [include_str!("../../apps/motor/pages.blood"), include_str!("../../apps/motor/load.blood"), include_str!("../../apps/motor/window.blood")] {
            for part in source.split('‹').skip(1) {
                let text = part.split('›').next().unwrap();
                // What has a value in it is looked up when it is known.
                assert!(text.contains(['{', '$']) || ALL.iter().any(|w| w.0 == text), "{text}");
            }
        }
        let sheets = include_str!("../../apps/motor/pages.blood").split("SHEETS: str = \"").nth(1).unwrap().split('"').next().unwrap();
        for sheet in sheets.split('|') {
            let name = sheet.split(' ').nth(1).unwrap().replace('_', " ");
            assert!(ALL.iter().any(|w| w.0 == name), "{name}");
        }
        for name in ["historial", "marcadores", "descargas"] {
            assert!(ALL.iter().any(|w| w.0 == format!("Buscar en {name}")), "{name}");
        }
        for w in ALL {
            assert!(!w.1.is_empty() && !w.2.is_empty());
            for place in ["{0}", "{1}"] {
                assert!(w.0.contains(place) == w.1.contains(place) && w.0.contains(place) == w.2.contains(place), "{}", w.0);
            }
        }
    }

    #[test]
    fn menus_are_translated() {
        // The texts that menus.blood gives to its lines.
        let source = include_str!("../../apps/motor/menus.blood");
        for line in source.lines().filter(|l| ["add(mut", "maybe(mut", "inside(mut", "tick(mut"].iter().any(|f| l.trim_start().starts_with(f))) {
            for text in line.split('"').skip(1).step_by(2) {
                let text = text.rsplit('}').next().unwrap().split("\\t").next().unwrap();
                if text.chars().next().is_some_and(|c| c.is_uppercase() || !c.is_ascii()) {
                    assert!(ALL.iter().any(|w| w.0 == text), "{text}");
                }
            }
        }
    }

    #[test]
    fn troubles_are_translated() {
        let source = include_str!("../../apps/motor/trouble.blood");
        let texts: Vec<&str> = source.lines().filter(|l| l.starts_with("const SAY_")).map(|l| l.split('"').nth(1).unwrap()).collect();
        assert_eq!(texts.len(), 7);
        for text in texts.into_iter().chain(["No se pudo abrir la página", "Volver a intentar"]) {
            assert!(source.contains(text) && ALL.iter().any(|w| w.0 == text), "{text}");
        }
    }

    #[test]
    fn marks_are_filled_once() {
        assert_eq!(fill_in("<b>‹Historial›</b>‹x› ‹", ENGLISH), "<b>History</b>‹x› ‹");
        assert_eq!(fill_in("‹Hoy›", JAPANESE), "今日");
        assert_eq!(with("Se añadieron {0} marcadores de {1}.", &["{1}", "Edge"]), "Se añadieron {1} marcadores de Edge.");
    }
}

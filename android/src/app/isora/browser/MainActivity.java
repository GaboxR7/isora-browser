package app.isora.browser;

import android.Manifest;
import android.app.Activity;
import android.app.ActivityManager;
import android.app.AlertDialog;
import android.app.DownloadManager;
import android.app.role.RoleManager;
import android.content.ActivityNotFoundException;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.ActivityInfo;
import android.content.pm.PackageManager;
import android.content.pm.ShortcutInfo;
import android.content.pm.ShortcutManager;
import android.content.res.Configuration;
import android.graphics.Bitmap;
import android.graphics.Color;
import android.graphics.Insets;
import android.graphics.drawable.Icon;
import android.net.Uri;
import android.net.http.SslError;
import android.os.Build;
import android.os.Bundle;
import android.os.Environment;
import android.os.Handler;
import android.os.Looper;
import android.os.Message;
import android.print.PrintAttributes;
import android.print.PrintManager;
import android.provider.Settings;
import android.text.Editable;
import android.text.InputType;
import android.text.TextWatcher;
import android.text.format.Formatter;
import android.view.Gravity;
import android.view.KeyEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputMethodManager;
import android.webkit.CookieManager;
import android.webkit.GeolocationPermissions;
import android.webkit.HttpAuthHandler;
import android.webkit.PermissionRequest;
import android.webkit.RenderProcessGoneDetail;
import android.webkit.SslErrorHandler;
import android.webkit.URLUtil;
import android.webkit.ValueCallback;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceRequest;
import android.webkit.WebSettings;
import android.webkit.WebStorage;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.BaseAdapter;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ListView;
import android.widget.PopupWindow;
import android.widget.ProgressBar;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Set;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/** The window of Isora on a telephone. */
public class MainActivity extends Activity {
    private static final int HOME = 0, WEB = 1, LIGHT = 2;
    private static final int PICK = 1, ROLE = 2;

    /** Where a tab was, to go back to it. */
    private static final class Place {
        int mode, base, index;
        String url;
    }

    private static final class Tab {
        int mode = HOME, base, progress = 100;
        String url = "", title = "";
        WebView web;
        /** What a sleeping page had: its history and where it was. */
        Bundle asleep;
        LightView light;
        Bitmap icon;
        boolean desktop;
        /** Opened by another program, or by another tab: going back leads there. */
        boolean outside, child;
        long used, fell;
        /** The page that opened this one, which may still talk to it. */
        Tab opener;
        final ArrayDeque<Place> back = new ArrayDeque<>();
    }

    private final List<Tab> tabs = new ArrayList<>();
    private Tab now;
    private SharedPreferences prefs;
    private Store store;
    private final ExecutorService work = Executors.newSingleThreadExecutor();
    private final Handler main = new Handler(Looper.getMainLooper());
    private String agent;

    private FrameLayout root, content, cover;
    private LinearLayout bar, findBar;
    private EditText address, findText;
    private ImageView lock, go;
    private TextView count, findCount;
    private ProgressBar progress;
    private ListView hints;
    private View home;
    private PopupWindow menu;
    private Runnable coverBack;
    private View full;
    private WebChromeClient.CustomViewCallback fullDone;
    private ValueCallback<Uri[]> picking;
    private Runnable granted, denied;
    private AlertDialog warning;
    private boolean shown;
    private Set<String> light;

    protected boolean secret() { return false; }

    private int dp(float v) { return Ui.dp(this, v); }

    private void say(int text) { Toast.makeText(this, text, Toast.LENGTH_SHORT).show(); }

    // ---- The window.

    @Override protected void onCreate(Bundle kept) {
        super.onCreate(kept);
        prefs = getSharedPreferences("isora", MODE_PRIVATE);
        store = new Store(this);
        build();
        if (Build.VERSION.SDK_INT >= 33) getOnBackInvokedDispatcher().registerOnBackInvokedCallback(0, this::back);
        if (!secret()) { recall(); work.execute(() -> PrivateActivity.sweep(this)); }
        boolean again = kept != null || (getIntent().getFlags() & Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY) != 0;
        if ((again || !arrived(getIntent())) && now == null) add("", false);
        else if (now == null) select(tabs.get(tabs.size() - 1));
    }

    private void build() {
        root = new FrameLayout(this);
        root.setBackgroundColor(secret() ? Ui.PRIVATE : Ui.INK);
        root.setFocusableInTouchMode(true);
        root.setDefaultFocusHighlightEnabled(false);
        content = new FrameLayout(this);
        content.setBackgroundColor(Ui.FIELD);

        lock = new ImageView(this);
        lock.setScaleType(ImageView.ScaleType.CENTER_INSIDE);
        lock.setPadding(dp(12), dp(11), dp(6), dp(11));
        lock.setOnClickListener(v -> {
            if (now.mode != HOME) new AlertDialog.Builder(this).setTitle(Address.host(now.url)).setMessage(now.url.startsWith("https:") ? R.string.is_private : R.string.not_private).setPositiveButton(R.string.accept, null).show();
        });
        address = new EditText(this);
        address.setBackground(null);
        address.setSingleLine(true);
        address.setTextSize(16);
        address.setTextColor(Ui.TEXT);
        address.setHintTextColor(Ui.FAINT);
        address.setHint(R.string.hint);
        address.setPadding(0, 0, 0, 0);
        address.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI);
        address.setImeOptions(EditorInfo.IME_ACTION_GO | EditorInfo.IME_FLAG_NO_EXTRACT_UI | (secret() ? EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING : 0));
        address.setSelectAllOnFocus(true);
        address.setOnEditorActionListener((v, id, e) -> {
            if (e != null && e.getAction() != KeyEvent.ACTION_DOWN) return true;
            typed(address.getText().toString());
            return true;
        });
        address.setOnFocusChangeListener((v, on) -> {
            if (now == null) return;
            if (on) {
                address.setText(now.mode == HOME ? "" : now.url);
                address.selectAll();
                suggest("");
            } else {
                hints.setVisibility(View.GONE);
            }
            refresh();
        });
        address.addTextChangedListener(new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s, int a, int b, int c) {}
            @Override public void onTextChanged(CharSequence s, int a, int b, int c) {}
            @Override public void afterTextChanged(Editable e) {
                if (address.hasFocus()) suggest(e.toString().equals(now.url) ? "" : e.toString());
            }
        });
        go = Ui.icon(this, R.drawable.i_reload, R.string.reload, v -> {
            if (address.hasFocus()) address.setText("");
            else if (now.progress < 100 && now.web != null && now.mode == WEB) now.web.stopLoading();
            else reload();
        });
        LinearLayout pill = Ui.row(this);
        pill.setBackground(Ui.shape(this, Ui.FIELD, 14, Ui.EDGE));
        pill.addView(lock, new LinearLayout.LayoutParams(dp(38), dp(42)));
        pill.addView(address, Ui.wide(dp(42)));
        pill.addView(go, new LinearLayout.LayoutParams(dp(42), dp(42)));

        count = Ui.text(this, "1", 13, Ui.TEXT);
        count.setGravity(Gravity.CENTER);
        count.setTypeface(null, android.graphics.Typeface.BOLD);
        count.setBackground(Ui.shape(this, 0, 7, Ui.TEXT));
        FrameLayout tabsButton = new FrameLayout(this);
        tabsButton.addView(count, Ui.over(dp(25), dp(25), Gravity.CENTER));
        tabsButton.setBackground(Ui.pressed(this, 0, 24, 0));
        tabsButton.setContentDescription(getString(R.string.tabs));
        tabsButton.setOnClickListener(v -> showTabs());

        bar = Ui.row(this);
        bar.setBackgroundColor(secret() ? Ui.PRIVATE : Ui.TOOLBAR);
        bar.setPadding(dp(8), 0, dp(2), 0);
        bar.addView(pill, Ui.wide(dp(42)));
        bar.addView(tabsButton, new LinearLayout.LayoutParams(dp(46), dp(48)));
        ImageView dots = Ui.icon(this, R.drawable.i_menu, R.string.menu, null);
        dots.setOnClickListener(this::showMenu);
        bar.addView(dots, new LinearLayout.LayoutParams(dp(42), dp(48)));

        findText = new EditText(this);
        findText.setBackground(null);
        findText.setSingleLine(true);
        findText.setTextSize(16);
        findText.setTextColor(Ui.TEXT);
        findText.setHintTextColor(Ui.FAINT);
        findText.setHint(R.string.find);
        findText.setImeOptions(EditorInfo.IME_ACTION_SEARCH | EditorInfo.IME_FLAG_NO_EXTRACT_UI);
        findText.addTextChangedListener(new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s, int a, int b, int c) {}
            @Override public void onTextChanged(CharSequence s, int a, int b, int c) {}
            @Override public void afterTextChanged(Editable e) { if (now.web != null) now.web.findAllAsync(e.toString()); }
        });
        findText.setOnEditorActionListener((v, id, e) -> { if (now.web != null) now.web.findNext(true); return true; });
        findCount = Ui.text(this, "", 13, Ui.FAINT);
        findBar = Ui.row(this, Ui.icon(this, R.drawable.i_back, R.string.close, v -> endFind()));
        findBar.setBackgroundColor(Ui.TOOLBAR);
        findBar.addView(findText, Ui.wide(dp(48)));
        findBar.addView(findCount);
        findBar.addView(Ui.icon(this, R.drawable.i_up, R.string.previous, v -> { if (now.web != null) now.web.findNext(false); }));
        findBar.addView(Ui.icon(this, R.drawable.i_down, R.string.next, v -> { if (now.web != null) now.web.findNext(true); }));
        findBar.setVisibility(View.GONE);

        progress = new ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal);
        progress.setProgressTintList(android.content.res.ColorStateList.valueOf(Ui.ACCENT));
        progress.setProgressBackgroundTintList(android.content.res.ColorStateList.valueOf(0));
        progress.setMax(100);
        progress.setPadding(0, 0, 0, 0);

        hints = new ListView(this);
        hints.setBackgroundColor(Ui.FIELD);
        hints.setDivider(null);
        hints.setVisibility(View.GONE);

        FrameLayout top = new FrameLayout(this);
        top.addView(bar, Ui.over(Ui.FULL, Ui.FULL, 0));
        top.addView(findBar, Ui.over(Ui.FULL, Ui.FULL, 0));
        FrameLayout below = new FrameLayout(this);
        below.addView(content, Ui.over(Ui.FULL, Ui.FULL, 0));
        below.addView(hints, Ui.over(Ui.FULL, Ui.FULL, 0));
        below.addView(progress, Ui.over(Ui.FULL, dp(3), Gravity.TOP));
        LinearLayout all = Ui.column(this);
        all.addView(top, new LinearLayout.LayoutParams(Ui.FULL, dp(56)));
        all.addView(below, new LinearLayout.LayoutParams(Ui.FULL, 0, 1));
        cover = new FrameLayout(this);
        cover.setBackgroundColor(Ui.FIELD);
        cover.setClickable(true);
        cover.setVisibility(View.GONE);
        root.addView(all, Ui.over(Ui.FULL, Ui.FULL, 0));
        root.addView(cover, Ui.over(Ui.FULL, Ui.FULL, 0));
        // The pages do not go under the bars of the telephone nor its keyboard.
        if (Build.VERSION.SDK_INT >= 30) {
            getWindow().setDecorFitsSystemWindows(false);
            root.setOnApplyWindowInsetsListener((v, in) -> {
                Insets b = in.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout()), k = in.getInsets(WindowInsets.Type.ime());
                v.setPadding(b.left, b.top, b.right, Math.max(b.bottom, k.bottom));
                return WindowInsets.CONSUMED;
            });
        }
        setContentView(root);
    }

    // ---- Tabs.

    /** Opens `url`, or the start page if it is empty. */
    private Tab add(String url, boolean behind) {
        Tab t = new Tab();
        t.used = System.currentTimeMillis();
        int at = tabs.indexOf(now);
        tabs.add(at < 0 ? tabs.size() : at + 1, t);
        if (!url.isEmpty()) {
            if (behind) { t.mode = WEB; t.url = url; t.title = Address.shortHost(url); t.child = true; } else { select(t); open(url); return t; }
        }
        if (behind) refresh(); else select(t);
        return t;
    }

    private void select(Tab t) {
        if (now != null && now != t) { endFind(); endFull(); }
        address.clearFocus();
        now = t;
        t.used = System.currentTimeMillis();
        content.removeAllViews();
        if (t.mode == HOME) {
            if (home == null) home = Ui.home(this, secret(), v -> focusAddress(), this::open);
            content.addView(home);
        } else if (t.mode == LIGHT) {
            if (t.light == null) t.light = light(t.url);
            content.addView(t.light);
        } else {
            wake(t);
            content.addView(t.web);
            t.web.onResume();
            t.web.resumeTimers();
        }
        for (Tab o : tabs) if (o != t && o.web != null) o.web.onPause();
        rest(live());
        refresh();
    }

    /** How many pages stay in memory: the others keep only their history. */
    private int live() {
        ActivityManager m = (ActivityManager) getSystemService(ACTIVITY_SERVICE);
        return m.isLowRamDevice() || m.getMemoryClass() <= 128 ? 1 : 3;
    }

    private void rest(int kept) {
        List<Tab> awake = new ArrayList<>();
        for (Tab t : tabs) if (t.web != null && t != now && (now == null || t != now.opener)) awake.add(t);
        awake.sort((a, b) -> Long.compare(b.used, a.used));
        for (int i = Math.max(0, kept - 1); i < awake.size(); i++) sleep(awake.get(i));
        for (Tab t : tabs) if (t != now && t.light != null) { t.light.close(); t.light = null; }
    }

    private void sleep(Tab t) {
        Bundle b = new Bundle();
        t.asleep = t.web.saveState(b) == null ? null : b;
        discard(t);
    }

    private void discard(Tab t) {
        WebView w = t.web;
        t.web = null;
        if (w == null) return;
        if (w.getParent() != null) ((ViewGroup) w.getParent()).removeView(w);
        w.stopLoading();
        w.setWebChromeClient(null);
        w.destroy();
    }

    private void wake(Tab t) {
        if (t.web != null) return;
        t.web = web(t);
        Bundle b = t.asleep;
        t.asleep = null;
        if (b == null || t.web.restoreState(b) == null) {
            t.base = 0;
            if (!t.url.isEmpty()) t.web.loadUrl(t.url);
        }
    }

    private void close(Tab t) {
        int at = tabs.indexOf(t);
        if (at < 0) return;
        tabs.remove(at);
        for (Tab o : tabs) if (o.opener == t) o.opener = null;
        if (t == now) { endFull(); now = null; content.removeAllViews(); }
        discard(t);
        if (t.light != null) t.light.close();
        if (tabs.isEmpty()) {
            if (secret()) { finishAndRemoveTask(); return; }
            add("", false);
        } else if (now == null) {
            select(tabs.get(Math.max(0, at - 1)));
        } else {
            refresh();
        }
    }

    private void closeAll() {
        hideCover();
        Tab t = now;
        for (Tab o : new ArrayList<>(tabs)) if (o != t) close(o);
        close(t);
    }

    /** Remembers the tabs for when the telephone closes the program. */
    private void remember() {
        if (secret()) return;
        JSONArray a = new JSONArray();
        try {
            for (Tab t : tabs) if (t.mode != HOME) a.put(new JSONObject().put("u", t.url).put("t", t.title).put("l", t.mode == LIGHT).put("d", t.desktop).put("now", t == now));
        } catch (JSONException never) {
            return;
        }
        prefs.edit().putString("tabs", a.toString()).apply();
    }

    private void recall() {
        try {
            JSONArray a = new JSONArray(prefs.getString("tabs", "[]"));
            Tab last = null;
            for (int i = 0; i < a.length(); i++) {
                JSONObject o = a.getJSONObject(i);
                Tab t = new Tab();
                t.url = o.getString("u");
                if (!Address.web(t.url)) continue;
                t.title = o.optString("t");
                t.mode = o.optBoolean("l") ? LIGHT : WEB;
                t.desktop = o.optBoolean("d");
                tabs.add(t);
                if (o.optBoolean("now")) last = t;
            }
            if (last != null) select(last);
        } catch (JSONException broken) {
            tabs.clear();
        }
    }

    // ---- Going to places.

    private void typed(String text) {
        String to = Address.destination(text, prefs.getInt("engine", 0));
        address.clearFocus();
        hideKeyboard();
        if (!to.isEmpty()) open(to);
    }

    /** Opens an address in this tab, with the engine that this site has. */
    private void open(String url) {
        if (!Address.web(url)) return;
        boolean light = lightSites().contains(Address.host(url)) && Motor.READY;
        leave(light);
        if (light) showLight(url); else showWeb(url);
    }

    /** Notes where the tab is, to be able to go back. */
    private void leave(boolean toLight) {
        // The history of the web engine already leads back inside it.
        if (now.mode == WEB && !toLight) return;
        Place p = new Place();
        p.mode = now.mode;
        p.url = now.url;
        p.base = now.base;
        p.index = index(now);
        now.back.push(p);
    }

    private static int index(Tab t) { return t.web == null ? -1 : t.web.copyBackForwardList().getCurrentIndex(); }

    private void showWeb(String url) {
        Tab t = now;
        boolean same = t.mode == WEB && t.web != null && index(t) >= t.base;
        if (t.light != null) { t.light.close(); t.light = null; }
        t.mode = WEB;
        t.url = url;
        t.title = Address.shortHost(url);
        if (t.web == null) if (t.asleep != null) wake(t); else t.web = web(t);
        if (!same) t.base = index(t) + 1;
        if (t.web.getParent() == null) { content.removeAllViews(); content.addView(t.web); t.web.onResume(); t.web.resumeTimers(); }
        t.web.loadUrl(url);
        refresh();
    }

    private void showLight(String url) {
        Tab t = now;
        if (t.light != null) t.light.close();
        if (t.web != null) t.web.onPause();
        t.mode = LIGHT;
        t.url = url;
        t.title = Address.shortHost(url);
        t.icon = null;
        t.progress = 30;
        t.light = light(url);
        content.removeAllViews();
        content.addView(t.light);
        refresh();
    }

    private LightView light(String url) {
        return new LightView(this, url, new LightView.Events() {
            @Override public void ready(LightView v) {
                Tab t = of(v);
                if (t == null) return;
                t.url = v.url;
                t.title = v.title.isEmpty() ? Address.shortHost(v.url) : v.title;
                t.progress = 100;
                visited(t.url, t.title);
                refresh();
            }
            @Override public void failed(LightView v, String at) {
                // The engine of Android goes on with it.
                if (of(v) == now && now != null) showWeb(at);
            }
            @Override public void link(String to) { openLight(to); }
            @Override public void linkHeld(String to) { held(to, null); }
        });
    }

    private Tab of(LightView v) {
        for (Tab t : tabs) if (t.light == v) return t;
        return null;
    }

    private void openLight(String url) {
        if (Address.web(url)) open(url); else outside(null, Uri.parse(url), true);
    }

    private Set<String> lightSites() {
        if (light == null) light = new HashSet<>(prefs.getStringSet("light", new HashSet<>(Arrays.asList("news.ycombinator.com"))));
        return light;
    }

    private void toggleLight() {
        String host = Address.host(now.url);
        boolean on = lightSites().add(host);
        if (!on) light.remove(host);
        if (!secret()) prefs.edit().putStringSet("light", new HashSet<>(light)).apply();
        if (on) Toast.makeText(this, R.string.light_note, Toast.LENGTH_LONG).show();
        String url = now.url;
        leave(on);
        if (on) showLight(url); else showWeb(url);
    }

    private void reload() {
        if (now.mode == LIGHT) showLight(now.url); else if (now.mode == WEB && now.web != null) now.web.reload();
    }

    private void back() {
        if (now == null) return;
        if (full != null) { endFull(); return; }
        if (menu != null && menu.isShowing()) { menu.dismiss(); return; }
        if (cover.getVisibility() == View.VISIBLE) { if (coverBack != null) coverBack.run(); else hideCover(); return; }
        if (findBar.getVisibility() == View.VISIBLE) { endFind(); return; }
        if (address.hasFocus()) { address.clearFocus(); hideKeyboard(); return; }
        if (now.mode == WEB && now.web != null && now.web.canGoBack() && index(now) > now.base) { now.web.goBack(); return; }
        if (now.back.isEmpty()) {
            Tab t = now;
            boolean more = tabs.size() > 1;
            if (!t.child || !more) moveTaskToBack(true);
            if (more && (t.child || t.outside)) close(t);
            return;
        }
        Place p = now.back.pop();
        if (now.light != null && p.mode != LIGHT) { now.light.close(); now.light = null; }
        if (now.mode == WEB && now.web != null && p.mode != WEB) { now.web.stopLoading(); now.web.onPause(); }
        now.icon = null;
        now.progress = 100;
        if (p.mode == LIGHT) { showLight(p.url); return; }
        now.mode = p.mode;
        now.url = p.url;
        now.base = p.base;
        if (p.mode == WEB) {
            boolean had = now.web != null || now.asleep != null;
            wake(now);
            if (had) now.base = p.base;
            int step = p.index - index(now);
            if (p.index >= 0 && step != 0 && now.web.canGoBackOrForward(step)) now.web.goBackOrForward(step);
        }
        if (p.mode == HOME) now.title = "";
        select(now);
    }

    @Override public void onBackPressed() { back(); }

    @Override protected void onNewIntent(Intent i) {
        super.onNewIntent(i);
        arrived(i);
    }

    /** Another program asked to open something. Only addresses of the web are taken. */
    private boolean arrived(Intent i) {
        if (i == null || i.getAction() == null) return false;
        String url = "";
        if (Intent.ACTION_VIEW.equals(i.getAction()) && i.getData() != null) url = i.getData().toString();
        else if (Intent.ACTION_WEB_SEARCH.equals(i.getAction()) && i.getStringExtra("query") != null) url = Address.destination(i.getStringExtra("query"), prefs.getInt("engine", 0));
        i.setAction(null);
        if (!Address.web(url)) return false;
        hideCover();
        Tab t = add(url, false);
        t.outside = true;
        t.back.clear();
        return true;
    }

    /** An address that is not of the web, for another program. `from` is the page that asks, or null if it is a light one. */
    private void outside(WebView from, Uri to, boolean asked) {
        String scheme = to.getScheme() == null ? "" : to.getScheme().toLowerCase(Locale.ROOT);
        if (scheme.isEmpty() || Arrays.asList("javascript", "file", "content", "data", "blob", "about").contains(scheme)) return;
        Intent i;
        String instead = null;
        if (scheme.equals("intent")) {
            try {
                i = Intent.parseUri(to.toString(), Intent.URI_INTENT_SCHEME);
            } catch (java.net.URISyntaxException | RuntimeException wrong) {
                return;
            }
            instead = i.getStringExtra("browser_fallback_url");
            // A page must not reach the inside of other programs, nor of this one.
            i.setComponent(null);
            i.setSelector(null);
            i.setFlags(0);
            if (i.getData() != null && Arrays.asList("file", "content", "javascript").contains(String.valueOf(i.getData().getScheme()).toLowerCase(Locale.ROOT))) return;
        } else {
            i = new Intent(Intent.ACTION_VIEW, to);
        }
        i.addCategory(Intent.CATEGORY_BROWSABLE);
        i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        String web = Address.web(instead) ? instead : null;
        // Without a touch it is the page that wants to leave, not the person.
        // It goes on in the page that asked, and the bar says so when it gets there.
        Runnable other = () -> { if (from == null) open(web); else if (from.isAttachedToWindow() || !asked) from.loadUrl(web); };
        if (!asked) { if (web != null) other.run(); return; }
        Intent go = i;
        new AlertDialog.Builder(this).setMessage(getString(R.string.other_app, now.mode == HOME ? "Isora" : Address.shortHost(now.url)))
            .setPositiveButton(R.string.open, (d, w) -> {
                try {
                    startActivity(go);
                } catch (ActivityNotFoundException | SecurityException none) {
                    if (web != null) other.run(); else say(R.string.no_app);
                }
            }).setNegativeButton(R.string.cancel, null).show();
    }

    // ---- The web engine of Android.

    private WebView web(Tab t) {
        WebView w = new WebView(this);
        WebSettings s = w.getSettings();
        s.setJavaScriptEnabled(true);
        s.setDomStorageEnabled(true);
        s.setBuiltInZoomControls(true);
        s.setDisplayZoomControls(false);
        s.setUseWideViewPort(true);
        s.setLoadWithOverviewMode(true);
        s.setSupportMultipleWindows(true);
        s.setJavaScriptCanOpenWindowsAutomatically(false);
        s.setAllowFileAccess(false);
        s.setAllowContentAccess(false);
        s.setMixedContentMode(WebSettings.MIXED_CONTENT_NEVER_ALLOW);
        s.setTextZoom(prefs.getInt("zoom", 100));
        if (Build.VERSION.SDK_INT >= 33) s.setAlgorithmicDarkeningAllowed(prefs.getBoolean("dark", false));
        if (secret()) s.setSaveFormData(false);
        if (agent == null) agent = s.getUserAgentString();
        if (t.desktop) s.setUserAgentString(desktopAgent());
        CookieManager.getInstance().setAcceptThirdPartyCookies(w, prefs.getBoolean("third", false));
        // A page behind may be let go before the program is.
        w.setRendererPriorityPolicy(WebView.RENDERER_PRIORITY_BOUND, true);
        w.setWebViewClient(new Pages(t));
        w.setWebChromeClient(new Chrome(t));
        w.setFindListener((at, many, done) -> findCount.setText(many == 0 ? "0" : (at + 1) + "/" + many));
        w.setDownloadListener((url, who, how, type, size) -> download(url, who, how, type, size));
        w.setOnLongClickListener(v -> {
            WebView.HitTestResult h = w.getHitTestResult();
            int k = h.getType();
            boolean image = k == WebView.HitTestResult.IMAGE_TYPE || k == WebView.HitTestResult.SRC_IMAGE_ANCHOR_TYPE;
            if (!image && k != WebView.HitTestResult.SRC_ANCHOR_TYPE) return false;
            String picture = image ? h.getExtra() : null;
            if (k == WebView.HitTestResult.IMAGE_TYPE) { held(null, picture); return true; }
            Message m = new Handler(Looper.getMainLooper(), r -> { held(r.getData().getString("url"), picture); return true; }).obtainMessage();
            w.requestFocusNodeHref(m);
            return true;
        });
        return w;
    }

    /** What is called "desktop site": the same engine, said to be on a computer. */
    private String desktopAgent() {
        return agent.replaceFirst("\\([^)]*\\)", "(X11; Linux x86_64)").replaceAll("Version/\\S+ ", "").replace(" Mobile ", " ");
    }

    private final class Pages extends WebViewClient {
        private final Tab tab;
        Pages(Tab t) { tab = t; }

        @Override public boolean shouldOverrideUrlLoading(WebView w, WebResourceRequest r) {
            Uri to = r.getUrl();
            if (!Address.web(to.toString())) {
                if (r.isForMainFrame() || r.hasGesture()) outside(w, to, r.hasGesture() && tab == now);
                return true;
            }
            if (r.isForMainFrame() && r.hasGesture() && tab == now && Motor.READY && "GET".equals(r.getMethod()) && lightSites().contains(Address.host(to.toString()))) {
                leave(true);
                showLight(to.toString());
                return true;
            }
            return false;
        }

        @Override public void onPageStarted(WebView w, String url, Bitmap icon) {
            if (tab.web != w || tab.mode != WEB) return;
            tab.url = url;
            tab.title = Address.shortHost(url);
            tab.icon = null;
            refresh();
        }

        @Override public void doUpdateVisitedHistory(WebView w, String url, boolean again) {
            if (tab.web != w || tab.mode != WEB) return;
            tab.url = url;
            tab.base = Math.max(0, Math.min(tab.base, index(tab)));
            if (!again) visited(url, w.getTitle());
            refresh();
        }

        @Override public void onPageFinished(WebView w, String url) {
            if (tab.web != w || tab.mode != WEB) return;
            tab.progress = 100;
            refresh();
        }

        @Override public void onReceivedSslError(WebView w, SslErrorHandler h, SslError e) {
            h.cancel();
            if (tab == now && (warning == null || !warning.isShowing())) warning = new AlertDialog.Builder(MainActivity.this).setTitle(R.string.unsafe).setMessage(getString(R.string.unsafe_note, Address.host(e.getUrl()))).setPositiveButton(R.string.accept, null).show();
        }

        @Override public void onReceivedHttpAuthRequest(WebView w, HttpAuthHandler h, String host, String realm) {
            if (tab != now) { h.cancel(); return; }
            EditText user = new EditText(MainActivity.this), pass = new EditText(MainActivity.this);
            user.setHint(R.string.user);
            user.setSingleLine(true);
            pass.setHint(R.string.password);
            pass.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_PASSWORD);
            LinearLayout both = Ui.column(MainActivity.this, user, pass);
            both.setPadding(dp(20), dp(8), dp(20), 0);
            new AlertDialog.Builder(MainActivity.this).setTitle(getString(R.string.sign_in, host)).setView(both)
                .setPositiveButton(R.string.accept, (d, k) -> h.proceed(user.getText().toString(), pass.getText().toString()))
                .setNegativeButton(R.string.cancel, (d, k) -> h.cancel()).setOnCancelListener(d -> h.cancel()).show();
        }

        @Override public boolean onRenderProcessGone(WebView w, RenderProcessGoneDetail d) {
            // The page fell, or the telephone needed its memory: the program goes on.
            for (Tab t : tabs) if (t.web == w) {
                t.web = null;
                t.asleep = null;
                if (w.getParent() != null) ((ViewGroup) w.getParent()).removeView(w);
                w.destroy();
                if (t == now) { fullDone = null; endFull(); }
                if (t == now && t.mode == WEB && shown) {
                    boolean twice = System.currentTimeMillis() - t.fell < 20000;
                    t.fell = System.currentTimeMillis();
                    say(R.string.crashed);
                    if (twice) { t.mode = HOME; t.back.clear(); }
                    main.post(() -> { if (t == now && t.web == null) select(t); });
                }
                return true;
            }
            w.destroy();
            return true;
        }
    }

    private final class Chrome extends WebChromeClient {
        private final Tab tab;
        Chrome(Tab t) { tab = t; }

        @Override public void onProgressChanged(WebView w, int p) {
            if (tab.mode != WEB) return;
            tab.progress = p;
            if (tab == now) showProgress();
        }

        @Override public void onReceivedTitle(WebView w, String title) {
            if (tab.mode != WEB || title == null || title.isEmpty()) return;
            tab.title = title;
            visited(tab.url, title);
            refresh();
        }

        @Override public void onReceivedIcon(WebView w, Bitmap icon) {
            if (icon != null) tab.icon = Bitmap.createScaledBitmap(icon, dp(24), dp(24), true);
        }

        @Override public boolean onCreateWindow(WebView w, boolean dialog, boolean touched, Message m) {
            if (!touched) return false;
            Tab t = new Tab();
            t.mode = WEB;
            t.child = true;
            t.opener = tab;
            t.desktop = tab.desktop;
            t.web = web(t);
            tabs.add(tabs.indexOf(tab) + 1, t);
            ((WebView.WebViewTransport) m.obj).setWebView(t.web);
            m.sendToTarget();
            select(t);
            return true;
        }

        @Override public void onCloseWindow(WebView w) { if (tab.web == w) close(tab); }

        @Override public void onGeolocationPermissionsShowPrompt(String origin, GeolocationPermissions.Callback c) {
            ask(getString(R.string.ask_place, Address.host(origin)), new String[]{Manifest.permission.ACCESS_FINE_LOCATION, Manifest.permission.ACCESS_COARSE_LOCATION}, 1, () -> c.invoke(origin, true, false), () -> c.invoke(origin, false, false));
        }

        @Override public void onPermissionRequest(PermissionRequest r) {
            boolean camera = false, mic = false, drm = false;
            List<String> wanted = new ArrayList<>(), need = new ArrayList<>();
            for (String k : r.getResources()) {
                if (k.equals(PermissionRequest.RESOURCE_VIDEO_CAPTURE)) { camera = true; need.add(Manifest.permission.CAMERA); }
                else if (k.equals(PermissionRequest.RESOURCE_AUDIO_CAPTURE)) { mic = true; need.add(Manifest.permission.RECORD_AUDIO); }
                else if (k.equals(PermissionRequest.RESOURCE_PROTECTED_MEDIA_ID)) drm = true;
                else continue;
                wanted.add(k);
            }
            if (wanted.isEmpty() || tab != now) { r.deny(); return; }
            int text = camera && mic ? R.string.ask_both : camera ? R.string.ask_camera : mic ? R.string.ask_mic : R.string.ask_drm;
            ask(getString(text, r.getOrigin().getHost()), need.toArray(new String[0]), need.size(), () -> r.grant(wanted.toArray(new String[0])), r::deny);
        }

        @Override public boolean onShowFileChooser(WebView w, ValueCallback<Uri[]> to, FileChooserParams how) {
            if (picking != null) picking.onReceiveValue(null);
            picking = to;
            Intent i = how.createIntent();
            if (how.getMode() == FileChooserParams.MODE_OPEN_MULTIPLE) i.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true);
            try {
                startActivityForResult(i, PICK);
            } catch (ActivityNotFoundException none) {
                picking = null;
                say(R.string.no_app);
                return false;
            }
            return true;
        }

        @Override public void onShowCustomView(View v, CustomViewCallback done) {
            if (full != null) { done.onCustomViewHidden(); return; }
            full = v;
            fullDone = done;
            v.setBackgroundColor(Color.BLACK);
            ((FrameLayout) getWindow().getDecorView()).addView(v, Ui.over(Ui.FULL, Ui.FULL, 0));
            bars(false);
            // A wide video turns the telephone; a tall one does not.
            if (tab.web != null) tab.web.evaluateJavascript("(function(){var e=document.fullscreenElement,v=e&&(e.tagName=='VIDEO'?e:e.querySelector('video'));return v?v.videoWidth>v.videoHeight:false})()", wide -> {
                if (full != null && "true".equals(wide)) setRequestedOrientation(ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE);
            });
        }

        @Override public void onHideCustomView() { endFull(); }
    }

    private void endFull() {
        if (full == null) return;
        ((FrameLayout) getWindow().getDecorView()).removeView(full);
        full = null;
        bars(true);
        setRequestedOrientation(ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED);
        WebChromeClient.CustomViewCallback d = fullDone;
        fullDone = null;
        if (d != null) d.onCustomViewHidden();
    }

    @SuppressWarnings("deprecation")
    private void bars(boolean on) {
        if (Build.VERSION.SDK_INT >= 30) {
            WindowInsetsController c = getWindow().getInsetsController();
            if (c == null) return;
            c.setSystemBarsBehavior(WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
            if (on) c.show(WindowInsets.Type.systemBars()); else c.hide(WindowInsets.Type.systemBars());
        } else {
            getWindow().getDecorView().setSystemUiVisibility(on ? 0 : View.SYSTEM_UI_FLAG_FULLSCREEN | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION | View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY);
        }
    }

    /** Asks the person, and then Android if it had not been allowed yet. `enough` permissions are needed. */
    private void ask(String text, String[] need, int enough, Runnable yes, Runnable no) {
        new AlertDialog.Builder(this).setMessage(text).setNegativeButton(R.string.block, (d, w) -> no.run()).setOnCancelListener(d -> no.run())
            .setPositiveButton(R.string.allow, (d, w) -> {
                if (has(need) >= enough) { yes.run(); return; }
                if (denied != null) denied.run();
                granted = () -> { if (has(need) >= enough) yes.run(); else no.run(); };
                denied = no;
                requestPermissions(need, 1);
            }).show();
    }

    private int has(String[] need) {
        int n = 0;
        for (String p : need) if (checkSelfPermission(p) == PackageManager.PERMISSION_GRANTED) n++;
        return n;
    }

    @Override public void onRequestPermissionsResult(int code, String[] what, int[] how) {
        Runnable r = granted;
        granted = denied = null;
        if (r != null) r.run();
    }

    @Override protected void onActivityResult(int code, int result, Intent data) {
        if (code != PICK || picking == null) return;
        Uri[] chosen = null;
        if (result == RESULT_OK && data != null) {
            ClipData many = data.getClipData();
            if (many != null) {
                chosen = new Uri[many.getItemCount()];
                for (int i = 0; i < chosen.length; i++) chosen[i] = many.getItemAt(i).getUri();
            } else if (data.getData() != null) {
                chosen = new Uri[]{data.getData()};
            }
            // A page must not be given this program's own files.
            if (chosen != null) for (Uri u : chosen) if (u == null || !"content".equals(u.getScheme()) || String.valueOf(u.getAuthority()).startsWith(getPackageName())) { chosen = null; break; }
        }
        picking.onReceiveValue(chosen);
        picking = null;
    }

    private void download(String url, String who, String how, String type, long size) {
        if (!Address.web(url)) { say(R.string.cant_download); return; }
        String name = URLUtil.guessFileName(url, how, type).replaceAll("[\\\\/:*?\"<>|\\p{Cntrl}]", "_");
        new AlertDialog.Builder(this).setMessage(getString(R.string.download_ask, name, Address.shortHost(url) + (size > 0 ? " · " + Formatter.formatShortFileSize(this, size) : "")))
            .setNegativeButton(R.string.cancel, null).setPositiveButton(R.string.download, (d, w) -> {
                Runnable start = () -> {
                    try {
                        DownloadManager.Request r = new DownloadManager.Request(Uri.parse(url));
                        String cookies = CookieManager.getInstance().getCookie(url);
                        if (cookies != null) r.addRequestHeader("Cookie", cookies);
                        r.addRequestHeader("User-Agent", who == null ? agent : who);
                        if (type != null && !type.isEmpty()) r.setMimeType(type);
                        r.setTitle(name);
                        r.setNotificationVisibility(DownloadManager.Request.VISIBILITY_VISIBLE_NOTIFY_COMPLETED);
                        r.setDestinationInExternalPublicDir(Environment.DIRECTORY_DOWNLOADS, name);
                        ((DownloadManager) getSystemService(DOWNLOAD_SERVICE)).enqueue(r);
                        say(R.string.downloading);
                    } catch (RuntimeException refused) {
                        say(R.string.cant_download);
                    }
                };
                String[] write = {Manifest.permission.WRITE_EXTERNAL_STORAGE};
                if (Build.VERSION.SDK_INT > 28 || has(write) == 1) { start.run(); return; }
                granted = () -> { if (has(write) == 1) start.run(); else say(R.string.cant_download); };
                denied = null;
                requestPermissions(write, 1);
            }).show();
    }

    /** A link or a picture held under the finger. */
    private void held(String link, String picture) {
        List<Integer> what = new ArrayList<>();
        if (Address.web(link)) what.addAll(Arrays.asList(R.string.open_new, R.string.copy, R.string.share));
        if (Address.web(picture)) what.add(R.string.save_image);
        if (what.isEmpty()) return;
        String[] names = new String[what.size()];
        for (int i = 0; i < names.length; i++) names[i] = getString(what.get(i));
        TextView title = Ui.text(this, Address.web(link) ? link : picture, 13, Ui.SOFT);
        title.setMaxLines(3);
        title.setEllipsize(android.text.TextUtils.TruncateAt.END);
        title.setPadding(dp(24), dp(18), dp(24), dp(4));
        new AlertDialog.Builder(this).setCustomTitle(title).setItems(names, (d, i) -> {
            int k = what.get(i);
            if (k == R.string.open_new) add(link, true);
            else if (k == R.string.copy) ((ClipboardManager) getSystemService(CLIPBOARD_SERVICE)).setPrimaryClip(ClipData.newPlainText("", link));
            else if (k == R.string.share) share(link, "");
            else download(picture, null, null, null, 0);
        }).show();
    }

    // ---- What is shown around the page.

    private void refresh() {
        if (now == null) return;
        boolean typing = address.hasFocus();
        count.setText(tabs.size() > 99 ? "99" : String.valueOf(tabs.size()));
        if (!typing) address.setText(now.mode == HOME ? "" : Address.shortHost(now.url));
        lock.setImageResource(typing || now.mode == HOME ? R.drawable.i_search : now.mode == LIGHT ? R.drawable.i_light : now.url.startsWith("https:") ? R.drawable.i_lock : R.drawable.i_open);
        go.setVisibility(typing || now.mode != HOME ? View.VISIBLE : View.INVISIBLE);
        showProgress();
    }

    private void showProgress() {
        boolean busy = now.mode != HOME && now.progress < 100, typing = address.hasFocus();
        progress.setVisibility(busy ? View.VISIBLE : View.GONE);
        progress.setProgress(Math.max(8, now.progress));
        go.setImageResource(typing || (busy && now.mode == WEB) ? R.drawable.i_close : R.drawable.i_reload);
        go.setContentDescription(getString(typing ? R.string.delete : busy ? R.string.stop : R.string.reload));
    }

    private void focusAddress() {
        address.requestFocus();
        ((InputMethodManager) getSystemService(INPUT_METHOD_SERVICE)).showSoftInput(address, 0);
    }

    private void hideKeyboard() {
        ((InputMethodManager) getSystemService(INPUT_METHOD_SERVICE)).hideSoftInputFromWindow(root.getWindowToken(), 0);
    }

    private void visited(String url, String title) {
        if (secret() || !Address.web(url)) return;
        work.execute(() -> store.put(Store.HISTORY, url, title == null ? "" : title));
    }

    /** From the bookmarks and the history: what is typed is not sent to anyone. */
    private void suggest(String text) {
        List<Store.Entry> all = new ArrayList<>(store.list(Store.MARKS, text, 4));
        if (!secret()) for (Store.Entry e : store.list(Store.HISTORY, text, 14)) {
            boolean twice = false;
            for (Store.Entry o : all) twice |= o.url.equals(e.url);
            if (!twice && all.size() < 12) all.add(e);
        }
        hints.setAdapter(new Rows(all, null));
        hints.setOnItemClickListener((l, v, i, id) -> typed(all.get(i).url));
        hints.setVisibility(all.isEmpty() ? View.GONE : View.VISIBLE);
    }

    /** A list of addresses, with a button to delete each if `delete` is not null. */
    private final class Rows extends BaseAdapter {
        private final List<Store.Entry> all;
        private final java.util.function.Consumer<Store.Entry> delete;
        Rows(List<Store.Entry> all, java.util.function.Consumer<Store.Entry> delete) { this.all = all; this.delete = delete; }
        @Override public int getCount() { return all.size(); }
        @Override public Object getItem(int i) { return all.get(i); }
        @Override public long getItemId(int i) { return i; }
        @Override public View getView(int i, View old, ViewGroup in) {
            Store.Entry e = all.get(i);
            LinearLayout words = Ui.column(MainActivity.this, Ui.line(MainActivity.this, e.name(), 15, Ui.TEXT), Ui.line(MainActivity.this, e.url.replaceFirst("^https?://(www\\.)?", ""), 12, Ui.FAINT));
            LinearLayout r = Ui.row(MainActivity.this);
            r.setMinimumHeight(dp(58));
            r.setPadding(dp(20), 0, dp(delete == null ? 20 : 4), 0);
            r.addView(words, Ui.wide(Ui.WRAP));
            if (delete != null) {
                ImageView x = Ui.icon(MainActivity.this, R.drawable.i_close, R.string.delete, v -> { delete.accept(e); all.remove(e); notifyDataSetChanged(); });
                x.setFocusable(false);
                r.addView(x);
            }
            return r;
        }
    }

    // ---- The screens that cover the page.

    private LinearLayout showCover(CharSequence title, View... buttons) {
        address.clearFocus();
        hideKeyboard();
        cover.removeAllViews();
        LinearLayout head = Ui.row(this, Ui.icon(this, R.drawable.i_back, R.string.back, v -> back()));
        head.setBackgroundColor(Ui.TOOLBAR);
        head.addView(Ui.line(this, title, 18, Ui.TEXT), Ui.wide(Ui.WRAP));
        for (View b : buttons) head.addView(b);
        LinearLayout all = Ui.column(this);
        all.addView(head, new LinearLayout.LayoutParams(Ui.FULL, dp(56)));
        cover.addView(all, Ui.over(Ui.FULL, Ui.FULL, 0));
        cover.setVisibility(View.VISIBLE);
        coverBack = null;
        return all;
    }

    private void hideCover() {
        cover.setVisibility(View.GONE);
        cover.removeAllViews();
        coverBack = null;
    }

    private void showTabs() {
        ImageView plus = Ui.icon(this, R.drawable.i_plus, R.string.new_tab, v -> { hideCover(); add("", false); });
        ImageView hidden = Ui.icon(this, R.drawable.i_private, R.string.private_tab, v -> { hideCover(); openPrivate(); });
        LinearLayout all = secret() ? showCover(getString(R.string.tabs), plus) : showCover(getString(R.string.tabs), hidden, plus);
        ListView list = new ListView(this);
        list.setDivider(null);
        list.setPadding(dp(12), dp(10), dp(12), dp(10));
        list.setClipToPadding(false);
        list.setAdapter(new BaseAdapter() {
            @Override public int getCount() { return tabs.size(); }
            @Override public Object getItem(int i) { return tabs.get(i); }
            @Override public long getItemId(int i) { return i; }
            @Override public View getView(int i, View old, ViewGroup in) {
                Tab t = tabs.get(i);
                Context c = MainActivity.this;
                ImageView icon = new ImageView(c);
                if (t.icon != null) icon.setImageBitmap(t.icon); else icon.setImageResource(t.mode == LIGHT ? R.drawable.i_light : R.drawable.i_search);
                LinearLayout words = Ui.column(c, Ui.line(c, t.mode == HOME ? getString(R.string.new_tab) : t.title.isEmpty() ? Address.shortHost(t.url) : t.title, 15, Ui.TEXT));
                if (t.mode != HOME) words.addView(Ui.line(c, Address.shortHost(t.url), 12, Ui.FAINT));
                LinearLayout card = Ui.row(c);
                card.setBackground(Ui.pressed(c, Ui.TOOLBAR, 14, t == now ? Ui.ACCENT : Ui.EDGE));
                card.setPadding(dp(16), 0, dp(4), 0);
                card.addView(icon, Ui.at(dp(24), dp(24), 0, 0, dp(14), 0));
                card.addView(words, Ui.wide(Ui.WRAP));
                card.addView(Ui.icon(c, R.drawable.i_close, R.string.close, v -> { close(t); notifyDataSetChanged(); }));
                card.setOnClickListener(v -> { hideCover(); select(t); });
                FrameLayout space = new FrameLayout(c);
                space.setPadding(0, dp(4), 0, dp(4));
                space.addView(card, Ui.over(Ui.FULL, dp(64), 0));
                return space;
            }
        });
        list.setSelection(Math.max(0, tabs.indexOf(now) - 2));
        all.addView(list, new LinearLayout.LayoutParams(Ui.FULL, 0, 1));
        TextView every = Ui.text(this, getString(R.string.close_all), 15, Ui.LINKED);
        every.setGravity(Gravity.CENTER);
        every.setBackground(Ui.pressed(this, 0, 0, 0));
        every.setOnClickListener(v -> closeAll());
        all.addView(every, new LinearLayout.LayoutParams(Ui.FULL, dp(52)));
    }

    private void showList(String table, int title) {
        List<Store.Entry> found = store.list(table, "", 500);
        Rows rows = new Rows(found, e -> store.remove(table, e.url));
        ListView list = new ListView(this);
        TextView none = Ui.text(this, getString(R.string.empty), 15, Ui.FAINT);
        none.setGravity(Gravity.CENTER);
        LinearLayout all = table.equals(Store.HISTORY) ? showCover(getString(title), wordButton(R.string.delete, v -> {
            if (!found.isEmpty()) new AlertDialog.Builder(this).setMessage(R.string.clear_history_ask).setNegativeButton(R.string.cancel, null).setPositiveButton(R.string.delete, (d, w) -> {
                store.clear(table);
                found.clear();
                rows.notifyDataSetChanged();
            }).show();
        })) : showCover(getString(title));
        EditText filter = new EditText(this);
        filter.setBackground(Ui.shape(this, Ui.TOOLBAR, 14, Ui.EDGE));
        filter.setSingleLine(true);
        filter.setTextSize(15);
        filter.setTextColor(Ui.TEXT);
        filter.setHintTextColor(Ui.FAINT);
        filter.setHint(title);
        filter.setPadding(dp(16), 0, dp(16), 0);
        filter.addTextChangedListener(new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s, int a, int b, int c) {}
            @Override public void onTextChanged(CharSequence s, int a, int b, int c) {}
            @Override public void afterTextChanged(Editable e) {
                found.clear();
                found.addAll(store.list(table, e.toString(), 500));
                rows.notifyDataSetChanged();
            }
        });
        list.setDivider(null);
        list.setAdapter(rows);
        list.setOnItemClickListener((l, v, i, id) -> { String to = found.get(i).url; hideCover(); hideKeyboard(); open(to); });
        all.addView(filter, Ui.at(Ui.FULL, dp(44), dp(14), dp(12), dp(14), dp(6)));
        FrameLayout both = new FrameLayout(this);
        both.addView(list);
        both.addView(none, Ui.over(Ui.FULL, dp(120), Gravity.TOP));
        list.setEmptyView(none);
        all.addView(both, new LinearLayout.LayoutParams(Ui.FULL, 0, 1));
        filter.clearFocus();
    }

    private TextView wordButton(int text, View.OnClickListener on) {
        TextView v = Ui.text(this, getString(text), 14, Ui.LINKED);
        v.setGravity(Gravity.CENTER);
        v.setPadding(dp(16), 0, dp(16), 0);
        v.setMinHeight(dp(48));
        v.setBackground(Ui.pressed(this, 0, 24, 0));
        v.setOnClickListener(on);
        return v;
    }

    private void showSettings() {
        LinearLayout list = Ui.column(this);
        list.setPadding(0, dp(6), 0, dp(20));
        setting(list, getString(R.string.engine), Address.ENGINES[prefs.getInt("engine", 0)], () -> new AlertDialog.Builder(this).setTitle(R.string.engine).setSingleChoiceItems(Address.ENGINES, prefs.getInt("engine", 0), (d, i) -> { prefs.edit().putInt("engine", i).apply(); d.dismiss(); showSettings(); }).show());
        int[] sizes = {80, 90, 100, 115, 130, 150, 175, 200};
        String[] names = new String[sizes.length];
        int at = 2;
        for (int i = 0; i < sizes.length; i++) { names[i] = sizes[i] + " %"; if (sizes[i] == prefs.getInt("zoom", 100)) at = i; }
        int chosen = at;
        setting(list, getString(R.string.zoom), names[at], () -> new AlertDialog.Builder(this).setTitle(R.string.zoom).setSingleChoiceItems(names, chosen, (d, i) -> {
            prefs.edit().putInt("zoom", sizes[i]).apply();
            for (Tab t : tabs) if (t.web != null) t.web.getSettings().setTextZoom(sizes[i]);
            d.dismiss();
            showSettings();
        }).show());
        if (Build.VERSION.SDK_INT >= 33) choice(list, R.string.dark, "dark", on -> { for (Tab t : tabs) if (t.web != null) t.web.getSettings().setAlgorithmicDarkeningAllowed(on); });
        choice(list, R.string.third, "third", on -> { for (Tab t : tabs) if (t.web != null) CookieManager.getInstance().setAcceptThirdPartyCookies(t.web, on); });
        setting(list, getString(R.string.make_default), "", this::makeDefault);
        setting(list, getString(R.string.clear), "", () -> new AlertDialog.Builder(this).setMessage(R.string.clear_ask).setNegativeButton(R.string.cancel, null).setPositiveButton(R.string.delete, (d, w) -> clear()).show());
        String version = "";
        try { version = getPackageManager().getPackageInfo(getPackageName(), 0).versionName; } catch (PackageManager.NameNotFoundException never) { version = "?"; }
        TextView about = Ui.text(this, getString(R.string.about, version), 13, Ui.FAINT);
        about.setLineSpacing(0, 1.25f);
        list.addView(about, Ui.at(Ui.FULL, Ui.WRAP, dp(20), dp(24), dp(20), 0));
        ScrollView s = new ScrollView(this);
        s.addView(list);
        showCover(getString(R.string.settings)).addView(s, new LinearLayout.LayoutParams(Ui.FULL, 0, 1));
    }

    private LinearLayout setting(LinearLayout in, String name, String value, Runnable on) {
        LinearLayout words = Ui.column(this, Ui.text(this, name, 16, Ui.TEXT));
        if (!value.isEmpty()) words.addView(Ui.text(this, value, 13, Ui.FAINT));
        LinearLayout r = Ui.row(this);
        r.setMinimumHeight(dp(62));
        r.setPadding(dp(20), dp(6), dp(16), dp(6));
        r.setBackground(Ui.pressed(this, 0, 0, 0));
        r.addView(words, Ui.wide(Ui.WRAP));
        r.setOnClickListener(v -> on.run());
        in.addView(r, new LinearLayout.LayoutParams(Ui.FULL, Ui.WRAP));
        return r;
    }

    private void choice(LinearLayout in, int name, String key, java.util.function.Consumer<Boolean> changed) {
        android.widget.Switch s = new android.widget.Switch(this);
        s.setChecked(prefs.getBoolean(key, false));
        s.setClickable(false);
        s.setFocusable(false);
        setting(in, getString(name), "", () -> {
            boolean on = !s.isChecked();
            s.setChecked(on);
            prefs.edit().putBoolean(key, on).apply();
            changed.accept(on);
        }).addView(s);
    }

    private void makeDefault() {
        if (Build.VERSION.SDK_INT >= 29) {
            RoleManager m = getSystemService(RoleManager.class);
            if (m != null && m.isRoleAvailable(RoleManager.ROLE_BROWSER) && !m.isRoleHeld(RoleManager.ROLE_BROWSER)) {
                startActivityForResult(m.createRequestRoleIntent(RoleManager.ROLE_BROWSER), ROLE);
                return;
            }
        }
        try {
            startActivity(new Intent(Settings.ACTION_MANAGE_DEFAULT_APPS_SETTINGS));
        } catch (ActivityNotFoundException none) {
            say(R.string.no_app);
        }
    }

    private void clear() {
        if (!secret()) store.clear(Store.HISTORY);
        CookieManager.getInstance().removeAllCookies(null);
        CookieManager.getInstance().flush();
        WebStorage.getInstance().deleteAllData();
        GeolocationPermissions.getInstance().clearAll();
        WebView w = now.web != null ? now.web : new WebView(this);
        w.clearCache(true);
        if (w != now.web) w.destroy();
        for (Tab t : tabs) if (t.web != null) t.web.clearFormData();
        say(R.string.cleared);
    }

    // ---- The menu.

    private void showMenu(View from) {
        address.clearFocus();
        hideKeyboard();
        boolean page = now.mode != HOME && Address.web(now.url), web = now.mode == WEB && now.web != null;
        LinearLayout list = Ui.column(this);
        list.setPadding(0, dp(6), 0, dp(6));
        if (page) {
            boolean marked = store.has(Store.MARKS, now.url);
            ImageView forward = Ui.icon(this, R.drawable.i_forward, R.string.forward, v -> { menu.dismiss(); if (now.web != null) now.web.goForward(); });
            forward.setEnabled(web && now.web.canGoForward());
            forward.setAlpha(forward.isEnabled() ? 1 : .35f);
            ImageView star = Ui.icon(this, marked ? R.drawable.i_starred : R.drawable.i_star, R.string.add_mark, v -> {
                menu.dismiss();
                if (marked) store.remove(Store.MARKS, now.url); else store.put(Store.MARKS, now.url, now.title);
                say(marked ? R.string.mark_removed : R.string.mark_added);
            });
            ImageView send = Ui.icon(this, R.drawable.i_share, R.string.share, v -> { menu.dismiss(); share(now.url, now.title); });
            ImageView again = Ui.icon(this, R.drawable.i_reload, R.string.reload, v -> { menu.dismiss(); reload(); });
            LinearLayout top = Ui.row(this);
            for (View v : new View[]{forward, star, send, again}) top.addView(v, Ui.wide(dp(48)));
            list.addView(top, new LinearLayout.LayoutParams(Ui.FULL, dp(50)));
        }
        item(list, R.string.new_tab, null, () -> add("", false));
        if (!secret()) item(list, R.string.private_tab, null, this::openPrivate);
        item(list, R.string.bookmarks, null, () -> showList(Store.MARKS, R.string.bookmarks));
        if (!secret()) item(list, R.string.history, null, () -> showList(Store.HISTORY, R.string.history));
        item(list, R.string.downloads, null, () -> {
            try { startActivity(new Intent(DownloadManager.ACTION_VIEW_DOWNLOADS)); } catch (ActivityNotFoundException none) { say(R.string.no_app); }
        });
        if (web) {
            item(list, R.string.find, null, this::startFind);
            item(list, R.string.desktop, now.desktop, () -> {
                now.desktop = !now.desktop;
                now.web.getSettings().setUserAgentString(now.desktop ? desktopAgent() : null);
                now.web.reload();
            });
        }
        if (page && Motor.READY) item(list, R.string.light, now.mode == LIGHT, this::toggleLight);
        if (web) item(list, R.string.print, null, () -> ((PrintManager) getSystemService(PRINT_SERVICE)).print("Isora " + now.title, now.web.createPrintDocumentAdapter("Isora " + now.title), new PrintAttributes.Builder().build()));
        if (page && !secret()) item(list, R.string.add_home, null, this::addToHome);
        if (!secret()) item(list, R.string.settings, null, this::showSettings);
        ScrollView s = new ScrollView(this);
        s.addView(list);
        menu = new PopupWindow(s, dp(266), Ui.WRAP, true);
        menu.setBackgroundDrawable(Ui.shape(this, Ui.TOOLBAR, 16, Ui.EDGE));
        menu.setElevation(dp(10));
        s.setClipToOutline(true);
        menu.showAsDropDown(from, 0, -dp(4), Gravity.END);
    }

    private void item(LinearLayout in, int name, Boolean on, Runnable does) {
        LinearLayout r = Ui.row(this);
        r.setPadding(dp(20), 0, dp(12), 0);
        r.setBackground(Ui.pressed(this, 0, 0, 0));
        r.addView(Ui.line(this, getString(name), 15, Ui.TEXT), Ui.wide(Ui.WRAP));
        if (on != null) {
            android.widget.CheckBox c = new android.widget.CheckBox(this);
            c.setChecked(on);
            c.setClickable(false);
            c.setFocusable(false);
            r.addView(c);
        }
        r.setOnClickListener(v -> { menu.dismiss(); does.run(); });
        in.addView(r, new LinearLayout.LayoutParams(Ui.FULL, dp(46)));
    }

    private void openPrivate() { startActivity(new Intent(this, PrivateActivity.class).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)); }

    private void share(String url, String title) {
        startActivity(Intent.createChooser(new Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, url).putExtra(Intent.EXTRA_SUBJECT, title), null));
    }

    private void addToHome() {
        ShortcutManager m = getSystemService(ShortcutManager.class);
        if (m == null || !m.isRequestPinShortcutSupported()) { say(R.string.no_app); return; }
        Intent i = new Intent(Intent.ACTION_VIEW, Uri.parse(now.url), this, MainActivity.class);
        m.requestPinShortcut(new ShortcutInfo.Builder(this, now.url).setShortLabel(now.title.isEmpty() ? Address.shortHost(now.url) : now.title)
            .setIcon(now.icon != null ? Icon.createWithBitmap(now.icon) : Icon.createWithResource(this, R.mipmap.icon)).setIntent(i).build(), null);
    }

    private void startFind() {
        findBar.setVisibility(View.VISIBLE);
        bar.setVisibility(View.INVISIBLE);
        findCount.setText("");
        findText.setText("");
        findText.requestFocus();
        ((InputMethodManager) getSystemService(INPUT_METHOD_SERVICE)).showSoftInput(findText, 0);
    }

    private void endFind() {
        if (findBar.getVisibility() != View.VISIBLE) return;
        if (now != null && now.web != null) now.web.clearMatches();
        findText.clearFocus();
        hideKeyboard();
        findBar.setVisibility(View.GONE);
        bar.setVisibility(View.VISIBLE);
    }

    // ---- Its life.

    @Override protected void onStart() {
        super.onStart();
        shown = true;
        if (now == null) return;
        if (now.mode == WEB && now.web == null) select(now);
        if (now.web != null) { if (now.mode == WEB) now.web.onResume(); now.web.resumeTimers(); }
    }

    @Override protected void onStop() {
        super.onStop();
        shown = false;
        remember();
        CookieManager.getInstance().flush();
        // Nothing goes on behind: neither sound nor battery.
        if (now != null && now.web != null) { now.web.onPause(); now.web.pauseTimers(); }
    }

    @Override public void onTrimMemory(int level) {
        super.onTrimMemory(level);
        if (now == null) return;
        if (level >= TRIM_MEMORY_UI_HIDDEN || level == TRIM_MEMORY_RUNNING_CRITICAL) rest(1);
        if (now.web != null) now.web.clearCache(false);
    }

    @Override public void onConfigurationChanged(Configuration c) {
        super.onConfigurationChanged(c);
        home = null;
        if (now != null && now.mode == HOME) {
            home = Ui.home(this, secret(), v -> focusAddress(), this::open);
            content.removeAllViews();
            content.addView(home);
        }
    }

    @Override protected void onDestroy() {
        for (Tab t : tabs) { discard(t); if (t.light != null) t.light.close(); }
        work.shutdown();
        super.onDestroy();
    }
}

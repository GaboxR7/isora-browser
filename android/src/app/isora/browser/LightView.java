package app.isora.browser;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.RectF;
import android.graphics.Typeface;
import android.os.Handler;
import android.os.Looper;
import android.view.GestureDetector;
import android.view.MotionEvent;
import android.view.View;
import android.widget.OverScroller;
import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.Charset;
import java.nio.charset.StandardCharsets;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import java.util.concurrent.atomic.AtomicLong;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** A page drawn by the engine in Blood. It has no scripts and no forms: it is to read. */
final class LightView extends View {
    interface Events {
        void ready(LightView v);
        /** The engine is not enough for this page. */
        void failed(LightView v, String url);
        void link(String url);
        void linkHeld(String url);
    }

    private static final String AGENT = "Mozilla/5.0 (Linux; Android) Isora/1.0 Mobile";
    private static final int HTML = 4 << 20, SHEET = 1 << 20, PICTURE = 4 << 20, TOGETHER = 32 << 20, PIXELS = 12 << 20;
    private static final ExecutorService WORK = Executors.newCachedThreadPool(r -> new Thread(null, r, "motor", 8 << 20)), NET = Executors.newFixedThreadPool(4);
    private static final Handler MAIN = new Handler(Looper.getMainLooper());

    String url, title = "";
    private final Events events;
    private final float scale;
    private final OverScroller scroller;
    private final GestureDetector gestures;
    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG | Paint.FILTER_BITMAP_FLAG);
    private final Map<Integer, Paint> fonts = new HashMap<>();
    private final RectF box = new RectF();
    private String html;
    private final Map<String, byte[]> sheets = new LinkedHashMap<>();
    private final Map<String, int[]> sizes = new ConcurrentHashMap<>();
    private volatile Map<String, Bitmap> bitmaps = new HashMap<>();
    private volatile Page page;
    private volatile boolean gone;
    private volatile int laidOut;

    LightView(Context c, String url, Events events) {
        super(c);
        this.url = url;
        this.events = events;
        scale = getResources().getDisplayMetrics().density;
        scroller = new OverScroller(c);
        setBackgroundColor(0xFFFFFFFF);
        setFocusable(true);
        setVerticalScrollBarEnabled(true);
        gestures = new GestureDetector(c, new GestureDetector.SimpleOnGestureListener() {
            @Override public boolean onDown(MotionEvent e) { scroller.forceFinished(true); return true; }
            @Override public boolean onScroll(MotionEvent a, MotionEvent b, float dx, float dy) { to(getScrollY() + (int) dy); return true; }
            @Override public boolean onFling(MotionEvent a, MotionEvent b, float vx, float vy) {
                scroller.fling(0, getScrollY(), 0, (int) -vy, 0, 0, 0, bottom());
                postInvalidateOnAnimation();
                return true;
            }
            @Override public boolean onSingleTapUp(MotionEvent e) {
                String l = linkAt(e.getX(), e.getY());
                if (l != null) { playSoundEffect(android.view.SoundEffectConstants.CLICK); events.link(l); }
                return true;
            }
            @Override public void onLongPress(MotionEvent e) {
                String l = linkAt(e.getX(), e.getY());
                if (l != null) events.linkHeld(l);
            }
        });
    }

    void close() {
        gone = true;
        page = null;
        bitmaps = new HashMap<>();
    }

    // ---- Loading, away from the screen's thread.

    @Override protected void onSizeChanged(int w, int h, int ow, int oh) {
        super.onSizeChanged(w, h, ow, oh);
        int width = Math.round(w / scale), height = Math.round(h / scale);
        if (width < 50 || width == laidOut) return;
        boolean first = laidOut == 0;
        laidOut = width;
        WORK.execute(() -> {
            try {
                if (first) load(width, height); else remake(width, height);
            } catch (OutOfMemoryError | RuntimeException broken) {
                if (page == null) fail();
            }
        });
    }

    private synchronized void load(int width, int height) {
        Answer a = get(url, HTML, "text/html,application/xhtml+xml");
        if (gone) return;
        if (a == null || a.type == null || !a.type.contains("html")) { fail(); return; }
        url = a.url;
        html = text(a);
        make(width, height, true);
        Page p = page;
        if (gone || p == null || p.pictures.isEmpty()) return;
        // The pictures afterwards: the text can already be read.
        Map<String, byte[]> got = all(p.pictures, PICTURE);
        for (Map.Entry<String, byte[]> g : got.entrySet()) {
            BitmapFactory.Options o = new BitmapFactory.Options();
            o.inJustDecodeBounds = true;
            BitmapFactory.decodeByteArray(g.getValue(), 0, g.getValue().length, o);
            if (o.outWidth > 0 && o.outHeight > 0) sizes.put(g.getKey(), new int[]{o.outWidth, o.outHeight});
        }
        if (gone) return;
        if (!sizes.isEmpty()) make(width, height, false);
        p = page;
        if (gone || p == null) return;
        Map<String, Bitmap> made = new HashMap<>();
        int left = PIXELS;
        for (Page.Item i : p.items) {
            String name = i.kind == Page.IMAGE && i.picture >= 0 && i.picture < p.pictures.size() ? p.pictures.get(i.picture) : null;
            if (name == null || made.containsKey(name) || !sizes.containsKey(name) || !got.containsKey(name)) continue;
            BitmapFactory.Options o = new BitmapFactory.Options();
            o.inSampleSize = 1;
            int[] s = sizes.get(name);
            while (s[0] / (o.inSampleSize * 2) >= Math.max(1f, i.w * scale) || (long) s[0] * s[1] / o.inSampleSize / o.inSampleSize > 4000000) o.inSampleSize *= 2;
            left -= s[0] / o.inSampleSize * (s[1] / o.inSampleSize);
            if (left < 0) break;
            try {
                Bitmap b = BitmapFactory.decodeByteArray(got.get(name), 0, got.get(name).length, o);
                if (b != null) made.put(name, b);
            } catch (OutOfMemoryError full) {
                break;
            }
        }
        if (gone) return;
        bitmaps = made;
        postInvalidate();
    }

    private synchronized void make(int width, int height, boolean first) {
        Page p;
        try {
            p = Motor.READY ? Page.make(url, html, sheets, sizes, LETTERS, list -> all(list, SHEET), width, height) : null;
        } catch (RuntimeException broken) {
            p = null;
        }
        if (gone) return;
        if (first) {
            int letters = 0;
            if (p != null) for (Page.Item i : p.items) if (i.text != null) letters += i.text.trim().length();
            if (letters < 60) { fail(); return; }
        }
        if (p == null) return;
        page = p;
        title = p.title;
        Page shown = p;
        MAIN.post(() -> {
            if (gone) return;
            setBackgroundColor(shown.canvas | 0xFF000000);
            StringBuilder said = new StringBuilder(title).append(". ");
            for (Page.Item i : shown.items) if (i.text != null && said.length() < 4000) said.append(i.text).append(' ');
            setContentDescription(said);
            to(getScrollY());
            invalidate();
            if (first) events.ready(this);
        });
    }

    private synchronized void remake(int width, int height) { if (html != null && !gone && width == laidOut) make(width, height, false); }

    private void fail() { MAIN.post(() -> { if (!gone) events.failed(this, url); }); }

    private static final class Answer { String url, type; byte[] body; }

    private Map<String, byte[]> all(List<String> urls, int most) {
        Map<String, Future<Answer>> asked = new LinkedHashMap<>();
        AtomicLong sum = new AtomicLong();
        for (String u : urls) asked.put(u, NET.submit(() -> {
            Answer a = gone || sum.get() > TOGETHER ? null : get(u, most, "*/*");
            if (a != null) sum.addAndGet(a.body.length);
            return a;
        }));
        Map<String, byte[]> out = new HashMap<>();
        for (Map.Entry<String, Future<Answer>> f : asked.entrySet()) {
            try {
                Answer a = f.getValue().get();
                if (a != null) out.put(f.getKey(), a.body);
            } catch (Exception missing) {
                // A page is shown without what does not arrive.
            }
        }
        return out;
    }

    /** At most `most` bytes, without cookies. Returns null if it could not. */
    private static Answer get(String from, int most, String accept) {
        String at = from;
        try {
            for (int hop = 0; hop < 8; hop++) {
                if (!Address.web(at)) return null;
                HttpURLConnection c = (HttpURLConnection) new URL(at).openConnection();
                try {
                    c.setConnectTimeout(10000);
                    c.setReadTimeout(15000);
                    c.setInstanceFollowRedirects(false);
                    c.setRequestProperty("User-Agent", AGENT);
                    c.setRequestProperty("Accept", accept);
                    c.setRequestProperty("Accept-Language", java.util.Locale.getDefault().toLanguageTag());
                    int code = c.getResponseCode();
                    String next = c.getHeaderField("Location");
                    if (code >= 300 && code < 400 && next != null) {
                        String to = new URL(new URL(at), next).toString();
                        // Never from an encrypted page to one that is not.
                        if (at.startsWith("https:") && !to.startsWith("https:")) return null;
                        at = to;
                        continue;
                    }
                    if (code != 200) return null;
                    ByteArrayOutputStream o = new ByteArrayOutputStream();
                    byte[] b = new byte[16384];
                    try (InputStream in = c.getInputStream()) {
                        for (int n; (n = in.read(b)) > 0; ) {
                            o.write(b, 0, n);
                            if (o.size() > most) return null;
                        }
                    }
                    Answer a = new Answer();
                    a.url = at;
                    a.type = c.getContentType();
                    a.body = o.toByteArray();
                    return a;
                } finally {
                    c.disconnect();
                }
            }
        } catch (Exception unreachable) {
            return null;
        }
        return null;
    }

    private static final Pattern CHARSET = Pattern.compile("charset\\s*=\\s*[\"']?\\s*([\\w-]+)", Pattern.CASE_INSENSITIVE);

    private static String text(Answer a) {
        Matcher m = CHARSET.matcher(a.type);
        String name = m.find() ? m.group(1) : null;
        if (name == null) {
            m = CHARSET.matcher(new String(a.body, 0, Math.min(2048, a.body.length), StandardCharsets.ISO_8859_1));
            if (m.find()) name = m.group(1);
        }
        try {
            return new String(a.body, name == null ? StandardCharsets.UTF_8 : Charset.forName(name));
        } catch (IllegalArgumentException unknown) {
            return new String(a.body, StandardCharsets.UTF_8);
        }
    }

    // ---- Letters.

    private static Paint font(int size, int family, boolean bold, boolean italic) {
        Paint p = new Paint(Paint.ANTI_ALIAS_FLAG | Paint.SUBPIXEL_TEXT_FLAG | Paint.LINEAR_TEXT_FLAG);
        p.setTypeface(Typeface.create(family == 1 ? Typeface.SERIF : family == 2 ? Typeface.MONOSPACE : Typeface.SANS_SERIF, (bold ? Typeface.BOLD : 0) | (italic ? Typeface.ITALIC : 0)));
        p.setTextSize(size);
        return p;
    }

    private static final Page.Letters LETTERS = new Page.Letters() {
        @Override public long[] font(int size, int family, boolean bold, boolean italic) {
            Paint p = LightView.font(size, family, bold, italic);
            Paint.FontMetrics m = p.getFontMetrics();
            long[] v = new long[387];
            v[0] = Math.round(-m.ascent);
            v[1] = Math.round(m.descent);
            v[2] = Math.round(m.leading);
            char[] one = new char[1];
            for (int i = 32; i < 384; i++) {
                one[0] = (char) i;
                v[3 + i] = Math.round(p.measureText(one, 0, 1));
            }
            return v;
        }

        @Override public int letter(int size, int family, boolean bold, boolean italic, int code) {
            return Character.isValidCodePoint(code) ? Math.round(LightView.font(size, family, bold, italic).measureText(new String(Character.toChars(code)))) : size;
        }
    };

    // ---- On the screen.

    private int bottom() {
        Page p = page;
        return p == null ? 0 : Math.max(0, Math.round(p.height * scale) - getHeight());
    }

    private void to(int y) { scrollTo(0, Math.max(0, Math.min(bottom(), y))); }

    @Override public boolean onTouchEvent(MotionEvent e) { return gestures.onTouchEvent(e) || super.onTouchEvent(e); }

    @Override public void computeScroll() {
        if (scroller.computeScrollOffset()) {
            to(scroller.getCurrY());
            postInvalidateOnAnimation();
        }
    }

    @Override protected int computeVerticalScrollRange() {
        Page p = page;
        return p == null ? getHeight() : Math.round(p.height * scale);
    }

    @Override public boolean canScrollVertically(int way) { return way < 0 ? getScrollY() > 0 : getScrollY() < bottom(); }

    private String linkAt(float px, float py) {
        Page p = page;
        if (p == null) return null;
        float x = px / scale, y = (py + getScrollY()) / scale;
        String found = null;
        // A finger is wide: what is just beside also counts, if nothing is under it.
        for (int near = 0; near <= 8 && found == null; near += 4) {
            for (Page.Item i : p.items) {
                if (i.link < 0 || i.link >= p.links.size() || x < i.left || x > i.right || y < i.top || y > i.bottom) continue;
                float top = i.kind == Page.TEXT ? i.y - i.h : i.y, low = i.kind == Page.TEXT ? i.y + i.h * .3f : i.y + i.h;
                if (x >= i.x - near && x <= i.x + i.w + near && y >= top - near && y <= low + near) found = p.links.get(i.link);
            }
        }
        return found;
    }

    @Override protected void onDraw(Canvas c) {
        Page p = page;
        if (p == null) return;
        Map<String, Bitmap> pictures = bitmaps;
        c.save();
        c.scale(scale, scale);
        float top = getScrollY() / scale, low = top + getHeight() / scale;
        for (Page.Item i : p.items) {
            float from = i.kind == Page.TEXT ? i.y - i.h * 1.5f : i.y, to = i.kind == Page.TEXT ? i.y + i.h : i.y + i.h;
            if (i.kind == 0 || to < top || from > low || i.bottom < top || i.top > low) continue;
            boolean cut = i.left > i.x || i.right < i.x + i.w || i.top > from || i.bottom < to;
            if (cut) { c.save(); c.clipRect(i.left, i.top, i.right, i.bottom); }
            if (i.kind == Page.TEXT) text(c, i); else if (i.kind == Page.FILL) fill(c, i); else picture(c, i, p, pictures);
            if (cut) c.restore();
        }
        c.restore();
    }

    private void fill(Canvas c, Page.Item i) {
        box.set(i.x, i.y, i.x + i.w, i.y + i.h);
        paint.setStyle(Paint.Style.FILL);
        paint.setColor(i.color);
        if (i.color >>> 24 != 0) if (i.radius > 0) c.drawRoundRect(box, i.radius, i.radius, paint); else c.drawRect(box, paint);
        if (i.edge > 0) {
            paint.setStyle(Paint.Style.STROKE);
            paint.setStrokeWidth(i.edge);
            paint.setColor(i.edgeColor);
            box.inset(i.edge / 2f, i.edge / 2f);
            c.drawRoundRect(box, i.radius, i.radius, paint);
        }
    }

    private void text(Canvas c, Page.Item i) {
        Paint f = fonts.get(i.font);
        if (f == null) {
            f = font(Page.size(i.font), Page.family(i.font), Page.bold(i.font), Page.italic(i.font));
            fonts.put(i.font, f);
        }
        f.setTextScaleX(1);
        // The engine counts whole pixels: the text is fitted to the place it left.
        float wide = f.measureText(i.text);
        if (wide > 0) f.setTextScaleX(Math.max(.88f, Math.min(1.12f, i.w / wide)));
        f.setColor(i.color);
        c.drawText(i.text, i.x, i.y, f);
        if (i.line != 0) {
            paint.setStyle(Paint.Style.FILL);
            paint.setColor(i.line);
            c.drawRect(i.x, i.y + 2, i.x + i.w, i.y + 3, paint);
        }
    }

    private void picture(Canvas c, Page.Item i, Page p, Map<String, Bitmap> pictures) {
        Bitmap b = i.picture >= 0 && i.picture < p.pictures.size() ? pictures.get(p.pictures.get(i.picture)) : null;
        if (b == null) return;
        box.set(i.x, i.y, i.x + i.w, i.y + i.h);
        c.drawBitmap(b, null, box, paint);
    }
}

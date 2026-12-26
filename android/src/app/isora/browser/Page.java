package app.isora.browser;

import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;

/** A page laid out by {@link Motor}. Nothing here is of Android, so that it can be tried without a telephone. */
final class Page {
    static final int FILL = 1, TEXT = 2, IMAGE = 3;
    private static final int CELLS = 388, ASKED = 20000, HEAD = 4;
    private static final long LETTERS = 2097152;

    static final class Item {
        int kind, x, y, w, h, color, radius, edge, edgeColor, font, line, link, picture, left, top, right, bottom;
        String text;
    }

    /** What the telephone knows of its letters. */
    interface Letters {
        /** Ascent, descent, gap and the widths of the first 384 letters. */
        long[] font(int size, int family, boolean bold, boolean italic);
        int letter(int size, int family, boolean bold, boolean italic, int code);
    }

    /** Downloads several addresses at once; what did not arrive is missing from the answer. */
    interface Net {
        Map<String, byte[]> get(List<String> urls);
    }

    String title = "";
    int canvas, height;
    final List<String> pictures = new ArrayList<>(), links = new ArrayList<>();
    final List<Item> items = new ArrayList<>();

    /** The widths known so far, shared by every page. */
    private static final Map<Long, long[]> FONTS = new LinkedHashMap<>();
    private static final TreeMap<Long, Long> WIDTHS = new TreeMap<>();

    static int size(int font) { return font >> 6; }
    static int family(int font) { return font >> 2 & 15; }
    static boolean bold(int font) { return (font & 2) != 0; }
    static boolean italic(int font) { return (font & 1) != 0; }

    private List<String> lacking = new ArrayList<>();
    private boolean again;

    /** Returns null if the engine could not with it. It waits for the network: not in the screen's thread. */
    static Page make(String url, String html, Map<String, byte[]> sheets, Map<String, int[]> sizes, Letters letters, Net net, int width, int height) {
        byte[] source = html.getBytes(StandardCharsets.UTF_8);
        for (int turn = 0; turn < 10; turn++) {
            Page p = once(input(url, source, sheets, sizes), letters, width, height);
            if (p == null || (p.lacking.isEmpty() && !p.again)) return p;
            if (p.lacking.isEmpty()) continue;
            Map<String, byte[]> got = net.get(p.lacking);
            for (String one : p.lacking) sheets.put(one, got.containsKey(one) ? got.get(one) : new byte[0]);
        }
        return null;
    }

    /** What was typed in the address bar, as an address. */
    static String destination(String typed, int engine) {
        byte[] b = typed.getBytes(StandardCharsets.UTF_8);
        long in = give(b), out = 0;
        try {
            if (in == 0 || (out = Motor.destino(in, b.length, engine)) == 0) return "";
            Page p = new Page();
            p.at = out + 8;
            p.end = p.at + Motor.lee(out) * 8;
            return p.words();
        } finally {
            Motor.suelta(in);
            Motor.suelta(out);
        }
    }

    /** Copies the bytes to where the engine can read them. */
    private static long give(byte[] b) {
        long in = Motor.lugar(b.length + 8L);
        if (in == 0) return 0;
        ByteBuffer all = ByteBuffer.wrap(java.util.Arrays.copyOf(b, b.length + 8)).order(ByteOrder.LITTLE_ENDIAN);
        for (int i = 0; i < b.length; i += 8) Motor.pon(in + i, all.getLong(i));
        return in;
    }

    /** One pass of the engine, that only does one page at a time. */
    private static synchronized Page once(byte[] input, Letters letters, int width, int height) {
        long in = give(input), table = table(), out = 0;
        try {
            if (in == 0 || table == 0 || (out = Motor.hace(in, input.length, table, width, height)) == 0) return null;
            Page p = new Page();
            p.lacking = p.read(out);
            if (p.lacking.isEmpty()) p.again = learn(table, letters);
            return p;
        } finally {
            Motor.suelta(in);
            Motor.suelta(table);
            Motor.suelta(out);
        }
    }
    private static void text(java.io.ByteArrayOutputStream o, byte[] t) {
        number(o, t.length);
        o.write(t, 0, t.length);
    }

    private static void number(java.io.ByteArrayOutputStream o, long v) {
        for (int i = 0; i < 8; i++) o.write((int) (v >> i * 8));
    }

    private static byte[] input(String url, byte[] html, Map<String, byte[]> sheets, Map<String, int[]> sizes) {
        java.io.ByteArrayOutputStream o = new java.io.ByteArrayOutputStream(html.length + 65536);
        text(o, url.getBytes(StandardCharsets.UTF_8));
        text(o, html);
        number(o, sheets.size());
        for (Map.Entry<String, byte[]> s : sheets.entrySet()) {
            text(o, s.getKey().getBytes(StandardCharsets.UTF_8));
            text(o, s.getValue());
        }
        number(o, sizes.size());
        for (Map.Entry<String, int[]> s : sizes.entrySet()) {
            text(o, s.getKey().getBytes(StandardCharsets.UTF_8));
            number(o, s.getValue()[0]);
            number(o, s.getValue()[1]);
        }
        return o.toByteArray();
    }

    private static long table() {
        long at = Motor.lugar((HEAD + (long) FONTS.size() * CELLS + WIDTHS.size() * 2L + ASKED + 8) * 8);
        if (at == 0) return 0;
        Motor.pon(at, FONTS.size());
        Motor.pon(at + 8, 0);
        Motor.pon(at + 16, WIDTHS.size());
        Motor.pon(at + 24, 0);
        long to = at + HEAD * 8;
        for (Map.Entry<Long, long[]> f : FONTS.entrySet()) {
            Motor.pon(to, f.getKey());
            long[] v = f.getValue();
            for (int i = 0; i < CELLS - 1; i++) Motor.pon(to + 8 + i * 8L, v[i]);
            to += CELLS * 8;
        }
        for (Map.Entry<Long, Long> w : WIDTHS.entrySet()) {
            Motor.pon(to, w.getKey());
            Motor.pon(to + 8, w.getValue());
            to += 16;
        }
        return at;
    }

    /** Measures what the engine asked for. Returns whether there was anything new. */
    private static boolean learn(long table, Letters letters) {
        long count = Motor.lee(table + 8), from = table + (HEAD + (long) FONTS.size() * CELLS + WIDTHS.size() * 2L) * 8;
        boolean more = false;
        Map<Long, long[]> fonts = new HashMap<>();
        Map<Long, Long> widths = new HashMap<>();
        for (long i = 0; i < count; i++) {
            long name = Motor.lee(from + i * 8);
            if (name < 0) {
                int f = (int) -name;
                if (!FONTS.containsKey((long) f)) fonts.put((long) f, letters.font(size(f), family(f), bold(f), italic(f)));
            } else if (!WIDTHS.containsKey(name) && !widths.containsKey(name)) {
                int f = (int) (name / LETTERS);
                widths.put(name, (long) letters.letter(size(f), family(f), bold(f), italic(f), (int) (name % LETTERS)));
            }
        }
        more = !fonts.isEmpty() || !widths.isEmpty();
        // Not without bound: a page may use many letters of many sizes.
        if (FONTS.size() + fonts.size() > 400) FONTS.clear();
        if (WIDTHS.size() + widths.size() > 60000) WIDTHS.clear();
        FONTS.putAll(fonts);
        WIDTHS.putAll(widths);
        return more;
    }

    private long at, end;

    private long next() {
        if (at >= end) throw new IllegalStateException("short");
        long v = Motor.lee(at);
        at += 8;
        return v;
    }

    private String words() {
        int n = (int) next();
        if (n < 0 || n > (end - at)) throw new IllegalStateException("text");
        ByteBuffer b = ByteBuffer.allocate((n + 7) / 8 * 8).order(ByteOrder.LITTLE_ENDIAN);
        while (b.hasRemaining()) b.putLong(next());
        return new String(b.array(), 0, n, StandardCharsets.UTF_8);
    }

    /** Reads the cells. Returns the style sheets that are missing. */
    private List<String> read(long out) {
        at = out + 8;
        end = at + Motor.lee(out) * 8;
        title = words();
        List<String> lacking = new ArrayList<>();
        for (long n = next(); n > 0; n--) lacking.add(words());
        if (!lacking.isEmpty()) return lacking;
        canvas = (int) next();
        height = (int) next();
        for (long n = next(); n > 0; n--) pictures.add(words());
        for (long n = next(); n > 0; n--) {
            Item i = new Item();
            i.kind = (int) next();
            i.x = (int) next();
            i.y = (int) next();
            i.w = (int) next();
            i.h = (int) next();
            i.color = (int) next();
            i.radius = (int) next();
            i.edge = (int) next();
            i.edgeColor = (int) next();
            i.font = (int) next();
            i.line = (int) next();
            i.link = (int) next();
            i.picture = (int) next();
            i.left = (int) next();
            i.top = (int) next();
            i.right = (int) next();
            i.bottom = (int) next();
            if (i.kind == TEXT) i.text = words();
            items.add(i);
        }
        for (long n = next(); n > 0; n--) links.add(words());
        return lacking;
    }
}

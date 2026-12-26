package app.isora.browser;

import java.util.Locale;

/** The addresses. What is typed is understood in Blood: apps/movil/address.blood. */
final class Address {
    static final String[] ENGINES = {"Google", "Bing", "DuckDuckGo"};

    private Address() {}

    static boolean web(String url) {
        String u = url == null ? "" : url.toLowerCase(Locale.ROOT);
        return u.startsWith("http://") || u.startsWith("https://");
    }

    /** The host, or "" if there is none. */
    static String host(String url) {
        if (!web(url)) return "";
        int from = url.indexOf("//") + 2, to = from;
        while (to < url.length() && "/?#\\".indexOf(url.charAt(to)) < 0) to++;
        String all = url.substring(from, to);
        all = all.substring(all.lastIndexOf('@') + 1);
        if (all.startsWith("[")) return all.substring(0, all.indexOf(']') + 1);
        int port = all.indexOf(':');
        return (port < 0 ? all : all.substring(0, port)).toLowerCase(Locale.ROOT);
    }

    /** For the bar: without "www.", which says nothing. */
    static String shortHost(String url) {
        String h = host(url);
        return h.startsWith("www.") ? h.substring(4) : h;
    }

    /** Turns typed text into an address, or "" for the start page. */
    static String destination(String typed, int engine) {
        String text = typed.trim();
        if (Motor.READY) return Page.destination(text, engine);
        return text.isEmpty() || web(text) ? text : text.matches("[^\\s@]+\\.[^\\s@]+") ? "https://" + text : "https://www.google.com/search?q=" + android.net.Uri.encode(text);
    }
}

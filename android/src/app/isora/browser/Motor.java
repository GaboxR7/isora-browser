package app.isora.browser;

/** Isora's own engine, written in Blood: apps/movil/movil.blood. It only takes numbers. */
final class Motor {
    static final boolean READY = load();

    private Motor() {}

    private static boolean load() {
        try {
            System.loadLibrary("isora");
            return true;
        } catch (Throwable missing) {
            // This telephone has another kind of processor: the web view does it all.
            return false;
        }
    }

    static native long lugar(long size);
    static native void suelta(long at);
    static native void pon(long at, long value);
    static native long lee(long at);
    /** Where what was typed leads. */
    static native long destino(long at, long size, long engine);
    static native long hace(long at, long size, long fonts, long width, long height);
}
